//! A script stage's command, read and changed in Build's panel. Save
//! writes at once, as Add, Delete and a rename do, through the switch's
//! yardr as the local operator: `yardr group set <group> cmd=<command>`,
//! since the yard's own `PutGroupSettings` takes no command. The command
//! belongs to the group, so every stage the group works runs the new one.
//! Undo (the toast's, and ⌘Z) writes the old one back. Either is held to the
//! command the window read: one that changed since is left as it is.
use super::*;
use crate::api::Client;
use crate::model::{CommandRestore, Notice};
use crate::setup::Yardr;

/// What the title over a command says under the pointer: the yard holds the
/// command and not the files it names, so a script file is changed where it
/// lives.
const COMMAND_NOTE: &str = "The yard has the command and not the file it names, so a script file is changed where it lives, in the depot's repository.";

/// Why Save is held where the line typed breaks.
const CMD_LINES: &str = "A command is one line.";

/// Build's command editor: the group whose `cmd` is edited, in its depot,
/// and the field the command is typed in.
pub(crate) struct BuildCmd {
    pub(crate) depot: String,
    pub(crate) group: String,
    /// The command the field was opened over: Save writes over this one
    /// alone. A refusal that names another moves it there, since the person
    /// has then read that one.
    pub(super) over: String,
    pub(crate) field: Entity<InputState>,
    /// The save is with the yard: the field is off until it answers.
    pub(crate) sending: bool,
    /// Why the last save was not made, in the yard's words, until something
    /// else is typed.
    pub(crate) said: Option<String>,
}

/// What Save asks for where nothing is typed.
const CMD_BLANK: &str = "Type the command to run.";

/// Why a command was not written: the words, the command that stands where it
/// is not the one the write was held to, and whether the group works no stage
/// of the depot any more, which leaves its editor no place.
#[derive(Default)]
pub(super) struct Refused {
    pub(super) why: String,
    stands: Option<String>,
    gone: bool,
}

impl From<String> for Refused {
    fn from(why: String) -> Self {
        Refused {
            why,
            ..Refused::default()
        }
    }
}

/// Writes `to` as the command of `group`, where the yard still reads
/// `from` for it in the depot's line. `group set` compares nothing itself,
/// so a change between this read and the write is not seen.
fn write(
    client: &Client,
    cli: &Yardr,
    (depot, group): (&str, &str),
    from: &str,
    to: &str,
) -> Result<(), Refused> {
    let line = client.line(depot).map_err(|err| err.to_string())?;
    match model::line_group_cmd(&line, group) {
        Some(now) if now == from => Ok(cli.set_command(group, to)?),
        Some(now) => Err(Refused {
            why: format!("{group} runs {now} now"),
            stands: Some(now.to_string()),
            gone: false,
        }),
        None => Err(Refused {
            why: format!("no stage of {depot} is worked by {group} now"),
            stands: None,
            gone: true,
        }),
    }
}

impl Footplate {
    /// Edit… on a script stage's read: opens the field over `text`, the
    /// command the line reads for `group`, with the focus in it. One stands
    /// at a time: Edit… again on the open one only takes the focus back.
    pub(crate) fn build_edit_cmd(
        &mut self,
        depot: &str,
        group: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self
            .build_cmd
            .as_ref()
            .filter(|open| open.depot == depot && open.group == group)
        {
            window.focus(&open.field.focus_handle(cx), cx);
            return;
        }
        if self.build_form_waits(window, cx) {
            return;
        }
        let initial = text.to_string();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        // Save is held or not by what is typed: drawn again with it. Enter
        // saves, where Save is not held.
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.build_save_cmd(cx),
                InputEvent::Change => {
                    if let Some(edit) = &mut this.build_cmd {
                        edit.said = None;
                    }
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        window.focus(&field.focus_handle(cx), cx);
        self.build_foot_to = true;
        self.build_plus = None;
        self.build_rename = None;
        self.build_worker_let_go();
        self.build_cmd = Some(BuildCmd {
            depot: depot.to_string(),
            group: group.to_string(),
            over: text.to_string(),
            field,
            sending: false,
            said: None,
        });
        cx.notify();
    }

    /// Cancel: shuts the editor, and what was typed in it goes with it.
    fn build_cancel_cmd(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.build_cmd.take().is_some() {
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// Whether the editor is in view: the panel of the stage it was opened
    /// on stands open in Build, and the group works that stage still. Another
    /// stage picked shuts it, and no form of a new line opens over it while
    /// its save is out.
    pub(super) fn build_cmd_shown(&self) -> bool {
        let (Some(edit), Some(pick), Some(model)) =
            (&self.build_cmd, &self.build_pick, &self.model)
        else {
            return false;
        };
        let works = || {
            let line = model.line_read_for(&pick.depot)?;
            let flow = (line.flows.iter())
                .find(|flow| flow.name == pick.flow && flow.flow_type == pick.flow_type)?;
            let stage = flow.stages.iter().find(|at| at.stage == pick.stage)?;
            stage.route.as_ref()?.chain.first()
        };
        model.building()
            && !self.sheet_open()
            && pick.depot == edit.depot
            && matches!(model.selected(), Some(Selected::Flow(depot, flow, kind))
                if depot == &pick.depot && flow == &pick.flow && kind == &pick.flow_type)
            && works().is_some_and(|group| group.name == edit.group)
    }

    /// Save: writes the command typed at once. The editor stands with its
    /// field off until the yard has answered, and shuts where it went, with
    /// Undo in the toast. A refusal is said under the field, over the text as
    /// it was typed, or in the toast where the editor is not in view. Held
    /// while the text is blank, breaks across lines or is what stands, and
    /// while the line is read again. The yardmaster of a yard at an address is
    /// asked for it.
    pub(crate) fn build_save_cmd(&mut self, cx: &mut Context<Self>) {
        if self.line_held() || self.reconnecting() {
            return;
        }
        let Some(edit) = self.build_cmd.as_ref() else {
            return;
        };
        let typed = edit.field.read(cx).value().to_string();
        if model::build_cmd_held(&typed, &edit.over).is_some() {
            return;
        }
        if self.line_asked() {
            let group = edit.group.clone();
            self.build_cmd = None;
            let asked = model::LineAsked::Command {
                group: &group,
                cmd: typed.trim(),
            };
            return self.ask_for_line(asked, cx);
        }
        let Some(cli) = self.station_cli() else {
            return;
        };
        let Some(edit) = self.build_cmd.as_mut() else {
            return;
        };
        edit.sending = true;
        edit.said = None;
        let field = edit.field.clone();
        let saved = CommandRestore {
            depot: edit.depot.clone(),
            group: edit.group.clone(),
            was: edit.over.clone(),
            is: typed.trim().to_string(),
        };
        // A field that is off has no keys: the window has them.
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, w, cx| w.focus(&focus, cx));
        });
        self.write_command(
            saved.depot.clone(),
            move |client| {
                let at = (saved.depot.as_str(), saved.group.as_str());
                write(client, &cli, at, &saved.was, &saved.is)?;
                Ok(saved.applied())
            },
            move |this, result, cx| {
                let shown = this.build_cmd_shown();
                let edit = this.build_cmd.as_mut().filter(|edit| edit.field == field);
                match (result, edit) {
                    (Ok(notice), edit) => {
                        if edit.is_some() {
                            this.build_cmd = None;
                        }
                        Some(notice)
                    }
                    // The line is read again with another at the stage: the
                    // editor has nothing to stand over then.
                    (Err(refused), Some(_)) if refused.gone => {
                        this.build_cmd = None;
                        Some(Notice::fault(not_saved(&refused.why)))
                    }
                    (Err(refused), Some(edit)) => {
                        let said = not_saved(&refused.why);
                        edit.sending = false;
                        edit.said = Some(said.clone());
                        if let Some(stands) = refused.stands {
                            edit.over = stands;
                        }
                        if !shown {
                            return Some(Notice::fault(said));
                        }
                        this.build_foot_to = true;
                        this.focus_back(field.focus_handle(cx), cx);
                        None
                    }
                    (Err(refused), None) => Some(Notice::fault(not_saved(&refused.why))),
                }
            },
            cx,
        );
    }

    /// Undo: writes the command that stood before the save back,
    /// where the one it saved still stands.
    pub(crate) fn build_undo_cmd(&mut self, saved: CommandRestore, cx: &mut Context<Self>) {
        let Some(cli) = self.station_cli() else {
            return;
        };
        self.write_command(
            saved.depot.clone(),
            move |client| {
                let at = (saved.depot.as_str(), saved.group.as_str());
                write(client, &cli, at, &saved.is, &saved.was)?;
                Ok(saved.undone())
            },
            |_, result, _| {
                Some(result.unwrap_or_else(|refused| {
                    let why = refused.why.trim_end_matches('.');
                    Notice::fault(format!("Couldn’t undo: {why}."))
                }))
            },
            cx,
        );
    }

    /// Runs one write of a command, or an Undo of a first prompt, off the
    /// window's thread and reads the line again after it, written or not.
    /// `done` says what the toast says, or `None` where the refusal stands
    /// somewhere else.
    pub(super) fn write_command(
        &mut self,
        depot: String,
        apply: impl FnOnce(&Client) -> Result<Notice, Refused> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<Notice, Refused>, &mut Context<Self>) -> Option<Notice>
        + 'static,
        cx: &mut Context<Self>,
    ) {
        self.line_filing = true;
        self.build_undo = None;
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |client, _| apply(client),
            move |this, result, cx| {
                let here = this.session == session;
                if here {
                    this.line_filing = false;
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
                let notice = done(this, result, cx);
                if here {
                    this.build_undo = notice.as_ref().and_then(undo_of);
                }
                this.change_in(session, cx, |m| {
                    if let Some(notice) = notice {
                        m.notice = notice;
                    }
                    m.reread_line(&depot)
                });
            },
        );
        cx.notify();
    }

    /// A script's command, whole and in the code face, with an Edit… that
    /// opens its editor in the panel where this window is the operator's, and
    /// a quiet line that a script file it names is changed where it lives.
    /// Nothing of the file stands here: the yard has the command and not the
    /// file.
    pub(super) fn build_command(
        &self,
        depot: &str,
        group: Option<&LineGroup>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let read = group.map_or("", |group| group.cmd.as_str());
        let editing = group.and_then(|group| {
            (self.build_cmd.as_ref()).filter(|edit| edit.depot == depot && edit.group == group.name)
        });
        let title = div()
            .min_h(px(32.))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(read_title("Command"));
        // A script file the command names is changed where it lives.
        let note = div()
            .debug_selector(|| "build cmd note".to_string())
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(COMMAND_NOTE);
        let parts = div().flex().flex_col().gap(px(6.));
        let parts = match editing {
            Some(edit) => {
                let mut input = div()
                    .debug_selector(|| "build cmd editor".to_string())
                    .text_size(rems(TYPE_CODE))
                    .child(kit_input(&edit.field).disabled(edit.sending));
                if let Some(mono) = mono {
                    input = input.font_family(mono);
                }
                parts
                    .key_context(keys::FORM_CONTEXT)
                    .child(title)
                    .child(input)
                    .children(
                        (edit.said.clone())
                            .map(|said| fault_line("build cmd editor said", said, palette)),
                    )
                    .child(self.build_cmd_foot(edit, palette, cx))
            }
            None => {
                // Named by the command it holds, so that what stands is what
                // the line reads, whole.
                let code = match read.is_empty() {
                    true => div()
                        .debug_selector(|| "build cmd ".to_string())
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child("No command is set."),
                    false => ui::code_block(
                        &format!("build cmd {read}"),
                        read.to_string(),
                        true,
                        palette,
                    ),
                };
                let changes = self.line_changes().is_some();
                let edit = group.filter(|_| changes).map(|group| {
                    let (depot, name) = (depot.to_string(), group.name.clone());
                    let text = read.to_string();
                    ui::button_bezel("build cmd edit", "Edit…")
                        .disabled(self.line_held())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.build_edit_cmd(&depot, &name, &text, window, cx)
                        }))
                });
                parts
                    .child(title.child(div().flex_1()).children(edit))
                    .child(code)
            }
        };
        parts.child(note)
    }

    /// The row under the command's field: what Save reaches, or why it is
    /// held, then Cancel and Save.
    fn build_cmd_foot(&self, edit: &BuildCmd, palette: Palette, cx: &mut Context<Self>) -> Div {
        let held = model::build_cmd_held(&edit.field.read(cx).value(), &edit.over);
        let (says, at, tint) = match held {
            Some(TextHeld::Lines) => (
                CMD_LINES.to_string(),
                "build cmd editor lines",
                palette.warn,
            ),
            Some(TextHeld::Blank) => (
                CMD_BLANK.to_string(),
                "build cmd editor blank",
                palette.warn,
            ),
            _ => (
                format!("Every stage that {} works runs this command.", edit.group),
                "build cmd editor words",
                palette.faint,
            ),
        };
        let off = held.is_some() || self.line_held() || self.reconnecting();
        self.clear_of_toast(div())
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .children(self.build_foot_in_view())
            .child(
                div()
                    .debug_selector(move || at.to_string())
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_BODY))
                    .text_color(tint)
                    .child(says),
            )
            .child(
                ui::button_bezel("build cmd editor cancel", "Cancel")
                    .on_click(cx.listener(|this, _, window, cx| this.build_cancel_cmd(window, cx))),
            )
            .child(
                ui::button_filled(
                    "build cmd editor save",
                    match edit.sending {
                        true => "Saving…",
                        false => self.line_act("Save"),
                    },
                )
                .disabled(off)
                .on_click(cx.listener(|this, _, _, cx| this.build_save_cmd(cx))),
            )
    }
}

fn not_saved(why: &str) -> String {
    format!("Not saved: {}.", why.trim_end_matches('.'))
}
