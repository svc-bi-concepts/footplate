//! A command station's command, read and changed in Build's panel. Save
//! writes at once, as Add, Delete and a rename do, through the switch's
//! yardr as the local operator: `yardr group set <group> cmd=<command>`,
//! since the yard's own `PutGroupSettings` takes no command. The command
//! belongs to the group, so every station the group works runs the new one.
//! The toast's Undo writes the old one back. Either is held to the command
//! the window read: one that changed since is left as it is.
use super::*;
use crate::api::Client;
use crate::model::{CommandRestore, Notice};
use crate::setup::Yardr;

/// What the panel says under a command: the yard holds the command and not
/// the files it names, so a script file is changed where it lives.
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
    over: String,
    pub(crate) field: Entity<InputState>,
    /// The save is with the yard: the field is still until it answers.
    sending: bool,
    /// Why the last save was not made, in the yard's words.
    pub(crate) said: Option<String>,
}

/// Why a command was not written: the words, and the command that stands
/// where it is not the one the write was held to.
struct Refused {
    why: String,
    stands: Option<String>,
}

impl From<String> for Refused {
    fn from(why: String) -> Self {
        Refused { why, stands: None }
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
        }),
        None => Err(format!("no station of {depot} runs {group} now").into()),
    }
}

impl Footplate {
    /// Edit on a command station's read: opens the field over `text`, the
    /// command the line reads for `group`, with the focus in it. One stands
    /// at a time: Edit again on the open one only takes the focus back.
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
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        window.focus(&field.focus_handle(cx), cx);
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

    /// Save: writes the command typed at once and shuts the editor, and the
    /// toast offers Undo. A refusal is said under the field, over the text
    /// as it was typed, or in the toast where the editor is gone. Held while
    /// the text is blank, breaks across lines or is what stands.
    pub(crate) fn build_save_cmd(&mut self, cx: &mut Context<Self>) {
        let Some(cli) = self.station_cli() else {
            return;
        };
        let Some(edit) = self.build_cmd.as_mut() else {
            return;
        };
        let typed = edit.field.read(cx).value().to_string();
        if model::build_cmd_held(&typed, &edit.over).is_some() {
            return;
        }
        edit.sending = true;
        edit.said = None;
        let field = edit.field.clone();
        let saved = CommandRestore {
            depot: edit.depot.clone(),
            group: edit.group.clone(),
            was: edit.over.clone(),
            is: typed.trim().to_string(),
        };
        self.write_command(
            saved.depot.clone(),
            move |client| {
                let at = (saved.depot.as_str(), saved.group.as_str());
                write(client, &cli, at, &saved.was, &saved.is)?;
                Ok(saved.applied())
            },
            move |this, result, cx| {
                let edit = this.build_cmd.as_mut().filter(|edit| edit.field == field);
                match (result, edit) {
                    (Ok(notice), edit) => {
                        if edit.is_some() {
                            this.build_cmd = None;
                            // The field held the focus and is not drawn any
                            // more: esc is the window's.
                            let (focus, handle) = (this.focus.clone(), this.handle);
                            cx.defer(move |cx| {
                                let _ = handle.update(cx, |_, window, cx| {
                                    if field.focus_handle(cx).is_focused(window) {
                                        window.focus(&focus, cx);
                                    }
                                });
                            });
                        }
                        Some(notice)
                    }
                    (Err(refused), Some(edit)) => {
                        edit.sending = false;
                        edit.said = Some(not_saved(&refused.why));
                        if let Some(stands) = refused.stands {
                            edit.over = stands;
                        }
                        None
                    }
                    (Err(refused), None) => Some(Notice::fault(not_saved(&refused.why))),
                }
            },
            cx,
        );
    }

    /// The toast's Undo: writes the command that stood before the save back,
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

    /// Runs one write of a command off the window's thread and reads the
    /// line again after it, written or not. `done` says what the toast says,
    /// or `None` where the refusal stands somewhere else.
    fn write_command(
        &mut self,
        depot: String,
        apply: impl FnOnce(&Client) -> Result<Notice, Refused> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<Notice, Refused>, &mut Context<Self>) -> Option<Notice>
        + 'static,
        cx: &mut Context<Self>,
    ) {
        self.line_filing = true;
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |client, _| apply(client),
            move |this, result, cx| {
                if this.session == session {
                    this.line_filing = false;
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
                let notice = done(this, result, cx);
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

    /// A script's command, whole and in the code face, with an Edit that
    /// opens its editor in the panel where this window is the operator's on
    /// the yard's machine, and a quiet line that a script file it names is
    /// changed where it lives. Nothing of the file stands here: the yard has
    /// the command and not the file.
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
                    .child(title)
                    .child(input)
                    .child(self.build_cmd_foot(edit, palette, cx))
            }
            None => {
                // Named by the command it holds, so that what stands is what
                // the line reads, whole.
                let mut code = div()
                    .debug_selector({
                        let at = format!("build cmd {read}");
                        move || at.clone()
                    })
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(palette.line)
                    .bg(palette.side)
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.text);
                if let Some(mono) = mono {
                    code = code.font_family(mono);
                }
                let code = match read.is_empty() {
                    true => code.text_color(palette.faint).child("No command is set."),
                    false => code.child(read.to_string()),
                };
                let here = self.model.as_ref().is_some_and(Model::is_operator)
                    && self.switch_yardr().is_some();
                let edit = group.filter(|_| here).map(|group| {
                    let (depot, name) = (depot.to_string(), group.name.clone());
                    let text = read.to_string();
                    Button::new("build cmd edit")
                        .outline()
                        .label("Edit")
                        .debug_selector(|| "build cmd edit".to_string())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.build_edit_cmd(&depot, &name, &text, window, cx)
                        }))
                });
                parts
                    .child(title.child(div().flex_1()).children(edit))
                    .child(code)
            }
        };
        div().flex().flex_col().gap(px(10.)).child(parts).child(
            div()
                .debug_selector(|| "build cmd note".to_string())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(COMMAND_NOTE),
        )
    }

    /// The row under the command's field: what Save reaches, or why it is
    /// held or was refused, then Cancel and Save.
    fn build_cmd_foot(&self, edit: &BuildCmd, palette: Palette, cx: &mut Context<Self>) -> Div {
        let held = model::build_cmd_held(&edit.field.read(cx).value(), &edit.over);
        let (says, at, tint) = match (held, &edit.said) {
            (Some(TextHeld::Lines), _) => (
                CMD_LINES.to_string(),
                "build cmd editor lines",
                palette.warn,
            ),
            (_, Some(said)) => (said.clone(), "build cmd editor said", palette.warn),
            _ => (
                format!("Every station {} works runs this command.", edit.group),
                "build cmd editor words",
                palette.faint,
            ),
        };
        let off = held.is_some() || self.line_filing || self.reconnecting();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .debug_selector(move || at.to_string())
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_META))
                    .text_color(tint)
                    .child(says),
            )
            .child(
                Button::new("build cmd editor cancel")
                    .outline()
                    .label("Cancel")
                    .debug_selector(|| "build cmd editor cancel".to_string())
                    .on_click(cx.listener(|this, _, window, cx| this.build_cancel_cmd(window, cx))),
            )
            .child(
                Button::new("build cmd editor save")
                    .primary()
                    .label(if edit.sending { "Saving…" } else { "Save" })
                    .debug_selector(|| "build cmd editor save".to_string())
                    .disabled(off)
                    .on_click(cx.listener(|this, _, _, cx| this.build_save_cmd(cx))),
            )
    }
}

fn not_saved(why: &str) -> String {
    format!("Not saved: {}.", why.trim_end_matches('.'))
}
