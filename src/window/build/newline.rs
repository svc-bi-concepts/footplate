//! A new line for a depot, from Build: a store flow under a name of its own,
//! started as the smallest line or as a copy of a store flow, with the depot
//! pointed at it. It writes at once, as Add and Delete do, through the
//! switch's yardr as the local operator, and Build then opens it, where +
//! and × finish it. The ways in are New Line… at the end of Build's flow
//! picker, a depot with no flow in its depot picker, and the File menu's.
//! Where no depot has a flow, no line can be opened in Build, so Lines'
//! Overview has the way in and the form stands there; a depot with no flow
//! has one on its own page as well. The form stays as it was typed, its
//! fields off, until the yard answers, and a refusal is said in it. Undo (the
//! toast's, and ⌘Z) points the depot back at the flow it followed and removes
//! the new one, but not one that was changed since; stage files a copy
//! brought stay on disk, since yardr has no command that removes one.
//! A yard at an address makes a flow for beads that have none of their own in
//! one call, where it takes a flow whole (`given_name`), under the name it
//! gives it; for any other line its yardmaster is asked.
use std::fs;

use super::super::commands;
use super::super::metrics::LINES_SIDE;
use super::*;
use crate::api::{Client, FlowDepot, FlowSave, FlowText};
use crate::setup::{ListedFlow, Yardr};

/// What the Starts as list says for the smallest line.
const SMALLEST: &str = "backlog → new → merged";

/// The last row of Build's flow picker, which the head shows while the form
/// stands, and its value there, which is no flow's key.
pub(crate) const NEW_LINE: &str = "New Line…";
pub(crate) const NEW_LINE_KEY: &str = "\0\0new";

/// What the empty Bead type says: the line is for any that has none of its
/// own.
const ANY_TYPE: &str = "Any type";

/// What the form's foot says once a name is typed and the flows it is held to
/// are not read yet.
const FLOWS_AWAITED: &str = "Waiting for the yard’s flows.";

/// The form of a new line, while it stands in the pane in place of the
/// track, or of the Overview's panel where the yard has no line, or of a
/// depot's page.
pub(crate) struct BuildNewLine {
    pub(crate) depot: String,
    /// The flow that was open when the form opened, or the Overview, or the
    /// depot's page: the form stands only while it is, and Undo opens it
    /// again.
    over: Selected,
    pub(crate) field: Entity<InputState>,
    /// The type of bead the line is for: empty for the depot's own line, which
    /// every bead follows whose type has none.
    pub(crate) kind: Entity<InputState>,
    /// The store flow to copy, empty for the smallest line.
    pub(crate) copy: String,
    starts: Picker,
    /// The yard's flows by `yardr flow list`: none until it has answered.
    flows: Option<Result<Vec<ListedFlow>, String>>,
    /// The line is being made: the fields and the button are off until the
    /// yard has answered.
    pub(crate) sending: bool,
    /// Why it was not made, until something in the form changes.
    pub(crate) said: Option<String>,
}

/// Where the person stood in Lines as a line was written or taken back: the
/// open row, and how it is shown.
#[derive(Clone, PartialEq)]
pub(crate) struct Stood {
    row: Option<Selected>,
    view: FlowView,
    departures: bool,
    plugin: bool,
}

/// What a new line can start as: the smallest, or a copy of a flow of `store`.
/// `selector` is what their selectors begin with.
pub(crate) fn starts_choices(store: &[String], selector: &str) -> Vec<Choice> {
    let copies = store.iter().map(|flow| {
        Choice::new(
            flow.clone(),
            format!("Copy of {flow}"),
            format!("{selector} copy {flow}"),
        )
    });
    [Choice::new("", SMALLEST, format!("{selector} smallest"))]
        .into_iter()
        .chain(copies)
        .collect()
}

fn starts_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| {
            if let Some(form) = &mut this.build_new_line {
                form.copy = value;
                form.said = None;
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
pub(crate) fn name_held(name: &str, flows: &[ListedFlow]) -> Result<(), String> {
    add::check_name(name)?;
    match flows.iter().any(|flow| flow.name == name) {
        true => Err(format!("There is already a flow called {name}.")),
        false => Ok(()),
    }
}

/// Why a new line can't be for the beads of the type `kind`; a blank one is
/// the depot's own line.
fn kind_held(kind: &str) -> Result<(), String> {
    match kind.is_empty() || add::check_name(kind).is_ok() {
        true => Ok(()),
        false => Err("A bead type has letters, digits and dashes only.".into()),
    }
}

/// The depot the Overview's New Line… is for: the first whose flows were
/// read, where no depot has any. A yard with a flow has Build's own.
pub(crate) fn first_line_depot(model: &Model) -> Option<&str> {
    let depots = model.depots();
    if depots.iter().any(|depot| !depot.flows.is_empty()) {
        return None;
    }
    let read = depots.iter().find(|depot| depot.error.is_empty())?;
    Some(&read.name)
}

/// The flows that `depots` follow, each once.
pub(crate) fn followed_flows(depots: &[FlowDepot]) -> Vec<ListedFlow> {
    let mut flows: Vec<ListedFlow> = Vec::new();
    for flow in depots.iter().flat_map(|depot| &depot.flows) {
        if !flows
            .iter()
            .any(|of| of.name == flow.name && of.source == flow.source)
        {
            flows.push(ListedFlow {
                name: flow.name.clone(),
                source: flow.source.clone(),
            });
        }
    }
    flows
}

/// The flow `name` that the beads of `depot` of the type `kind` follow, or its
/// own where that is empty, as the yard has it now: none where they follow no
/// such flow.
fn followed(
    client: &Client,
    depot: &str,
    kind: &str,
    name: &str,
) -> Result<Option<String>, String> {
    let line = (client.line(depot)).map_err(|err| format!("The line could not be read: {err}"))?;
    Ok((line.flows.iter())
        .find(|flow| flow.flow_type == kind && flow.name == name)
        .map(|flow| model::line_flow_json(&flow.stages)))
}

/// A line that is asked for: the depot and the type of its beads it is for
/// (empty for its own), its name, and the store flow it starts as a copy of
/// (empty for the smallest line).
pub(crate) struct Wanted {
    pub(crate) depot: String,
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) copy: String,
}

/// The store flow `name` whole, to be written under another name: its text, and
/// each stage that has a file with the text of it.
pub(super) fn store_line(
    yardr: &Yardr,
    name: &str,
) -> Result<(String, Vec<(String, String)>), String> {
    let (text, paths) = yardr.store_flow(name)?;
    let files = paths
        .into_iter()
        .map(|(stage, path)| match fs::read_to_string(&path) {
            Ok(text) => Ok((stage, text)),
            Err(err) => Err(format!("{}: {err}", path.display())),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((text, files))
}

/// The name a yard gives the flow it makes for the beads of `kind` in `depot`.
fn given(depot: &str, kind: &str) -> String {
    match kind {
        "" => format!("{depot}.default"),
        kind => format!("{depot}.{kind}"),
    }
}

/// The save that makes what is `wanted` at a yard of another machine, held to
/// the line as it is now. `from` is the depot whose line has the flow it is a
/// copy of.
fn far_line(client: &Client, wanted: &Wanted, from: Option<&str>) -> Result<FlowSave, String> {
    let Wanted { depot, kind, .. } = wanted;
    let read = |depot: &str| {
        (client.line(depot)).map_err(|err| format!("The line could not be read: {err}"))
    };
    let line = read(depot)?;
    if let Some(flow) = line.flows.iter().find(|flow| flow.flow_type == *kind) {
        // Its stages would be written over, and are seen nowhere here.
        return Err(format!("They follow {} by now", flow.name));
    }
    let governs = line.flows.iter().find(|flow| flow.flow_type.is_empty());
    let over = governs.map_or("none".to_string(), |flow| flow.digest.clone());
    let (text, files) = match from {
        // The board may have lost the selected copy while the form stood.
        None if !wanted.copy.is_empty() => {
            return Err(format!("No depot follows {} now", wanted.copy));
        }
        None => (model::smallest_flow_json(), Vec::new()),
        Some(from) => {
            let other = (from != depot).then(|| read(from)).transpose()?;
            let flows = &other.as_ref().unwrap_or(&line).flows;
            let gone = || format!("{from} follows no flow {} now", wanted.copy);
            let copy = (flows.iter().find(|flow| flow.name == wanted.copy)).ok_or_else(gone)?;
            let files = copy.stages.iter().filter_map(|stage| {
                let text = &stage.stage_file.as_ref()?.text;
                (!text.trim().is_empty()).then(|| FlowText {
                    stage: stage.stage.clone(),
                    text: text.clone(),
                    // One left behind by an older flow of the name is written
                    // over: no line tells of it.
                    read: String::new(),
                })
            });
            (model::line_flow_json(&copy.stages), files.collect())
        }
    };
    Ok(FlowSave {
        depot: depot.clone(),
        bead_type: kind.clone(),
        read: over,
        flow: serde_json::from_str(&text).ok(),
        files,
    })
}

/// Makes the flow and points the depot at it. The depot is pointed last, so
/// that no bead meets half a line, and a refusal on the way takes the new flow
/// back out.
pub(crate) fn make_line(
    client: &Client,
    yardr: &Yardr,
    wanted: &Wanted,
    back: Selected,
) -> Result<model::LineRestore, String> {
    let Wanted {
        depot, kind, name, ..
    } = wanted;
    // Read again: the name may have been taken since the form opened.
    name_held(name, &yardr.flows()?)?;
    let (text, files) = match wanted.copy.as_str() {
        "" => (model::smallest_flow_json(), Vec::new()),
        copy => store_line(yardr, copy)?,
    };
    let previous = yardr.depot_pointer(depot, kind)?;
    yardr.set_flow(name, &text)?;
    files
        .iter()
        .try_for_each(|(stage, text)| yardr.set_stage(name, stage, text))
        .and_then(|()| yardr.point_depot(depot, kind, Some(name)))
        .map_err(|why| match yardr.remove_flow(name) {
            Ok(()) => why,
            Err(_) => format!("{}. The flow {name} stays", why.trim_end_matches('.')),
        })?;
    // The line is made, whatever this read says: one it does not tell of has
    // no Undo, which could not know it again.
    let text = followed(client, depot, kind, name).ok().flatten();
    Ok(model::LineRestore {
        depot: depot.clone(),
        flow_type: kind.clone(),
        flow: name.clone(),
        text: text.unwrap_or_default(),
        previous,
        back,
    })
}

/// Undo: points the depot back, then removes the flow. Nothing where the
/// depot was pointed elsewhere since, or the flow was changed: its stages
/// would be kept nowhere.
fn unmake_line(client: &Client, yardr: &Yardr, made: &model::LineRestore) -> Result<(), String> {
    let (depot, kind, flow) = (&made.depot, &made.flow_type, &made.flow);
    if yardr.depot_pointer(depot, kind)?.as_ref() != Some(flow) {
        return Err(match kind.is_empty() {
            true => format!("{depot} doesn’t follow {flow} any more"),
            false => format!("{depot}’s {kind} beads don’t follow {flow} any more"),
        });
    }
    if followed(client, depot, kind, flow)?.as_ref() != Some(&made.text) {
        return Err(format!("{flow} changed since"));
    }
    yardr.point_depot(depot, kind, made.previous.as_deref())?;
    yardr.remove_flow(flow).map_err(|why| {
        format!(
            "{depot} is back, but the flow {flow} stays: {}",
            why.trim_end_matches('.')
        )
    })
}

impl Footplate {
    /// Whether this window may give a depot a line, or ask for one.
    pub(crate) fn makes_lines(&self) -> bool {
        self.line_changes().is_some()
    }

    /// The name the yard at an address gives the line that is asked for, where
    /// it makes it itself: for beads that have no flow of their own. One they
    /// have is not written over from here.
    fn given_name(&self, depot: &str, kind: &str) -> Option<String> {
        let model = self.model.as_ref().filter(|model| model.takes_lines())?;
        let read = model.depot(depot).filter(|depot| depot.error.is_empty())?;
        let free = !read.flows.iter().any(|flow| flow.flow_type == kind);
        (self.line_asked() && free).then(|| given(depot, kind))
    }

    /// The form, while the flow it was opened over is open in Build, or the
    /// Overview or the depot's page it was opened over stands. A view of a
    /// plugin has the pane whatever row is open.
    pub(crate) fn new_line_form(&self) -> Option<&BuildNewLine> {
        let model = self.model.as_ref()?;
        self.build_new_line.as_ref().filter(|form| {
            model.selected() == Some(&form.over)
                && self.panel.plugin.is_none()
                && match form.over {
                    Selected::Arrivals => !model.departures(),
                    Selected::Line(_) => true,
                    _ => model.building(),
                }
        })
    }

    /// Whether New Line… waits: a write of Build's is with the yard, whose
    /// answer may open another flow under the form, or the yard is away.
    fn new_line_waits(&self) -> bool {
        self.line_filing || self.reconnecting()
    }

    /// Whether Build's pickers have the rows that open the form, New Line…
    /// and the depots with no flow: where a press on one opens it now, or it
    /// stands and turns to it.
    pub(crate) fn offers_new_line(&self) -> bool {
        self.makes_lines() && (self.new_line_form().is_some() || !self.new_line_waits())
    }

    /// The depot a new line can be made for from what is in view: the one of
    /// the flow Build shows, the one whose page stands, or the Overview's
    /// first where the yard has no flow at all. None under
    /// anything that stands over them, the form too.
    pub(crate) fn new_line_depot(&self) -> Option<String> {
        let model = self.model.as_ref()?;
        if self.layer_over().is_some()
            || self.panel.plugin.is_some()
            || self.new_line_form().is_some()
            || !self.offers_new_line()
        {
            return None;
        }
        match model.selected()? {
            Selected::Flow(depot, _, _) if model.building() => Some(depot.clone()),
            // One whose flows could not be read may have the name.
            Selected::Line(depot) => {
                let read = (model.depot(depot)).filter(|depot| depot.error.is_empty());
                read.map(|depot| depot.name.clone())
            }
            Selected::Arrivals if !model.departures() => {
                first_line_depot(model).map(str::to_string)
            }
            _ => None,
        }
    }

    /// Where the person stands in Lines now.
    pub(crate) fn stood(&self) -> Option<Stood> {
        let model = self.model.as_ref()?;
        Some(Stood {
            row: model.selected().cloned(),
            view: model.flow_view(),
            departures: model.departures(),
            plugin: self.panel.plugin.is_some(),
        })
    }

    /// Whether the person stands still where they did as the write went. The
    /// yard tells of a depot that follows another flow before the write has
    /// answered, and the row of the one that was open is gone with it: the
    /// Overview, which the model opens then, is no place they went to, unless
    /// they opened it themself.
    fn stands_still(&self, from: &Stood) -> bool {
        let (Some(mut now), Some(model)) = (self.stood(), self.model.as_ref()) else {
            return false;
        };
        let gone = matches!(&from.row, Some(row @ Selected::Flow(..)) if !model.flow_stands(row));
        if gone && !self.overview_opened && now.row == Some(Selected::Arrivals) {
            now.row = from.row.clone();
        }
        now == *from
    }

    /// New Line…, and a pick of a depot with no flow: opens the form for
    /// `depot` with the focus in its name, and asks the yard's yardr for
    /// the flows there are. A form that stands turns to `depot` and keeps
    /// what was typed. None is opened while another write is with the yard.
    pub(crate) fn build_open_new_line(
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
            if !form.sending {
                form.depot = depot.to_string();
                form.said = None;
                window.focus(&form.field.focus_handle(cx), cx);
            }
            return cx.notify();
        }
        if self.new_line_waits() {
            return cx.notify();
        }
        let Some(over) = self.model.as_ref().and_then(|m| m.selected().cloned()) else {
            return;
        };
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. intake"));
        let kind = cx.new(|cx| InputState::new(window, cx).placeholder(ANY_TYPE));
        for input in [&field, &kind] {
            cx.subscribe_in(
                input,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter {
                        secondary: false,
                        shift: false,
                    } => this.build_make_line(cx),
                    InputEvent::Change => {
                        if let Some(form) = &mut this.build_new_line {
                            form.said = None;
                        }
                        cx.notify();
                    }
                    _ => {}
                },
            )
            .detach();
        }
        window.focus(&field.focus_handle(cx), cx);
        // A form that it covers waits under it, and a question goes.
        self.build_delete = None;
        // Its foot comes in view with it, in a low window too.
        self.build_foot_to = true;
        self.build_new_line = Some(BuildNewLine {
            depot: depot.to_string(),
            over,
            field,
            kind,
            copy: String::new(),
            starts: starts_picker(false, window, cx),
            flows: None,
            sending: false,
            said: None,
        });
        self.ask_new_line_flows(cx);
    }

    /// Asks the yard's yardr for the flows there are, which the form's list
    /// offers to copy and its name is held to. Of a yard at an address they are
    /// the ones its depots follow.
    fn ask_new_line_flows(&mut self, cx: &mut Context<Self>) {
        if self.line_asked()
            && let (Some(form), Some(model)) = (&mut self.build_new_line, &self.model)
        {
            form.flows = Some(Ok(followed_flows(model.depots())));
            return cx.notify();
        }
        let (Some(form), Some(yardr)) = (&self.build_new_line, self.switch_yardr()) else {
            return;
        };
        let field = form.field.clone();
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

    /// Esc or Cancel: the track stands again, or the page.
    pub(crate) fn build_cancel_new_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.build_new_line = None;
        window.focus(&self.focus.clone(), cx);
        cx.notify();
    }

    /// Gives the Starts as list its choices at the start of a frame.
    pub(super) fn sync_new_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let given = (self.build_new_line.as_ref()).is_some_and(|form| {
            let kind = form.kind.read(cx).value();
            self.given_name(&form.depot, kind.trim()).is_some()
        });
        let Some(form) = &mut self.build_new_line else {
            return;
        };
        // A yard that takes a line whole copies one of a repository as well.
        let mut store: Vec<String> = (form.flows.iter().flatten().flatten())
            .filter(|flow| flow.source == "store" || given)
            .map(|flow| flow.name.clone())
            .collect();
        store.dedup();
        let choices = starts_choices(&store, "new line");
        let chosen = form.copy.clone();
        form.starts
            .sync(choices, &chosen, starts_picker, window, cx);
    }

    /// Whether the focus is in one of the form's fields, or its list is open.
    /// A form that waits out of view has no key.
    pub(super) fn new_line_focused(&self, window: &Window, cx: &App) -> bool {
        self.new_line_form().is_some_and(|form| {
            (form.field.focus_handle(cx).is_focused(window))
                || form.kind.focus_handle(cx).is_focused(window)
                || form.starts.is_open(cx)
        })
    }

    /// Why Make Line is off, if it is: words of nothing where nothing needs
    /// saying. The line that is made is read anew before the write, so it
    /// waits for no read of the depot's line.
    fn new_line_held(&self, form: &BuildNewLine, cx: &App) -> Result<(), String> {
        let flows = match &form.flows {
            None => return Err(String::new()),
            Some(Err(why)) => return Err(why.clone()),
            Some(Ok(flows)) => flows,
        };
        let kind = form.kind.read(cx).value();
        kind_held(kind.trim())?;
        if self.given_name(&form.depot, kind.trim()).is_none() {
            name_held(&form.field.read(cx).value(), flows)?;
        }
        match self.line_filing || self.reconnecting() || !self.makes_lines() {
            true => Err(String::new()),
            false => Ok(()),
        }
    }

    /// Enter or Make Line. The form stands until the yard has taken it, so
    /// that a refusal leaves what was typed. The yardmaster of a yard at an
    /// address is asked for the line.
    pub(crate) fn build_make_line(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.new_line_form() else {
            return;
        };
        if self.new_line_held(form, cx).is_err() {
            return;
        }
        let over = form.over.clone();
        let wanted = Wanted {
            depot: form.depot.clone(),
            kind: form.kind.read(cx).value().trim().to_string(),
            name: form.field.read(cx).value().to_string(),
            copy: form.copy.clone(),
        };
        if let Some(name) = self.given_name(&wanted.depot, &wanted.kind) {
            let field = form.field.clone();
            return self.make_far_line(Wanted { name, ..wanted }, field, cx);
        }
        if self.line_asked() {
            self.build_new_line = None;
            let asked = model::LineAsked::Made {
                depot: &wanted.depot,
                kind: &wanted.kind,
                line: &wanted.name,
                copy: &wanted.copy,
            };
            return self.ask_for_line(asked, cx);
        }
        let (depot, name) = (wanted.depot.clone(), wanted.name.clone());
        let open = Selected::Flow(depot, name, wanted.kind.clone());
        self.write_line(
            ("Not made", Some(form.field.clone())),
            move |client, yardr| Ok(make_line(client, yardr, &wanted, over)?.applied()),
            Some(open),
            cx,
        );
    }

    /// Makes the line at a yard of another machine, in one call. It has no
    /// Undo: Build's way back to the depot's own flow is one.
    fn make_far_line(&mut self, wanted: Wanted, field: Entity<InputState>, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let follows = |depot: &&FlowDepot| depot.flows.iter().any(|f| f.name == wanted.copy);
        let own = model.depot(&wanted.depot).filter(follows);
        let from = own.or_else(|| model.depots().iter().find(follows));
        let from = from.map(|depot| depot.name.clone());
        let open = Selected::Flow(
            wanted.depot.clone(),
            wanted.name.clone(),
            wanted.kind.clone(),
        );
        self.write_line_with(
            ("Not made", Some(field)),
            move |client, me| {
                let save = far_line(client, &wanted, from.as_deref())?;
                client.put_depot_flow(&save, me, true).map_err(|err| {
                    match model::answer_lost(&err) {
                        true => format!("No answer came, and it may have been made: {err}"),
                        false => err.to_string(),
                    }
                })?;
                let made = model::LineRestore {
                    depot: wanted.depot,
                    flow_type: wanted.kind,
                    flow: wanted.name,
                    text: String::new(),
                    previous: None,
                    back: Selected::Arrivals,
                };
                Ok(made.applied())
            },
            Some(open),
            cx,
        );
    }

    /// Undo of a new line, which opens again what was open before it was made.
    pub(crate) fn undo_new_line(&mut self, made: model::LineRestore, cx: &mut Context<Self>) {
        let back = made.back.clone();
        self.write_line(
            ("Couldn’t undo", None),
            move |client, yardr| {
                unmake_line(client, yardr, &made)?;
                Ok(made.undone())
            },
            Some(back),
            cx,
        );
    }

    /// Runs `write` by the switch's yardr as the operator, off the window's
    /// thread. `form` is what a refusal's words begin with, and the field of
    /// the form it was made from, which stands with its fields off until the
    /// answer: a refusal is said in it where it is in view, and in the toast
    /// where it is not or there is none. Where the write went the yard's flows
    /// are read again and `open` is opened in Build, but for a person who has
    /// gone elsewhere meanwhile; with none, what is open stays.
    pub(super) fn write_line(
        &mut self,
        form: (&'static str, Option<Entity<InputState>>),
        write: impl FnOnce(&Client, &Yardr) -> Result<model::Notice, String> + Send + 'static,
        open: Option<Selected>,
        cx: &mut Context<Self>,
    ) {
        let Some(yardr) = self.station_cli() else {
            return;
        };
        self.write_line_with(form, move |client, _| write(client, &yardr), open, cx)
    }

    /// The same by the yard's own calls, as the person `write` is told.
    fn write_line_with(
        &mut self,
        (failure, field): (&'static str, Option<Entity<InputState>>),
        write: impl FnOnce(&Client, &str) -> Result<model::Notice, String> + Send + 'static,
        open: Option<Selected>,
        cx: &mut Context<Self>,
    ) {
        let from = self.stood();
        self.overview_opened = false;
        self.line_filing = true;
        self.build_undo = None;
        if let Some(field) = &field {
            if let Some((sending, said)) = self.line_form(field) {
                *sending = true;
                *said = None;
            }
            // A field that is off has no keys: the window has them.
            let (focus, handle) = (self.focus.clone(), self.handle);
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, w, cx| w.focus(&focus, cx));
            });
        }
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |client, me| write(client, me),
            move |this, result, cx| {
                let result =
                    result.map_err(|why| format!("{failure}: {}.", why.trim_end_matches('.')));
                let mut told = false;
                if this.session == session {
                    this.line_filing = false;
                    this.build_undo = result.as_ref().ok().and_then(undo_of);
                    if let Some(field) = &field {
                        told = this.line_answered(field, result.as_ref().err(), cx);
                    }
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
                let went = result.is_ok();
                this.change_in(session, cx, |m| {
                    match result {
                        Ok(done) => m.notice = done,
                        Err(said) if !told => m.notice = model::Notice::fault(said),
                        Err(_) => {}
                    }
                    Vec::new()
                });
                if went {
                    this.open_line_in(session, open, from, cx);
                }
            },
        );
        cx.notify();
    }

    /// The form with `field` that a line is written from, a new line's or its
    /// name's: whether it is with the yard, and what was said in it.
    fn line_form(
        &mut self,
        field: &Entity<InputState>,
    ) -> Option<(&mut bool, &mut Option<String>)> {
        match &mut self.build_new_line {
            Some(form) if form.field == *field => Some((&mut form.sending, &mut form.said)),
            _ => (self.build_rename.as_mut())
                .filter(|open| open.field == *field)
                .map(|open| (&mut open.sending, &mut open.said)),
        }
    }

    /// The answer of a line written from the form with `field`: where it went
    /// the form has done its work and shuts, and where it was refused it stands
    /// as it was typed, with `why` in it. One shut meanwhile, or opened since,
    /// is left. Whether the form says it, in view.
    fn line_answered(
        &mut self,
        field: &Entity<InputState>,
        why: Option<&String>,
        cx: &mut Context<Self>,
    ) -> bool {
        let new = self
            .new_line_form()
            .is_some_and(|form| form.field == *field);
        let shown = (new || self.build_rename_shown()) && !self.sheet_open();
        let Some((sending, said)) = self.line_form(field) else {
            return false;
        };
        *sending = false;
        *said = why.cloned();
        if why.is_none() {
            self.build_new_line.take_if(|form| form.field == *field);
            self.build_rename.take_if(|open| open.field == *field);
            return false;
        }
        if shown {
            self.build_foot_to = new;
            self.focus_back(field.focus_handle(cx), cx);
        }
        shown
    }

    /// Reads the yard's flows, then opens `open`, a flow in Build or a depot's
    /// page if any, where the person stands still where they did
    /// ([`Footplate::stands_still`]): what was just made is in no read before
    /// this one.
    pub(crate) fn open_line_in(
        &mut self,
        session: u64,
        open: Option<Selected>,
        from: Option<Stood>,
        cx: &mut Context<Self>,
    ) {
        let stamp = self.stamp_in(session);
        self.ask_in(
            session,
            cx,
            |client, _| client.flows(),
            move |this, flows, cx| match flows {
                Ok(board) => {
                    // Where the open flow is gone from this read, the model
                    // opens another by itself: what stood is asked first.
                    let stays = this.session == session
                        && from.as_ref().is_some_and(|from| this.stands_still(from));
                    this.fresh_in(session, model::Read::Flows, stamp, cx, |m| m.flows(board));
                    // What is open in the flow's panel waits for its flow.
                    if let Some(open) = open.filter(|_| stays) {
                        this.row_to.set(true);
                        this.change_in(session, cx, |m| m.open_line(open));
                    }
                }
                Err(_) => {
                    this.read_failed_in(session, model::Read::Flows, stamp, true, cx);
                }
            },
        );
    }

    /// The way to a first line of `depot` on a page that has no flow of it to
    /// draw, where this window may make one.
    pub(crate) fn first_line_button(&self, depot: &str, cx: &mut Context<Self>) -> Option<Button> {
        let depot = depot.to_string();
        self.makes_lines().then(|| {
            ui::button_filled("build new line", NEW_LINE)
                .disabled(self.new_line_waits())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.build_open_new_line(&depot, window, cx)
                }))
        })
    }

    /// New Line… in the head of the page of `depot`, which has lines, where
    /// this window may make one.
    pub(crate) fn more_line_button(&self, depot: &str, cx: &mut Context<Self>) -> Option<Button> {
        let depot = depot.to_string();
        let tip = commands::tip(commands::Id::MakeLine);
        self.makes_lines().then(|| {
            ui::button_bezel("depot new line", NEW_LINE)
                .map(|button| ui::tipped(button, "depot new line", tip))
                .disabled(self.new_line_waits())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.build_open_new_line(&depot, window, cx)
                }))
        })
    }

    /// The form, in the track's place, the Overview's or a depot's page's,
    /// each with its own margin. Over the Overview, which has no depot picker
    /// in its head, a yard of several depots picks one here.
    pub(crate) fn build_new_line_block(
        &self,
        model: &Model,
        form: &BuildNewLine,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        // Side by side where each has room to be read, else one under another.
        let column = |title: &'static str| {
            div()
                .flex_1()
                .min_w(rems(9.))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(title),
                )
        };
        let picks = form.over == Selected::Arrivals
            && Self::build_depot_choices(model, self.offers_new_line()).len() > 1;
        let margin = match form.over {
            Selected::Flow(..) => build_margin(pane),
            _ => LINES_SIDE,
        };
        let kind = form.kind.read(cx).value().trim().to_string();
        let held = self.new_line_held(form, cx);
        let given = self.given_name(&form.depot, &kind);
        let unread = matches!(form.flows, Some(Err(_)));
        // What holds it is of what is typed, not of what is on its way.
        let why = held
            .as_ref()
            .err()
            .filter(|why| !why.is_empty() && !unread && !form.sending)
            .cloned();
        // While the line is made the board may have it already as the one the
        // depot follows.
        let says = match form.flows.is_none() && !form.field.read(cx).value().is_empty() {
            _ if form.sending => String::new(),
            true => FLOWS_AWAITED.to_string(),
            false => follows_now(model.depot(&form.depot), &form.depot, &kind),
        };
        let failed = match &form.flows {
            Some(Err(why)) => Some(read_failed(
                "new line unread",
                "The yard’s flows could not be read.",
                why,
                ui::button_bezel("new line again", "Try Again").on_click(cx.listener(
                    |this, _, _, cx| {
                        if let Some(form) = &mut this.build_new_line {
                            form.flows = None;
                        }
                        this.ask_new_line_flows(cx);
                    },
                )),
                palette,
            )),
            _ => None,
        };
        let make = held
            .is_ok()
            .then(|| cx.listener(|this, _, _, cx| this.build_make_line(cx)));
        div()
            .debug_selector(|| "new line".to_string())
            .key_context(keys::FORM_CONTEXT)
            .mx(px(margin))
            .mt_4()
            .mb_4()
            .p_4()
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(match picks {
                        true => "New line".to_string(),
                        false => format!("New line for {}", form.depot),
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .when(picks, |el| {
                        el.child(column("Depot").child(self.build_depot_picker(&form.depot, None)))
                    })
                    .child(
                        column("Name")
                            .debug_selector(|| "new line name".to_string())
                            .map(|el| match &given {
                                // The yard names it, so there is nothing to type.
                                Some(name) => el.child(
                                    div()
                                        .debug_selector({
                                            let at = format!("new line given {name}");
                                            move || at.clone()
                                        })
                                        .text_size(rems(TYPE_BODY))
                                        .child(name.clone()),
                                ),
                                None => el.child(kit_input(&form.field).disabled(form.sending)),
                            }),
                    )
                    .child(
                        column("Bead type")
                            .debug_selector(|| "new line type".to_string())
                            .child(kit_input(&form.kind).disabled(form.sending)),
                    )
                    .child(
                        column("Starts as")
                            .debug_selector(|| "new line starts".to_string())
                            .child(
                                kit_select(&form.starts)
                                    .placeholder(SMALLEST)
                                    .disabled(form.sending),
                            ),
                    ),
            )
            .children(failed)
            .children((form.said.clone()).map(|why| fault_line("new line refused", why, palette)))
            .children(why.map(|why| {
                div()
                    .debug_selector(|| "new line held".to_string())
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.warn)
                    .child(why)
            }))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .children(self.build_foot_in_view())
                    .child(
                        div()
                            .debug_selector(|| format!("new line says {says}"))
                            .flex_1()
                            .min_w(rems(9.))
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .child(says.clone()),
                    )
                    // The two stand together, also where they stand under
                    // the words.
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .gap_2()
                            .child(ui::button_bezel("new line cancel", "Cancel").on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.build_cancel_new_line(window, cx)
                                }),
                            ))
                            .child(
                                ui::button_filled(
                                    "new line make",
                                    match form.sending {
                                        true => "Making…",
                                        false if given.is_some() => "Make Line",
                                        false => self.line_act("Make Line"),
                                    },
                                )
                                .disabled(make.is_none())
                                .when_some(make, |el, click| el.on_click(click)),
                            ),
                    ),
            )
    }
}

/// Whether the yard's flows were read for `depot` and it has none.
pub(crate) fn flowless(depot: &FlowDepot) -> bool {
    depot.flows.is_empty() && depot.error.is_empty()
}

/// What the new line takes over from: for the beads of the type `kind` alone,
/// where one is typed, what the depot's others go on with. A depot may have
/// lines for some types and none of its own: then a new one of its own is for
/// the beads of the other types.
fn follows_now(depot: Option<&FlowDepot>, name: &str, kind: &str) -> String {
    let of = |kind: &str| {
        let mut flows = depot.into_iter().flat_map(|depot| &depot.flows);
        flows.find(|flow| flow.flow_type == kind)
    };
    let typed = depot.is_some_and(|depot| !depot.flows.is_empty());
    match (kind.is_empty(), of(kind), of("")) {
        (true, Some(flow), _) => {
            format!("Takes over from {}, which {name} follows now.", flow.name)
        }
        (true, None, _) if typed => {
            format!("For {name}’s beads that follow no flow now. Its other lines stay as they are.")
        }
        (true, None, _) => format!("{name} follows no flow now."),
        (false, Some(flow), _) => format!(
            "Takes over from {}, which {name}’s {kind} beads follow now.",
            flow.name
        ),
        (false, None, Some(own)) => {
            format!(
                "For {name}’s {kind} beads. The others stay on {}.",
                own.name
            )
        }
        (false, None, None) if typed => {
            format!("For {name}’s {kind} beads. Its other lines stay as they are.")
        }
        (false, None, None) => {
            format!("For {name}’s {kind} beads. The others follow no flow.")
        }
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
            flow_type: String::new(),
            flow: "drafts-line".into(),
            text: model::smallest_flow_json(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The form says what a new line is for: a depot with lines for some types
    /// alone has beads that follow none, and is not one with no flow.
    #[test]
    fn a_new_line_says_whose_beads_it_takes() {
        let depot = |flows| -> FlowDepot {
            serde_json::from_value(json!({"name": "web", "flows": flows})).unwrap()
        };
        let own = depot(json!([{"name": "default"}, {"name": "art", "type": "design"}]));
        let typed = depot(json!([{"name": "art", "type": "design"}]));
        let none = depot(json!([]));
        for (depot, kind, says) in [
            (&own, "", "Takes over from default, which web follows now."),
            (
                &own,
                "design",
                "Takes over from art, which web’s design beads follow now.",
            ),
            (
                &own,
                "chore",
                "For web’s chore beads. The others stay on default.",
            ),
            (
                &typed,
                "",
                "For web’s beads that follow no flow now. Its other lines stay as they are.",
            ),
            (
                &typed,
                "chore",
                "For web’s chore beads. Its other lines stay as they are.",
            ),
            (&none, "", "web follows no flow now."),
            (
                &none,
                "chore",
                "For web’s chore beads. The others follow no flow.",
            ),
        ] {
            assert_eq!(follows_now(Some(depot), "web", kind), says);
        }
    }
}
