//! What the window files by mail about a depot's line: the Served-by
//! picker the context drawer's Group tab draws, the filing that mails
//! the yardmaster the card or depot bead a drawer pick or Build's Save
//! stands on (`file_line_mail`, `file_served_pick`), the line said under
//! it once it went (`filed_said`), and `line_hears`, which takes the
//! yardmaster's answer from the stream. Nothing is approved here. A debug
//! build also poses the shots of Build and the drawer's editor
//! (`shot_line_window`, `shot_line_edit`, `shot_build_changes`).

#[cfg(debug_assertions)]
use std::time::Duration;

#[cfg(debug_assertions)]
use gpui::Window;
use gpui::{Context, Div, SharedString, div, prelude::*};
#[cfg(debug_assertions)]
use gpui_kit::component::input::Position;
use gpui_kit::component::{
    Disableable as _, Selectable as _,
    button::{Button, ButtonVariants as _},
};

use super::Footplate;
#[cfg(debug_assertions)]
use super::repo::RepoAct;
#[cfg(debug_assertions)]
use super::stagefile::StageAt;
use crate::api::Event;
#[cfg(debug_assertions)]
use crate::model::PromptOwner;
use crate::model::{self, Model};
use crate::theme::Palette;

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
/// test. The drawer's row and Build's both stand on it.
pub(crate) fn filed_said(
    selector: &'static str,
    words: &str,
    answer: Option<&str>,
    palette: Palette,
) -> Div {
    let mut row = div().flex().flex_col().gap_1().child(
        div()
            .text_sm()
            .text_color(palette.faint)
            .debug_selector(move || selector.to_string())
            .child(words.to_string()),
    );
    if let Some(answer) = answer {
        row = row.child(
            div()
                .min_w_0()
                .text_sm()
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
    /// try. Where the mail files Build's changes, `changes` are them: they
    /// stand mailed, and marked until the line says what became of them,
    /// only once the mail has gone. `on` is the line of the window the
    /// filing was made in (`build_on`, `context_on`), which goes
    /// with the mail and is nothing of the filing's.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn file_line_mail(
        &mut self,
        depot: String,
        stage: String,
        mail: String,
        words: String,
        served: Option<LineServedSending>,
        changes: Vec<model::Change>,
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
                    // while another one is shown. Keep its in-flight guard
                    // and mark the changes there if the yard took the mail.
                    if let Some(held) = this.held.values_mut().find(|h| h.session == session) {
                        held.line_filing = false;
                    }
                    if sent.is_ok() {
                        let mailed = depot.clone();
                        this.change_in(session, cx, |m| {
                            m.filed(&mailed, &changes);
                            m.sent(model::YARDMASTER)
                        });
                    }
                    return;
                }
                this.line_filing = false;
                this.line_served_sending = None;
                match sent {
                    Ok(()) => {
                        let after = this.model.as_ref().map_or(0, Model::events_seen);
                        let mailed = depot.clone();
                        this.line_filed = Some(LineFiled {
                            depot,
                            stage,
                            words,
                            after,
                            answer: None,
                        });
                        // Build's view of the cards a Save laid out was
                        // what this mail was sent from.
                        this.build_cards = None;
                        if let Some(sent) = served
                            && this
                                .line_served_marks
                                .get(&sent.key)
                                .is_some_and(|marked| marked.as_str() == sent.group.as_str())
                        {
                            this.line_served_marks.remove(&sent.key);
                        }
                        this.change_in(session, cx, |m| {
                            m.filed(&mailed, &changes);
                            m.sent(model::YARDMASTER)
                        });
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
            Vec::new(),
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
        let mut picker = div().flex().flex_col().gap_1();
        // The head stands on its own line, never sharing a wrapping row
        // with the buttons: at the drawer's widths the first button would
        // hang on the label's line and read as a mistake.
        picker = picker.child(
            div()
                .text_sm()
                .text_color(palette.faint)
                .debug_selector({
                    let (stage, token) = (stage.to_string(), token.clone());
                    move || format!("line served {stage} {token}")
                })
                .child(head),
        );
        let mut row = div().flex().flex_row().flex_wrap().items_center().gap_2();
        for (name, runner) in groups {
            let label = match runner.is_empty() {
                true => name.clone(),
                false => format!("{name} ({runner})"),
            };
            let (key, current, name) = (key.clone(), current.to_string(), name.clone());
            let (stage, token) = (stage.to_string(), token.clone());
            let picked = name == current;
            let is_marked = marked.as_deref() == Some(name.as_str());
            row = row.child(
                Button::new(SharedString::from(format!(
                    "line serve {stage} {token} {name}"
                )))
                .outline()
                .label(label)
                .debug_selector({
                    let (stage, token, name) = (stage.clone(), token.clone(), name.clone());
                    move || format!("line serve {stage} {token} {name}")
                })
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
        let click = (marked.is_some() && !self.line_filing).then(|| {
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
                        .text_sm()
                        .text_color(palette.faint)
                        .debug_selector({
                            let (stage, token) = (stage.to_string(), token.clone());
                            move || format!("line served {stage} {token} words")
                        })
                        .child(words),
                )
                .child({
                    let id = format!("line served {stage} {token} send");
                    Button::new(SharedString::from(id.clone()))
                        .primary()
                        .label(send.to_string())
                        .debug_selector(move || id.clone())
                        .disabled(click.is_none())
                        .when_some(click, |el, click| el.on_click(click))
                }),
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
            Button::new(SharedString::from("line filed clear"))
                .outline()
                .label("Clear")
                .debug_selector(|| "line filed clear".to_string())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.line_filed = None;
                    cx.notify();
                })),
        )
    }
}

#[cfg(debug_assertions)]
impl Footplate {
    /// Poses Build's shots once yardr's line is read: the panel on the
    /// stage a shot is of, an editor open, a stage added or a change
    /// proposed (`shot_line_edit`, `shot_build_changes`); and
    /// `line-stage-edit` and `line-stage-review`, the editor opened from the
    /// drawer with a change typed over the pack's `new`, and at its review.
    /// Once; a debug build's alone.
    pub(crate) fn shot_line_window(&mut self, cx: &mut Context<Self>) {
        let shot = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
        if !matches!(
            shot.as_str(),
            "line-stage-edit"
                | "line-stage-review"
                | "build-agent"
                | "build-agent-edit"
                | "build-agent-draft"
                | "build-command"
                | "build-command-edit"
                | "build-command-proposed"
                | "build-person"
                | "build-person-none"
                | "build-hover"
                | "build-added"
                | "build-prompt-edit"
                | "build-prompt-review"
                | "build-command-card"
                | "build-role"
                | "build-flow-review"
                | "build-flow-saved"
                | "build-flow-refused"
                | "build-plus-types"
                | "build-plus-ready"
                | "build-plus-pick"
                | "build-typed-added"
                | "build-repo-review"
                | "build-repo-saved"
                | "build-gap-apply"
                | "build-gap-file"
                | "build-gap-take"
        ) || self.stage_edit.is_some()
            || self.repo_sheet.is_some()
            || self.stage_saved.is_some()
            || self.build_cmd.is_some()
            || self.build_hot.is_some()
            || self.build_plus.is_some()
            || self.build_cards.is_some()
            || self
                .model
                .as_ref()
                .is_some_and(|m| m.changes("yardr").next().is_some())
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
            "build-hover"
            | "build-added"
            | "build-prompt-edit"
            | "build-prompt-review"
            | "build-command-card"
            | "build-flow-review"
            | "build-flow-saved"
            | "build-flow-refused"
            | "build-plus-types"
            | "build-plus-ready"
            | "build-plus-pick"
            | "build-typed-added" => {
                self.shot_build_changes(shot, window, cx);
                cx.notify();
            }
            "build-role"
            | "build-agent"
            | "build-agent-edit"
            | "build-agent-draft"
            | "build-repo-review"
            | "build-repo-saved"
            | "build-command"
            | "build-command-edit"
            | "build-command-proposed"
            | "build-person"
            | "build-person-none" => {
                // Build's panel stands on the stage the shot is of: review,
                // which agents work, merged, a script's, or approved, a
                // person's; and in `build-agent-edit` the stage file's editor
                // is open over review, with the kit's change typed in it, and
                // in `build-agent-draft` put away with it. In `build-command-edit` the script's editor is
                // open in the panel with the kit's `scripts/land` typed, and
                // in `build-command-proposed` that command is proposed.
                let stage = match shot {
                    "build-command" | "build-command-edit" | "build-command-proposed" => "merged",
                    "build-person" | "build-person-none" => "approved",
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
                    let edited = matches!(
                        shot,
                        "build-agent-edit"
                            | "build-agent-draft"
                            | "build-repo-review"
                            | "build-repo-saved"
                    );
                    if let (Some((at, file)), true) = (found, edited) {
                        self.edit_stage_file(at, Some(&file), false, window, cx);
                        let typed = crate::shot::build_review_edited();
                        if let Some(edit) = self.stage_edit.as_ref() {
                            edit.field.update(cx, |line, cx| {
                                line.set_value(typed, window, cx);
                                // Read from its top, as an editor opens.
                                line.set_cursor_position(Position::new(0, 0), window, cx);
                            });
                        }
                        match shot {
                            "build-agent-edit" => {}
                            "build-agent-draft" => self.close_editor(window, cx),
                            _ => self.review_stage_edit(window, cx),
                        }
                        if shot == "build-repo-saved" {
                            let typeback = self.stage_edit.as_ref().map(|e| e.typeback.clone());
                            if let Some(field) = typeback {
                                field.update(cx, |field, cx| field.set_value("review", window, cx));
                            }
                            self.confirm_stage_edit(cx);
                        }
                    }
                }
                if matches!(shot, "build-command-edit" | "build-command-proposed") {
                    self.build_edit_cmd("yardr", "assembly", "scripts/assemble", window, cx);
                    if let Some(edit) = self.build_cmd.as_ref() {
                        edit.field
                            .update(cx, |input, cx| input.set_value("scripts/land", window, cx));
                    }
                    if shot == "build-command-proposed" {
                        self.build_propose_cmd(cx);
                    }
                }
                cx.notify();
            }
            // The sheet of one of the two buttons; in `build-gap-file` the
            // first of its files is opened too, once they are read.
            "build-gap-apply" | "build-gap-file" => {
                self.open_repo_sheet(RepoAct::Apply, window, cx);
                if shot == "build-gap-file" {
                    let handle = self.handle;
                    cx.spawn(async move |view, cx| {
                        for _ in 0..100 {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                            let opened = handle.update(cx, |_, window, cx| {
                                view.update(cx, |this, cx| {
                                    this.repo_key(RepoAct::Apply, window, cx);
                                    this.stage_edit.is_some()
                                })
                            });
                            if !matches!(opened, Ok(Ok(false))) {
                                return;
                            }
                        }
                    })
                    .detach();
                }
            }
            "build-gap-take" => {
                self.open_repo_sheet(RepoAct::Back(model::GoBack::Take), window, cx);
            }
            "line-stage-edit" | "line-stage-review" => {
                // The drawer stands on the pack's flow at new: the editor
                // opens over its stage file with a change typed (one line
                // of the second bullet made two), and for the review its
                // button is pressed.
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
                        edit.field.update(cx, |line, cx| {
                            line.set_value(typed, window, cx);
                            line.set_cursor_position(Position::new(0, 0), window, cx);
                        });
                    }
                    if shot == "line-stage-review" {
                        self.review_stage_edit(window, cx);
                    }
                }
                cx.notify();
            }
            _ => {}
        }
    }

    /// The shots of what Build proposes, on yardr's default flow once its
    /// line is read: `build-hover` holds the "+" after review in the fill the
    /// pointer gives it; `build-added` has a stage added there (`security`,
    /// dashed and proposed, with no moves); `build-prompt-edit` is the
    /// reviewers' prompt in the editor with the kit's line typed in it, and
    /// `build-prompt-review` that editor with Save… pressed, at its review;
    /// `build-command-card` is the script's multiword command proposed and
    /// Save pressed, so the general card's whole command is visible;
    /// `build-flow-review` the stage added, its text and a number of `new`'s
    /// at the review, `build-flow-saved` that saved and `build-flow-refused`
    /// that save refused as stale.
    /// `build-typed-added` stands on the design flow, a flow of a bead type,
    /// with a stage added after `critique` (`brand`, as proposed as
    /// `security` is on the default's).
    fn shot_build_changes(&mut self, shot: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = match shot {
            "build-typed-added" => "design.design",
            _ => "default",
        };
        let Some(read) = self
            .model
            .as_ref()
            .and_then(|m| m.line_read_for("yardr"))
            .and_then(|line| line.flows.iter().find(|flow| flow.name == name))
            .cloned()
        else {
            return;
        };
        let carding = shot.ends_with("-card");
        match shot {
            "build-hover" => self.build_hot = Some(2),
            "build-plus-types" | "build-plus-ready" | "build-plus-pick" => {
                self.shot_build_plus(shot, window, cx);
                return;
            }
            "build-added" => {
                self.change(cx, |m| {
                    m.build_add_stage("yardr", &read, "review", "security");
                    Vec::new()
                });
            }
            "build-flow-review" | "build-flow-saved" | "build-flow-refused" => {
                self.change(cx, |m| {
                    m.build_add_stage("yardr", &read, "review", "security");
                    m.build_keep_text(
                        "yardr",
                        &read,
                        "security",
                        "",
                        "Look for what the change lets in.\n",
                    );
                    m.build_set_role("yardr", &read, "new", model::RoleSet::Max(Some(5)));
                    Vec::new()
                });
                self.build_save("yardr", window, cx);
                if shot != "build-flow-review" {
                    let sheet = self.build_cards.as_ref().map(|s| s.typeback.clone());
                    if let Some(field) = sheet {
                        field.update(cx, |field, cx| field.set_value("default", window, cx));
                    }
                    self.build_save_flow(cx);
                }
            }
            "build-typed-added" => {
                self.change(cx, |m| {
                    m.build_add_stage("yardr", &read, "critique", "brand");
                    Vec::new()
                });
            }
            "build-command-card" => {
                self.change(cx, |m| {
                    m.propose(
                        "yardr",
                        model::ChangeKey::Cmd("assembly".into()),
                        "scripts/assemble",
                        "scripts/assemble --squash",
                    );
                    Vec::new()
                });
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
                if shot == "build-prompt-review" {
                    self.review_stage_edit(window, cx);
                }
            }
        }
        if carding {
            self.build_save("yardr", window, cx);
        }
    }
}
