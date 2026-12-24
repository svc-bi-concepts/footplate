//! What the window files by mail about a depot's line: the Served-by
//! picker the context drawer's Group tab draws, the filing that mails
//! the yardmaster the card a drawer pick stands on (`file_line_mail`,
//! `file_served_pick`), the line said under it once it went (`filed_said`),
//! and `line_hears`, which takes the yardmaster's answer from the stream.
//! Nothing is approved here. A debug build also poses the shots of Build and
//! the drawer's editor (`shot_line_window`, `shot_line_edit`,
//! `shot_build_changes`).

#[cfg(debug_assertions)]
use gpui::Window;
use gpui::{Context, Div, div, prelude::*, px, rems};
#[cfg(debug_assertions)]
use gpui_kit::component::input::Position;
use gpui_kit::component::{Disableable as _, Selectable as _};

use super::Footplate;
#[cfg(debug_assertions)]
use super::stagefile::StageAt;
use super::ui;
use crate::api::Event;
#[cfg(debug_assertions)]
use crate::model::PromptOwner;
use crate::model::{self, Model};
use crate::theme::{Palette, TYPE_BODY};

/// The last stage or server filing the window mailed: what it asked
/// for, in the window's words, and the yardmaster's answer once one has
/// come. It stays until another is mailed or it is cleared: the card it
/// becomes stands in Decide, and the window approves nothing.
pub(crate) struct LineFiled {
    pub(crate) depot: String,
    pub(crate) stage: String,
    pub(crate) words: String,
    /// The newest event of the yard when the mail went: only mail after
    /// it can be the answer.
    pub(crate) after: u64,
    pub(crate) answer: Option<String>,
}

/// A served pick whose mail is on its way: the key its mark stood
/// under, and the group the mail names.
#[derive(Clone)]
pub(crate) struct LineServedSending {
    pub(crate) key: (String, String, String),
    pub(crate) group: String,
}

/// The key a Served-by picker's mark stands under: its depot, stage
/// and rule token, the rule's id or `none` where no rule serves yet.
fn served_key(
    depot: &str,
    stage: &str,
    rule: Option<(&str, &str, &crate::api::LineFilters)>,
) -> (String, String, String) {
    let token = rule.map(|(id, _, _)| id).unwrap_or("none");
    (depot.to_string(), stage.to_string(), token.to_string())
}

/// A group in the Served-by picker, by its name and what works it. A group
/// that runs a command is called what Build's Type tiles call it; the mail a
/// pick files keeps the word it has.
pub(crate) fn serve_label(name: &str, runner: &str) -> String {
    match runner {
        "" => name.to_string(),
        "script" => format!("{name} (command)"),
        runner => format!("{name} ({runner})"),
    }
}

/// The card a served pick goes by, in the picker's words: a depot's
/// own rule by its route card, a yard-wide rule by the set-aside for
/// this depot alone, and a stage with no rule by a new route card.
fn served_card_words(rule: Option<(&str, &str, &crate::api::LineFilters)>) -> &'static str {
    match rule {
        Some((_, "this depot's own", _)) => "route card",
        Some(_) => "set-aside card",
        None => "route card",
    }
}

/// Whether the text typed is something to send: not blank, and not the
/// text that stands.
pub(crate) fn sendable(over: &str, proposed: &str) -> bool {
    !proposed.trim().is_empty() && proposed != model::line_breaks(over)
}

/// What a filing says once it was mailed: the words, and the yardmaster's
/// answer where one has come, named `selector` and `selector answer` for a
/// test.
pub(crate) fn filed_said(
    selector: &'static str,
    words: &str,
    answer: Option<&str>,
    palette: Palette,
) -> Div {
    let mut row = div().flex().flex_col().gap_1().child(
        div()
            .text_size(rems(TYPE_BODY))
            .text_color(palette.faint)
            .debug_selector(move || selector.to_string())
            .child(words.to_string()),
    );
    if let Some(answer) = answer {
        row = row.child(
            div()
                .min_w_0()
                .text_size(rems(TYPE_BODY))
                .debug_selector(move || format!("{selector} answer"))
                .child(format!("The yardmaster wrote: {answer}")),
        );
    }
    row
}

impl Footplate {
    /// The stream told of `event`. Where it is the yardmaster's mail to the
    /// person after a filing went, the filing shows it as it is: the
    /// answer. Only the first mail after the send is taken.
    pub(crate) fn line_hears(&mut self, event: &Event) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        if let Some(filed) = self.line_filed.as_mut()
            && filed.answer.is_none()
            && event.seq > filed.after
            && let Some(text) = model.answer_in(event, model::YARDMASTER)
        {
            filed.answer = Some(text.trim().to_string());
        }
    }

    /// Mails the yardmaster one stage or server filing, once: held
    /// while a filing is on its way and while the yard is
    /// reconnecting, so a mail sent as the connection broke cannot go
    /// twice. A mail that went leaves the hand-off under its stage;
    /// one that did not is said in the notice, with nothing filed.
    /// Where the filing is a served pick, `served` names its mark, which
    /// is taken only once the mail has gone, and only where it still
    /// names the group the mail names: a send that did not go, and a
    /// pick made while one was on its way, keep the mark for another
    /// try. `on` is the line of the window the filing was made in
    /// (`context_on`), which goes with the mail and is nothing of the
    /// filing's.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn file_line_mail(
        &mut self,
        depot: String,
        stage: String,
        mail: String,
        words: String,
        served: Option<LineServedSending>,
        on: String,
        cx: &mut Context<Self>,
    ) {
        if self.reconnecting() || self.line_filing {
            return;
        }
        if let Some(why) = self
            .model
            .as_ref()
            .and_then(|m| m.unwritable(model::YARDMASTER))
        {
            return self.notice(format!("not sent: {why}"), cx);
        }
        self.line_filing = true;
        self.line_served_sending = served.clone();
        cx.notify();
        let session = self.session;
        self.ask_through(
            cx,
            move |client, me| client.mail(model::YARDMASTER, &mail, me, &[], &on),
            move |this, sent, cx| {
                if this.session != session {
                    // The mail still belongs to its yard, which is held
                    // while another one is shown. Let go of its in-flight
                    // guard there.
                    if let Some(held) = this.held.values_mut().find(|h| h.session == session) {
                        held.line_filing = false;
                    }
                    if sent.is_ok() {
                        this.change_in(session, cx, |m| m.sent(model::YARDMASTER));
                    }
                    return;
                }
                this.line_filing = false;
                this.line_served_sending = None;
                match sent {
                    Ok(()) => {
                        let after = this.model.as_ref().map_or(0, Model::events_seen);
                        this.line_filed = Some(LineFiled {
                            depot,
                            stage,
                            words,
                            after,
                            answer: None,
                        });
                        if let Some(sent) = served
                            && this
                                .line_served_marks
                                .get(&sent.key)
                                .is_some_and(|marked| marked.as_str() == sent.group.as_str())
                        {
                            this.line_served_marks.remove(&sent.key);
                        }
                        this.change_in(session, cx, |m| m.sent(model::YARDMASTER));
                    }
                    Err(err) => this.notice(format!("not sent: {err}"), cx),
                }
            },
        );
    }

    /// Files the serving pick of one rule, from its picker's Send: a
    /// depot's own rule by its route card, a yard-wide rule by the
    /// set-aside card for this depot alone, and a stage with no rule by
    /// a new rule. No pick names a yard-wide rule itself as the thing
    /// changed. Only the marked group goes: a Send for no mark, or for
    /// another mark, files nothing.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn file_served_pick(
        &mut self,
        depot: &str,
        stage: &str,
        rule: Option<(&str, &str, &crate::api::LineFilters)>,
        group: &str,
        cx: &mut Context<Self>,
    ) {
        let key = served_key(depot, stage, rule);
        if self
            .line_served_marks
            .get(&key)
            .is_none_or(|marked| marked.as_str() != group)
        {
            return;
        }
        let (mail, words) = match rule {
            Some((id, scope, filters)) if scope == "this depot's own" => (
                model::line_route_mail(depot, stage, id, scope, filters, group),
                format!(
                    "Mailed the yardmaster to file the route card for rule {id}. The card will stand in Decide; this window approves nothing."
                ),
            ),
            Some((id, scope, filters)) => (
                model::line_set_aside_mail(depot, stage, id, scope, filters, group),
                format!(
                    "Mailed the yardmaster to file the set-aside card for rule {id} in depot {depot}. The card will stand in Decide; this window approves nothing, and rule {id} itself is not changed."
                ),
            ),
            None => (
                model::line_route_add_mail(depot, stage, group),
                format!(
                    "Mailed the yardmaster to file a route card for the stage {stage}, which no rule serves. The card will stand in Decide; this window approves nothing."
                ),
            ),
        };
        let sending = LineServedSending {
            key,
            group: group.to_string(),
        };
        // The picker is the context drawer's, which stands while it sends.
        let on = self.context_on().unwrap_or_default();
        self.file_line_mail(
            depot.to_string(),
            stage.to_string(),
            mail,
            words,
            Some(sending),
            on,
            cx,
        );
    }

    /// One rule's Served-by picker, standing under the Rule line it
    /// edits: it names the rule's id, scope and filters first, then a
    /// button for each group the line names, with its runner's words,
    /// the group that serves now filled. Picking one only marks it, for
    /// Send to mail that scope's card: looking through the groups, or
    /// changing one's mind, sends nothing. The marked button carries
    /// the accent edge, and Send stands dim until a group is marked;
    /// picking the group that serves now marks nothing. The context
    /// drawer draws it on its Group tab.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn line_served(
        &self,
        depot: &str,
        stage: &str,
        rule: Option<(&str, &str, &crate::api::LineFilters)>,
        current: &str,
        groups: &[(String, String)],
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = served_key(depot, stage, rule);
        let token = key.2.clone();
        let head = match rule {
            Some((id, scope, filters)) => {
                format!("Served by · {}", model::line_rule_words(id, scope, filters))
            }
            None => "Served by · no rule yet".to_string(),
        };
        // A mark the line has caught up with files nothing: the group
        // it names serves now, so the picker stands as with no mark.
        let marked = match self.line_served_marks.get(&key) {
            Some(marked) if marked.as_str() != current => Some(marked.clone()),
            _ => None,
        };
        let mut picker = div().flex().flex_col().gap_3();
        // The head stands on its own line, never sharing a wrapping row
        // with the buttons: at the drawer's widths the first button would
        // hang on the label's line and read as a mistake.
        picker = picker.child(
            div()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .debug_selector({
                    let (stage, token) = (stage.to_string(), token.clone());
                    move || format!("line served {stage} {token}")
                })
                .child(head),
        );
        let mut row = div().flex().flex_row().flex_wrap().items_center().gap_2();
        for (name, runner) in groups {
            let label = serve_label(name, runner);
            let (key, current, name) = (key.clone(), current.to_string(), name.clone());
            let (stage, token) = (stage.to_string(), token.clone());
            let picked = name == current;
            let is_marked = marked.as_deref() == Some(name.as_str());
            row = row.child(
                ui::button_bezel(format!("line serve {stage} {token} {name}"), label)
                    .selected(picked)
                    .when(is_marked, |el| el.border_color(palette.accent))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if name == current {
                            this.line_served_marks.remove(&key);
                        } else {
                            this.line_served_marks.insert(key.clone(), name.clone());
                        }
                        cx.notify();
                    })),
            );
        }
        picker = picker.child(row);
        // Send mails the marked group, and stands dim while none is
        // marked or a filing is on its way; the words name the marked
        // group and the card it goes by.
        let card = served_card_words(rule);
        let words = match marked.as_deref() {
            Some(marked) => format!("Marked {marked}; Send mails the yardmaster the {card}."),
            None => format!("Pick a group to mark it; Send mails the yardmaster the {card}."),
        };
        let sending = self
            .line_served_sending
            .as_ref()
            .is_some_and(|sending| sending.key == key);
        let send = match sending {
            true => "Sending…",
            false => "Send",
        };
        let (owned_depot, owned_stage) = (depot.to_string(), stage.to_string());
        let owned_rule =
            rule.map(|(id, scope, filters)| (id.to_string(), scope.to_string(), filters.clone()));
        let click = (marked.is_some() && !self.line_held()).then(|| {
            cx.listener(move |this, _, _, cx| {
                let rule = owned_rule
                    .as_ref()
                    .map(|(id, scope, f)| (id.as_str(), scope.as_str(), f));
                let Some(marked) = marked.as_deref() else {
                    return;
                };
                this.file_served_pick(&owned_depot, &owned_stage, rule, marked, cx);
            })
        });
        // The row justifies its end, so a wrapped Send stands right
        // as an unwrapped one does, and the words may shrink past
        // their longest word (`min_w_0`), so they wrap inside the
        // picker instead of running out of its left edge.
        picker = picker.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .justify_end()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .debug_selector({
                            let (stage, token) = (stage.to_string(), token.clone());
                            move || format!("line served {stage} {token} words")
                        })
                        .child(words),
                )
                .child(
                    ui::button_filled(format!("line served {stage} {token} send"), send)
                        .disabled(click.is_none())
                        .when_some(click, |el, click| el.on_click(click)),
                ),
        );
        picker
    }

    /// What stands under a stage after a filing was mailed for it:
    /// that its card will stand in Decide and this window approves
    /// nothing, the yardmaster's answer where one has come, and
    /// Clear.
    pub(crate) fn line_filed_row(
        &self,
        filed: &LineFiled,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        filed_said("line filed", &filed.words, filed.answer.as_deref(), palette).child(
            // Set back by its own padding, so that its word stands under the
            // line over it.
            div().flex().ml(px(-12.)).child(
                ui::button_plain("line filed clear", "Clear").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.line_filed = None;
                        cx.notify();
                    },
                )),
            ),
        )
    }
}

#[cfg(debug_assertions)]
impl Footplate {
    /// Poses Build's shots once yardr's line is read: the panel on the
    /// stage a shot is of, an editor open, a change saved
    /// (`shot_line_edit`, `shot_build_changes`); and
    /// `line-stage-review`, the drawer's stage file editor at the review of
    /// a change typed over the pack's `new`. Once; a debug build's alone.
    pub(crate) fn shot_line_window(&mut self, cx: &mut Context<Self>) {
        let shot = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
        if !matches!(
            shot.as_str(),
            "line-stage-review"
                | "build-rest"
                | "build-agent"
                | "build-agent-edit"
                | "build-agent-proposal"
                | "build-rename"
                | "build-rename-line"
                | "build-rename-refused"
                | "build-line-failed"
                | "build-worker"
                | "build-worker-new"
                | "build-group"
                | "build-far"
                | "build-command"
                | "build-command-edit"
                | "build-command-saved"
                | "build-person"
                | "build-hover"
                | "build-prompt-edit"
                | "build-prompt-review"
                | "build-prompt-add"
                | "build-file-review"
                | "build-delete-held"
                | "build-delete-confirm"
                | "build-delete-confirm-shared"
                | "build-deleted-toast"
                | "build-add-box"
                | "build-add-new-group"
                | "build-add-refused"
                | "build-added-toast"
                | "build-new-line"
                | "build-new-line-made"
                | "build-line-menu"
                | "build-repo-review"
                | "build-repo-saved"
                | "build-repo-refused"
                | "build-repo-flow"
        ) || self.stage_edit.is_some()
            || self.repo_opening.is_some()
            || self.stage_proposal.is_some()
            || self.stage_saved.is_some()
            || self.build_cmd.is_some()
            || self.build_hot.is_some()
            || self.build_plus.is_some()
        {
            return;
        }
        let handle = self.handle;
        cx.spawn(async move |view, cx| {
            let _ = handle.update(cx, |_, window, cx| {
                view.update(cx, |this, cx| this.shot_line_edit(&shot, window, cx))
            });
        })
        .detach();
    }

    /// Poses Build's shots, and the drawer's stage file review, once the
    /// line is read.
    fn shot_line_edit(&mut self, shot: &str, window: &mut Window, cx: &mut Context<Self>) {
        match shot {
            "build-rest"
            | "build-hover"
            | "build-prompt-edit"
            | "build-prompt-review"
            | "build-file-review"
            | "build-delete-held"
            | "build-delete-confirm"
            | "build-delete-confirm-shared"
            | "build-deleted-toast"
            | "build-add-box"
            | "build-add-new-group"
            | "build-add-refused"
            | "build-added-toast"
            | "build-new-line"
            | "build-new-line-made"
            | "build-line-menu" => {
                self.shot_build_changes(shot, window, cx);
                cx.notify();
            }
            "build-agent"
            | "build-prompt-add"
            | "build-agent-edit"
            | "build-agent-proposal"
            | "build-command"
            | "build-command-edit"
            | "build-command-saved"
            | "build-line-failed"
            | "build-person" => {
                // Build's panel stands on the stage the shot is of: review,
                // which agents work, merged, a script's, or approved, a
                // person's; and in `build-agent-edit` the stage file's editor
                // is open over review, with the kit's change typed in it, in
                // the sheet. In `build-command-edit` the script's editor is
                // open in the panel with the kit's `scripts/land` typed, and
                // in `build-command-saved` that command is saved, with Undo in
                // the toast.
                let stage = match shot {
                    "build-command" | "build-command-edit" | "build-command-saved" => "merged",
                    "build-person" => "approved",
                    _ => "review",
                };
                self.build_pick = Some(super::build::BuildPick {
                    depot: "yardr".into(),
                    flow: "default".into(),
                    flow_type: String::new(),
                    stage: stage.into(),
                });
                #[cfg(unix)]
                {
                    let found = self
                        .model
                        .as_ref()
                        .and_then(|m| m.line_read_for("yardr"))
                        .and_then(|line| {
                            let flow = line.flows.iter().find(|flow| flow.name == "default")?;
                            let file = flow.stages.get(2)?.stage_file.clone()?;
                            Some((StageAt::of("yardr", flow, "review"), file))
                        });
                    if let (Some((at, file)), "build-agent-edit") = (found, shot) {
                        self.edit_stage_file(at, Some(&file), false, window, cx);
                        let typed = crate::shot::build_review_edited();
                        if let Some(edit) = self.stage_edit.as_ref() {
                            edit.field.update(cx, |line, cx| {
                                line.set_value(typed, window, cx);
                                // Read from its top, as an editor opens.
                                line.set_cursor_position(Position::new(0, 0), window, cx);
                            });
                        }
                    }
                }
                // The yardmaster's proposal, beside its mail where the window
                // has the room, at its review.
                if shot == "build-agent-proposal" {
                    self.change_in_window(Some(window), cx, |m| m.set_build_chat(true));
                    let draft = crate::shot::build_review_proposed();
                    self.open_stage_draft(draft, window, cx);
                }
                if shot == "build-command-edit" {
                    self.build_edit_cmd("yardr", "assembly", "scripts/assemble", window, cx);
                    if let Some(edit) = self.build_cmd.as_ref() {
                        edit.field
                            .update(cx, |input, cx| input.set_value("scripts/land", window, cx));
                    }
                }
                // Once: the line is read again after an Undo, whose own toast
                // stands then.
                if shot == "build-command-saved"
                    && !std::mem::replace(&mut self.build_delete_posed, true)
                {
                    let saved = model::CommandRestore {
                        depot: "yardr".into(),
                        group: "assembly".into(),
                        was: "scripts/assemble".into(),
                        is: "scripts/land".into(),
                    };
                    self.say_in(self.session, saved.applied(), cx);
                }
                // The line read again after a write, and refused: what
                // stood stays under the words.
                if shot == "build-line-failed"
                    && let Some(m) = self.model.as_mut()
                    && let Some(model::Effect::Line { depot, generation }) =
                        m.reread_line("yardr").pop()
                {
                    let locked = crate::api::Error::Refused {
                        code: "error".into(),
                        message: "the store is locked".into(),
                    };
                    m.line_failed(&depot, generation, &locked);
                }
                cx.notify();
            }
            // The panel on review with its name's field open, or the line's, with
            // the list of who can work it, or with its group's settings picked. Once:
            // a later read leaves it be.
            "build-rename"
            | "build-rename-line"
            | "build-rename-refused"
            | "build-worker"
            | "build-worker-new"
            | "build-group"
            | "build-far"
                if !std::mem::replace(&mut self.build_delete_posed, true) =>
            {
                self.shot_build_panel(shot, window, cx)
            }
            "build-repo-review" | "build-repo-saved" | "build-repo-refused" | "build-repo-flow" => {
                // A repository's flow: the Edit of review's stage file, or
                // of the flow's own, whose file is read first; what is typed
                // and pressed then is `shot_repo_file`'s.
                let stage = match shot {
                    "build-repo-flow" => "",
                    _ => "review",
                };
                self.build_pick = Some(super::build::BuildPick {
                    depot: "yardr".into(),
                    flow: "default".into(),
                    flow_type: String::new(),
                    stage: "review".into(),
                });
                let at = StageAt {
                    depot: "yardr".into(),
                    flow: "default".into(),
                    flow_type: String::new(),
                    stage: stage.into(),
                };
                self.edit_repo_file(at, window, cx);
            }
            "line-stage-review" => {
                // The drawer stands on the pack's flow at new: the editor
                // opens over its stage file with a change typed (one line
                // of the second bullet made two), and Review… is pressed, so
                // that the review shows the change and its weight under the
                // pack's words.
                let found = self
                    .model
                    .as_ref()
                    .and_then(|m| m.line_read_for("yardr"))
                    .and_then(|line| {
                        let flow = line.flows.iter().find(|flow| flow.name == "managed")?;
                        let file = flow.stages.first()?.stage_file.clone()?;
                        Some((StageAt::of("yardr", flow, "new"), file))
                    });
                if let Some((at, file)) = found {
                    self.edit_stage_file(at, Some(&file), false, window, cx);
                    let typed = file.text.replace(
                        "- a note on the bead says what changed and what was verified.",
                        "- a note on the bead says what changed and what was verified, and ends with\n  the test line: `test: <command> @ <commit>: pass` or `fail`.",
                    );
                    if let Some(edit) = self.stage_edit.as_ref() {
                        edit.field
                            .update(cx, |line, cx| line.set_value(typed, window, cx));
                    }
                    self.review_stage_edit(window, cx);
                }
                cx.notify();
            }
            _ => {}
        }
    }

    /// The shots of a repository's file, once its editor is open over what
    /// `DepotFile` answered: `build-repo-review` types a change over the
    /// stage file and stands at its review, `build-repo-saved` saves it,
    /// `build-repo-refused` has the yard refuse that, and `build-repo-flow`
    /// is the flow file as it opens.
    #[cfg(unix)]
    pub(crate) fn shot_repo_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shot = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
        if !matches!(
            shot.as_str(),
            "build-repo-review" | "build-repo-saved" | "build-repo-refused"
        ) {
            return;
        }
        if let Some(edit) = self.stage_edit.as_ref() {
            edit.field.update(cx, |line, cx| {
                line.set_value(crate::shot::build_review_edited(), window, cx)
            });
        }
        self.review_stage_edit(window, cx);
        if shot != "build-repo-review" {
            let typeback = self.stage_edit.as_ref().map(|edit| edit.typeback.clone());
            if let Some(field) = typeback {
                field.update(cx, |field, cx| field.set_value("review", window, cx));
            }
            self.confirm_stage_edit(cx);
        }
    }

    /// The shots of what is changed in Build, on yardr's default flow once
    /// its line is read: `build-hover` holds the "+" after review in the fill
    /// the pointer gives it; `build-prompt-edit` is the reviewers' prompt in
    /// its sheet with the kit's line typed in it, and `build-prompt-review`
    /// that sheet with Review… pressed, at its review; `build-file-review` is
    /// that sheet over a first prompt from a file; the rest pose Add's and
    /// Delete's questions and toasts, and the form of a new line.
    fn shot_build_changes(&mut self, shot: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(read) = self
            .model
            .as_ref()
            .and_then(|m| m.line_read_for("yardr"))
            .and_then(|line| line.flows.iter().find(|flow| flow.name == "default"))
            .cloned()
        else {
            return;
        };
        // A flow set reads the line again. Never reopen the initial
        // question or overwrite the toast after Delete or Undo.
        if ["build-delete", "build-add", "build-new"]
            .iter()
            .any(|posed| shot.starts_with(posed))
            && std::mem::replace(&mut self.build_delete_posed, true)
        {
            return;
        }
        match shot {
            // Ask Yardmaster pressed, where the window has the room. Once.
            "build-rest"
                if self.model.as_ref().is_some_and(|m| m.room() && !m.beside())
                    && !std::mem::replace(&mut self.build_delete_posed, true) =>
            {
                self.toggle_build_chat(window, cx)
            }
            "build-hover" => self.build_hot = Some(2),
            // A first prompt for the group that works review, as a file gave it.
            "build-file-review" => {
                self.build_pick = Some(super::build::BuildPick {
                    depot: "yardr".into(),
                    flow: "default".into(),
                    flow_type: String::new(),
                    stage: "review".into(),
                });
                let text = "You review beads.\n\nRead the diff whole before the note, and run the tests the bead names.\nName the file and the line for each thing you send back.\n";
                self.propose_prompt("yardr", "reviewers", text.into(), window, cx);
            }
            "build-new-line" | "build-new-line-made" => self.shot_new_line(shot, window, cx),
            // The switch may be read later: the first frame that has a local
            // yardr opens it then (`sync_build_fields`).
            "build-line-menu" => self.build_line_menu_pending = true,
            "build-add-box" | "build-add-new-group" | "build-add-refused" => {
                self.shot_build_plus(shot, window, cx)
            }
            "build-delete-held" | "build-delete-confirm" | "build-delete-confirm-shared" => {
                self.build_delete = Some(super::build::BuildPick {
                    depot: "yardr".into(),
                    flow: read.name.clone(),
                    flow_type: String::new(),
                    stage: if shot == "build-delete-held" {
                        "review"
                    } else {
                        "approved"
                    }
                    .into(),
                });
            }
            #[cfg(unix)]
            "build-deleted-toast" | "build-added-toast" => {
                let added = shot == "build-added-toast";
                let before: crate::api::Line = serde_json::from_value(
                    crate::shot::build_line(if added {
                        "build-deleted-toast"
                    } else {
                        "build-rest"
                    })["result"]
                        .clone(),
                )
                .unwrap();
                self.say_in(
                    self.session,
                    model::FlowRestore {
                        added: added.then(|| model::AddedStation {
                            group: "approvers".into(),
                            route_ids: vec!["r-approved".into()],
                            message: "approve added between review and merged".into(),
                        }),
                        depot: "yardr".into(),
                        flow: read.name.clone(),
                        stage: if added { "approve" } else { "approved" }.into(),
                        text: model::line_flow_json(&before.flows[0].stages),
                        after: model::line_flow_json(&read.stages),
                        renamed: None,
                    }
                    .applied(),
                    cx,
                );
            }
            _ => {
                let found = read
                    .stages
                    .iter()
                    .find(|stage| stage.stage == "review")
                    .and_then(|stage| stage.route.as_ref())
                    .and_then(|route| route.chain.first())
                    .and_then(|group| Some((group.name.clone(), group.prompt.clone()?)));
                let Some((group, prompt)) = found else {
                    return;
                };
                let typed = format!(
                    "{}Name the file and the line for each thing you send back.\n",
                    prompt.text
                );
                self.build_pick = Some(super::build::BuildPick {
                    depot: "yardr".into(),
                    flow: "default".into(),
                    flow_type: String::new(),
                    stage: "review".into(),
                });
                self.edit_prompt("yardr", &PromptOwner::Group(group), &prompt, window, cx);
                if let Some(edit) = self.stage_edit.as_ref() {
                    edit.field.update(cx, |line, cx| {
                        line.set_value(typed, window, cx);
                        // Read from its top, as an editor opens.
                        line.set_cursor_position(Position::new(0, 0), window, cx);
                    });
                }
                // The review is the sheet with Review… pressed: the change, its
                // weight and the gate.
                if shot == "build-prompt-review" {
                    self.review_stage_edit(window, cx);
                }
                // The sheet opens at its top, however far down the page its
                // button was.
                self.decision.set_offset(gpui::point(px(0.), px(0.)));
            }
        }
    }
}
