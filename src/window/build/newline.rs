//! A new line for a depot, from Build: a store flow under a name of its own,
//! started as the smallest line or as a copy of a store flow, with the depot
//! pointed at it. It writes at once, as Add and Delete do, through the
//! switch's yardr as the local operator, and Build then opens it, where +
//! and × finish it. Where no depot has a flow, no line can be opened in
//! Build, so Lines' Overview has the way in and the form stands there. The
//! toast's Undo points the depot back at the flow it followed and removes
//! the new one; stage files a copy brought stay on disk, since yardr has no
//! command that removes one.
use std::fs;

use super::*;
use crate::api::Flow;
use crate::setup::{ListedFlow, Yardr};

/// What the Starts as list says for the smallest line.
const SMALLEST: &str = "backlog → new → merged";

/// The form of a new line, while it stands in the pane in place of the
/// track, or of the Overview's panel where the yard has no line.
pub(crate) struct BuildNewLine {
    pub(crate) depot: String,
    /// The flow that was open when the form opened, or the Overview: the
    /// form stands only while it is, and Undo opens it again.
    over: Selected,
    pub(crate) field: Entity<InputState>,
    /// The store flow to copy, empty for the smallest line.
    pub(crate) copy: String,
    starts: Picker,
    /// The yard's flows by `yardr flow list`: none until it has answered.
    flows: Option<Result<Vec<ListedFlow>, String>>,
}

fn starts_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| {
            if let Some(form) = &mut this.build_new_line {
                form.copy = value;
                cx.notify();
            }
        },
        w,
        cx,
    )
}

/// Why a new line can't be called `name`: words of nothing for a blank one.
/// Any flow the yard lists holds its name, one of a repository too: `flow
/// set` would replace a store flow, and a store flow stands in front of a
/// repository's of its name wherever a depot or a bead names it.
fn name_held(name: &str, flows: &[ListedFlow]) -> Result<(), String> {
    add::check_name(name)?;
    match flows.iter().any(|flow| flow.name == name) {
        true => Err(format!("There is already a flow called {name}.")),
        false => Ok(()),
    }
}

/// The depot the Overview's New line… is for: the first whose flows were
/// read, where no depot has any. A yard with a flow has Build's own.
fn first_line_depot(model: &Model) -> Option<&str> {
    let depots = model.depots();
    if depots.iter().any(|depot| !depot.flows.is_empty()) {
        return None;
    }
    let read = depots.iter().find(|depot| depot.error.is_empty())?;
    Some(&read.name)
}

/// Makes the flow `name` and points `depot` at it. The depot is pointed
/// last, so that no bead meets half a line, and a refusal on the way takes
/// the new flow back out.
fn make_line(
    yardr: &Yardr,
    depot: &str,
    name: &str,
    copy: &str,
    back: Selected,
) -> Result<model::LineRestore, String> {
    // Read again: the name may have been taken since the form opened.
    name_held(name, &yardr.flows()?)?;
    let (text, files) = match copy {
        "" => (model::smallest_flow_json(), Vec::new()),
        copy => {
            let (text, paths) = yardr.store_flow(copy)?;
            let files = paths
                .into_iter()
                .map(|(stage, path)| match fs::read_to_string(&path) {
                    Ok(text) => Ok((stage, text)),
                    Err(err) => Err(format!("{}: {err}", path.display())),
                })
                .collect::<Result<Vec<_>, _>>()?;
            (text, files)
        }
    };
    let previous = yardr.depot_pointer(depot)?;
    yardr.set_flow(name, &text)?;
    files
        .iter()
        .try_for_each(|(stage, text)| yardr.set_stage(name, stage, text))
        .and_then(|()| yardr.point_depot(depot, Some(name)))
        .map_err(|why| match yardr.remove_flow(name) {
            Ok(()) => why,
            Err(_) => format!("{}. The flow {name} stays", why.trim_end_matches('.')),
        })?;
    Ok(model::LineRestore {
        depot: depot.to_string(),
        flow: name.to_string(),
        previous,
        back,
    })
}

/// Undo: points the depot back, then removes the flow. Nothing where the
/// depot was pointed elsewhere since.
fn unmake_line(yardr: &Yardr, made: &model::LineRestore) -> Result<(), String> {
    let (depot, flow) = (&made.depot, &made.flow);
    if yardr.depot_pointer(depot)?.as_ref() != Some(flow) {
        return Err(format!("{depot} doesn't follow {flow} anymore"));
    }
    yardr.point_depot(depot, made.previous.as_deref())?;
    yardr.remove_flow(flow).map_err(|why| {
        format!(
            "{depot} is back, but the flow {flow} stays: {}",
            why.trim_end_matches('.')
        )
    })
}

impl Footplate {
    /// Whether this window may give a depot a line: the operator's, on the
    /// yard's machine.
    pub(super) fn makes_lines(&self) -> bool {
        self.model.as_ref().is_some_and(Model::is_operator) && self.switch_yardr().is_some()
    }

    /// The form, while the flow it was opened over is open in Build, or the
    /// Overview it was opened over stands.
    pub(crate) fn new_line_form(&self) -> Option<&BuildNewLine> {
        let model = self.model.as_ref()?;
        self.build_new_line.as_ref().filter(|form| {
            model.selected() == Some(&form.over)
                && match form.over {
                    Selected::Arrivals => !model.departures(),
                    _ => model.building(),
                }
        })
    }

    /// New line…, and a pick of a depot with no flow: opens the form for
    /// `depot` with the focus in its name, and asks the yard's yardr for
    /// the flows there are. A form that stands turns to `depot` and keeps
    /// what was typed.
    pub(super) fn build_open_new_line(
        &mut self,
        depot: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.makes_lines() {
            return;
        }
        if self.new_line_form().is_some()
            && let Some(form) = &mut self.build_new_line
        {
            form.depot = depot.to_string();
            window.focus(&form.field.focus_handle(cx), cx);
            return cx.notify();
        }
        let (Some(over), Some(yardr)) = (
            self.model.as_ref().and_then(|m| m.selected().cloned()),
            self.switch_yardr(),
        ) else {
            return;
        };
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. intake"));
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.build_make_line(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        window.focus(&field.focus_handle(cx), cx);
        self.build_plus = None;
        self.build_rename = None;
        self.build_delete = None;
        self.build_new_line = Some(BuildNewLine {
            depot: depot.to_string(),
            over,
            field: field.clone(),
            copy: String::new(),
            starts: starts_picker(false, window, cx),
            flows: None,
        });
        self.ask_in(
            self.session,
            cx,
            move |_, _| yardr.flows(),
            move |this, flows, cx| {
                // Another form may have been opened meanwhile.
                if let Some(form) = this.build_new_line.as_mut().filter(|f| f.field == field) {
                    form.flows = Some(flows);
                    cx.notify();
                }
            },
        );
        cx.notify();
    }

    /// Esc or Cancel: the track stands again.
    pub(crate) fn build_cancel_new_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.build_new_line = None;
        window.focus(&self.focus.clone(), cx);
        cx.notify();
    }

    /// Gives the Starts as list its choices at the start of a frame.
    pub(super) fn sync_new_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &mut self.build_new_line else {
            return;
        };
        let mut choices = vec![Choice::new("", SMALLEST, "new line smallest")];
        let flows = form.flows.iter().flatten().flatten();
        choices.extend(flows.filter(|flow| flow.source == "store").map(|flow| {
            Choice::new(
                flow.name.clone(),
                format!("Copy of {}", flow.name),
                format!("new line copy {}", flow.name),
            )
        }));
        let chosen = form.copy.clone();
        form.starts
            .sync(choices, &chosen, starts_picker, window, cx);
    }

    /// Whether the focus is in the form's name, or its list is open.
    pub(super) fn new_line_focused(&self, window: &Window, cx: &App) -> bool {
        self.build_new_line.as_ref().is_some_and(|form| {
            form.field.focus_handle(cx).is_focused(window) || form.starts.is_open(cx)
        })
    }

    /// Why Make line is off, if it is: words of nothing where nothing needs
    /// saying.
    fn new_line_held(&self, form: &BuildNewLine, cx: &App) -> Result<(), String> {
        let flows = match &form.flows {
            None => return Err(String::new()),
            Some(Err(why)) => return Err(why.clone()),
            Some(Ok(flows)) => flows,
        };
        name_held(&form.field.read(cx).value(), flows)?;
        match self.line_filing || self.reconnecting() || !self.makes_lines() {
            true => Err(String::new()),
            false => Ok(()),
        }
    }

    /// Enter or Make line. The form stands until the yard has taken it, so
    /// that a refusal leaves what was typed.
    fn build_make_line(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.new_line_form() else {
            return;
        };
        if self.new_line_held(form, cx).is_err() {
            return;
        }
        let (depot, copy, over) = (form.depot.clone(), form.copy.clone(), form.over.clone());
        let name = form.field.read(cx).value().to_string();
        self.write_line(
            "Not made",
            move |yardr| {
                let made = make_line(yardr, &depot, &name, &copy, over)?;
                let open = Selected::Flow(depot, name, String::new());
                Ok((made.applied(), open))
            },
            cx,
        );
    }

    /// The toast's Undo of a new line.
    pub(crate) fn undo_new_line(&mut self, made: &model::LineRestore, cx: &mut Context<Self>) {
        let made = made.clone();
        self.write_line(
            "Not undone",
            move |yardr| {
                unmake_line(yardr, &made)?;
                Ok((made.undone(), made.back))
            },
            cx,
        );
    }

    /// Runs `write` by the switch's yardr as the operator, says what came of
    /// it, and opens in Build the flow it names once the yard's flows are
    /// read again.
    fn write_line(
        &mut self,
        failure: &'static str,
        write: impl FnOnce(&Yardr) -> Result<(model::Notice, Selected), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let (true, Some(mut yardr), Some(model)) =
            (self.makes_lines(), self.switch_yardr(), &self.model)
        else {
            return;
        };
        if self.line_filing || self.reconnecting() || self.client.is_none() {
            return;
        }
        yardr.actor = Some(model.me().into());
        self.line_filing = true;
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |_, _| write(&yardr),
            move |this, result, cx| {
                if this.session == session {
                    this.line_filing = false;
                    if result.is_ok() {
                        this.build_new_line = None;
                    }
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
                let (notice, open) = match result {
                    Ok((notice, open)) => (notice, Some(open)),
                    Err(why) => (
                        model::Notice::fault(format!("{failure}: {}.", why.trim_end_matches('.'))),
                        None,
                    ),
                };
                this.change_in(session, cx, |m| {
                    m.notice = notice;
                    Vec::new()
                });
                if let Some(open) = open {
                    this.open_line_in(session, open, cx);
                }
            },
        );
        cx.notify();
    }

    /// Reads the yard's flows, then opens `open` in Build: a flow just made
    /// is in no read before this one.
    fn open_line_in(&mut self, session: u64, open: Selected, cx: &mut Context<Self>) {
        let stamp = self.stamp_in(session);
        self.ask_in(
            session,
            cx,
            |client, _| client.flows(),
            move |this, flows, cx| match flows {
                Ok(board) => {
                    this.fresh_in(session, model::Read::Flows, stamp, cx, |m| m.flows(board));
                    if this.session == session {
                        this.build_pick = None;
                        this.build_cmd = None;
                    }
                    this.change_in(session, cx, |m| m.open_line(open));
                }
                Err(_) => {
                    this.read_failed_in(session, model::Read::Flows, stamp, true, cx);
                }
            },
        );
    }

    /// New line… beside the flow's name, for its depot.
    pub(super) fn build_new_line_button(
        &self,
        depot: &str,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let depot = depot.to_string();
        self.makes_lines().then(|| {
            Button::new("build new line")
                .outline()
                .small()
                .label("New line…")
                .tooltip(format!("Give {depot} a new line"))
                .debug_selector(|| "build new line".to_string())
                .disabled(self.line_filing || self.reconnecting())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.build_open_new_line(&depot, window, cx)
                }))
        })
    }

    /// The Overview's way to the yard's first line, where no depot has a
    /// flow and this window may make one.
    pub(crate) fn first_line_block(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let button = self.build_new_line_button(first_line_depot(model)?, cx)?;
        Some(
            div()
                .debug_selector(|| "first line".to_string())
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .text_color(palette.faint)
                        .child("No depot has a flow yet."),
                )
                .child(button),
        )
    }

    /// What the form is for. Over the Overview, which has no depot picker
    /// in its head, a yard of several depots picks one here.
    fn new_line_title(&self, model: &Model, form: &BuildNewLine) -> Div {
        let title = div().font_weight(FontWeight::MEDIUM);
        let picks = form.over == Selected::Arrivals
            && Self::build_depot_choices(model, self.makes_lines()).len() > 1;
        match picks {
            true => title
                .flex()
                .items_center()
                .gap_2()
                .child("New line for")
                .child(self.build_depot_picker(&form.depot)),
            false => title.child(format!("New line for {}", form.depot)),
        }
    }

    /// The form, in the track's place or the Overview's.
    pub(crate) fn build_new_line_block(
        &self,
        model: &Model,
        form: &BuildNewLine,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let column = |title: &'static str| {
            div().flex_1().min_w_0().flex().flex_col().gap_1().child(
                div()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(title),
            )
        };
        let own = model
            .depot(&form.depot)
            .and_then(|depot| depot.flows.iter().find(|flow| flow.flow_type.is_empty()));
        let held = self.new_line_held(form, cx);
        let why = held.as_ref().err().filter(|why| !why.is_empty()).cloned();
        let make = held
            .is_ok()
            .then(|| cx.listener(|this, _, _, cx| this.build_make_line(cx)));
        div()
            .debug_selector(|| "new line".to_string())
            .mx(px(build_margin(pane)))
            .mt_4()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_col()
            .gap_2()
            .child(self.new_line_title(model, form))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(column("Name").child(kit_input(&form.field)))
                    .child(
                        column("Starts as")
                            .debug_selector(|| "new line starts".to_string())
                            .child(kit_select(&form.starts).placeholder(SMALLEST)),
                    ),
            )
            .children(why.map(|why| {
                div()
                    .debug_selector(|| "new line held".to_string())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.warn)
                    .child(why)
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "new line says".to_string())
                            .flex_1()
                            .min_w_0()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(follows_now(&form.depot, own)),
                    )
                    .child(
                        Button::new("new line cancel")
                            .outline()
                            .label("Cancel")
                            .debug_selector(|| "new line cancel".to_string())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.build_cancel_new_line(window, cx)
                            })),
                    )
                    .child(
                        Button::new("new line make")
                            .primary()
                            .label("Make line")
                            .debug_selector(|| "new line make".to_string())
                            .disabled(make.is_none())
                            .when_some(make, |el, click| el.on_click(click)),
                    ),
            )
    }
}

/// What the new line takes over from.
fn follows_now(depot: &str, own: Option<&Flow>) -> String {
    match own {
        Some(flow) => format!("Takes over from {}, which {depot} follows now.", flow.name),
        None => format!("{depot} follows no flow now."),
    }
}

#[cfg(debug_assertions)]
impl Footplate {
    /// The form for the drafts depot, which has no flow, and what making it
    /// leaves: the depot's line in Build, with Undo in the toast. On a yard
    /// with no flow the form stands over the Overview.
    pub(crate) fn shot_new_line(&mut self, shot: &str, w: &mut Window, cx: &mut Context<Self>) {
        if shot == "build-new-line" {
            // The line and the switch are read independently. Retry on the
            // first frame with a local yardr, just as the depot picker does.
            self.build_new_line_pending = !self.makes_lines();
            if self.build_new_line_pending {
                return;
            }
            self.build_open_new_line("drafts", w, cx);
            if let Some(form) = &mut self.build_new_line {
                form.copy = "default".into();
                form.field
                    .update(cx, |f, cx| f.set_value("drafts-line", w, cx));
            }
            return;
        }
        let made = model::LineRestore {
            depot: "drafts".into(),
            flow: "drafts-line".into(),
            previous: None,
            back: Selected::Flow("yardr".into(), "default".into(), String::new()),
        };
        self.say_in(self.session, made.applied(), cx);
        self.change(cx, |m| {
            m.open_line(Selected::Flow(
                "drafts".into(),
                "drafts-line".into(),
                String::new(),
            ))
        });
    }
}
