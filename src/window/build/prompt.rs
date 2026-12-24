//! The first prompt of a group that names none, given in Build's panel. The
//! yard's own `PutPrompt` replaces a prompt and refuses a group without one,
//! so this is the switch's yardr, as the local operator: the text goes in a
//! file as the yard keeps its own, and `yardr group set <group>
//! prompt=<file>` points the group at it (`setup::Yardr::add_prompt`). From
//! then on it is a prompt like any other, which `PutPrompt` saves. The editor,
//! its review and its gate are `stagefile.rs`'s; this is what its Save makes,
//! and the Undo (the toast's, and ⌘Z), which unsets the prompt where the group
//! still names that file.
use super::command::Refused;
use super::*;
use crate::api::Line;
use crate::model::{Notice, PromptRestore};
use crate::setup::Yardr;
use crate::window::stagefile::{StageSaved, saved_prompt_words};

/// Whether `line` lets `group` be given its first prompt: a stage of it is
/// worked by the group, and the group names no prompt.
fn bare(line: &Line, depot: &str, group: &str) -> Result<(), String> {
    match model::line_group(line, group) {
        Some(read) if read.prompt.is_none() => Ok(()),
        Some(_) => Err(format!("{group} has a prompt now")),
        None => Err(format!("no stage of {depot} is worked by {group} now")),
    }
}

/// Gives `group` its first prompt, where the yard still reads none for it.
/// `group set` compares nothing itself, so a change between this read and the
/// write is not seen.
fn add(
    client: &Client,
    cli: &Yardr,
    (depot, group): (&str, &str),
    text: &str,
) -> Result<PromptRestore, String> {
    let line = client.line(depot).map_err(|err| err.to_string())?;
    bare(&line, depot, group)?;
    let (path, digest) = cli.add_prompt(group, text)?;
    Ok(PromptRestore {
        depot: depot.to_string(),
        group: group.to_string(),
        path,
        digest,
    })
}

/// Takes it back, where the group still names the file it was given.
fn take_back(client: &Client, cli: &Yardr, added: &PromptRestore) -> Result<(), String> {
    let line = client.line(&added.depot).map_err(|err| err.to_string())?;
    match added.stands(&line) {
        true => cli.unset_prompt(&added.group),
        false => Err(format!("the prompt of {} changed since", added.group)),
    }
}

impl Footplate {
    /// Whether this window can give a group its first prompt: the operator's,
    /// on the yard's machine.
    pub(crate) fn adds_prompts(&self) -> bool {
        self.model.as_ref().is_some_and(Model::is_operator) && self.switch_yardr().is_some()
    }

    /// Save of a first prompt, its gate passed, through `cli`, the yardr of
    /// the yard it was reviewed in. One refused leaves the editor with the
    /// text and why.
    pub(crate) fn add_prompt_in(
        &mut self,
        session: u64,
        cli: Yardr,
        (depot, group): (String, String),
        text: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        // Another write may have gone while the system asked for the unlock.
        let here = self.session == session;
        if here && self.line_held() {
            return self.prompt_not_added(
                editor,
                "not saved: the line is being changed. Save again".into(),
                cx,
            );
        }
        if here {
            self.line_filing = true;
            self.build_undo = None;
        }
        let at = (depot.clone(), group.clone());
        self.ask_in(
            session,
            cx,
            move |client, _| add(client, &cli, (&at.0, &at.1), &text),
            move |this, result, cx| {
                let answer = match &result {
                    Ok(_) => Ok(saved_prompt_words("")),
                    Err(why) => Err(format!("not saved: {why}")),
                };
                // A yard that is not open any more is told of it in its toast.
                if this.session != session {
                    if let Some(held) = this.held.values_mut().find(|h| h.session == session) {
                        held.line_filing = false;
                    }
                    return this.save_answered_away(session, editor, answer, cx);
                }
                this.line_filing = false;
                match (result, answer) {
                    (Ok(added), answer) => {
                        this.shut_editor(editor, cx);
                        this.stage_saved = Some(StageSaved {
                            at: EditAt::prompt(&depot, &PromptOwner::Group(group)),
                            digest: added.digest.clone(),
                            words: answer.unwrap_or_default(),
                            warning: String::new(),
                            bead: None,
                            prior: None,
                        });
                        let notice = added.applied();
                        this.build_undo = undo_of(&notice);
                        this.say_in(session, notice, cx);
                    }
                    (Err(_), answer) => {
                        if let Some(notice) = this.save_unseen(&answer) {
                            this.say_in(session, notice, cx);
                        }
                        this.prompt_not_added(editor, answer.err().unwrap_or_default(), cx);
                    }
                }
                this.change_in(session, cx, |m| m.reread_line(&depot));
            },
        );
        cx.notify();
    }

    /// The editor takes a Save again, with why the last one was not made.
    fn prompt_not_added(&mut self, editor: gpui::EntityId, why: String, cx: &mut Context<Self>) {
        if let Some(edit) = self.edit_of(editor) {
            edit.sending = false;
            edit.said = Some(why);
        }
        cx.notify();
    }

    /// Undo: the group names no prompt again. The file stays, as the yard
    /// keeps the ones it replaces.
    pub(crate) fn build_undo_prompt(&mut self, added: PromptRestore, cx: &mut Context<Self>) {
        let Some(cli) = self.station_cli() else {
            return;
        };
        self.write_command(
            added.depot.clone(),
            move |client| {
                take_back(client, &cli, &added)?;
                Ok(added.undone())
            },
            |_, result: Result<Notice, Refused>, _| {
                Some(result.unwrap_or_else(|refused| {
                    let why = refused.why.trim_end_matches('.');
                    Notice::fault(format!("Couldn’t undo: {why}."))
                }))
            },
            cx,
        );
    }
}
