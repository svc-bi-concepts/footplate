//! Assign…: beads that travel with no flow, which have no depot, are put on a
//! line of one. It is asked for as the kit's `Dialog` over Lines, for one bead
//! by its row's button or for all of them by the head's and the Overview's. A
//! line that is not there yet is made in the same form, as New Line… makes one
//! (`build/newline.rs`), and New Depot… has the depot's own form over this one,
//! which goes on with the depot once it stands. The writes go through the
//! switch's yardr as the operator ([`put`]); a yard at an address takes none of
//! them, so its yardmaster is asked in their line, unsent. There is no Undo:
//! yardr gives a bead another depot, but never none again.

use gpui::{
    Context, Div, Entity, FocusHandle, Focusable as _, WeakEntity, Window, div, prelude::*, rems,
};
use gpui_kit::component::{
    Disableable as _,
    dialog::{Dialog, DialogFooter},
    input::{InputEvent, InputState},
};

use super::Footplate;
use super::build::{self, LineChanges, LineWanted};
use super::chrome::{LeaveStep, fault_line};
use super::depots::{FORM_WIDE, named};
use super::ui::{
    Choice, Picker, button_bezel, button_filled, in_row, input as kit_input, select,
    set_input_value, setting_note,
};
use crate::api::{Client, Flow, FlowBead, FlowDepot};
use crate::model::{self, Model, Selected};
use crate::names;
use crate::setup::{ListedFlow, Yardr};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL};

pub(crate) const ASSIGN: &str = "Assign…";
pub(crate) const ASSIGN_ALL: &str = "Assign All…";

/// The last row of the depots, and its value there, which is no depot's name.
const NEW_DEPOT: &str = "New Depot…";
pub(crate) const NEW_DEPOT_KEY: &str = "\0\0depot";

/// How many beads the form names, before it counts the rest.
const NAMED: usize = 4;

/// A bead of the form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Loose {
    pub(crate) id: String,
    title: String,
    kind: String,
}

pub(crate) struct AssignForm {
    pub(crate) beads: Vec<Loose>,
    /// The depot that was picked, or [`NEW_DEPOT_KEY`]: the only one of the
    /// yard stands for none.
    pub(crate) depot: Option<String>,
    /// The line that was picked, by [`line_key`], or `build::NEW_LINE_KEY`:
    /// what the depot has for the beads stands for none.
    pub(crate) line: Option<String>,
    /// A new line's name, and the one that was offered: the field follows it
    /// until something else is typed.
    pub(crate) name: Entity<InputState>,
    offered: String,
    /// The store flow a new line starts as a copy of, empty for the smallest.
    copy: String,
    depots: Picker,
    lines: Picker,
    starts: Picker,
    /// The yard's flows, whose names a new line can't have.
    flows: Option<Result<Vec<ListedFlow>, String>>,
    pub(crate) busy: bool,
    pub(crate) said: Option<String>,
}

/// Where the form as it stands would put its beads.
enum Onto<'a> {
    Nowhere,
    /// A line of the depot.
    Line(&'a FlowDepot, &'a Flow),
    /// One that is to be made there.
    NewLine(&'a FlowDepot),
    /// A depot that is to be made, which a yard at an address is asked for.
    NewDepot,
}

/// What [`put`] is to do.
struct Wanted {
    beads: Vec<String>,
    line: LineWanted,
    make: bool,
}

/// What came of it: the beads that are on the line now, whether that was made,
/// and why the rest are not.
#[derive(Default)]
struct Put {
    gone: Vec<String>,
    made: bool,
    why: Option<String>,
}

/// The value a line has in the list: two of a depot can have one name.
pub(crate) fn line_key(line: &str, kind: &str) -> String {
    format!("{line}\0{kind}")
}

/// The type that all of `beads` have; none where they differ, or none is told.
fn common(beads: &[Loose]) -> Option<&str> {
    let first = beads.first()?.kind.as_str();
    (!first.is_empty() && beads.iter().all(|bead| bead.kind == first)).then_some(first)
}

/// Whether `depot` has a line of its own, for every bead with no other.
fn own_line(depot: &FlowDepot) -> bool {
    depot.flows.iter().any(|flow| flow.flow_type.is_empty())
}

/// The line `depot` has for `beads`: that of their type, or its own.
fn line_for<'a>(depot: &'a FlowDepot, beads: &[Loose]) -> Option<&'a Flow> {
    let of = |kind: &str| depot.flows.iter().find(|flow| flow.flow_type == kind);
    common(beads).and_then(of).or_else(|| of(""))
}

/// The type of bead a new line of `depot` called `name` is for: a depot that
/// has a line keeps it for the rest, and one with none has this as its own.
fn new_kind<'a>(depot: &FlowDepot, name: &'a str) -> &'a str {
    match own_line(depot) {
        true => name,
        false => "",
    }
}

/// A name for a new line of `depot`, which no flow of `taken` has: the depot's
/// own is called as the depot, and one beside that as the beads it is for.
/// Empty where there is none to offer.
fn offer(depot: &FlowDepot, beads: &[Loose], taken: &[ListedFlow]) -> String {
    let free = |name: &str| !taken.iter().any(|flow| flow.name == name);
    if own_line(depot) {
        let kind = common(beads).filter(|kind| free(kind));
        let lined = |kind: &str| depot.flows.iter().any(|flow| flow.flow_type == kind);
        return kind.filter(|kind| !lined(kind)).unwrap_or("").to_string();
    }
    let name: String = (depot.name.chars())
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-');
    match name {
        "" => String::new(),
        name if free(name) => name.to_string(),
        name => (2..)
            .map(|at| format!("{name}-{at}"))
            .find(|name| free(name))
            .unwrap_or_default(),
    }
}

/// Puts the beads on the line, off the window's thread, and makes it first
/// where it is new. The yard's flows are read after that, so that a line that
/// is gone takes none; each bead is read right before it is written, and one
/// that has a depot by then is left where it is. It stops at the first that
/// does not go.
fn put(client: &Client, yardr: &Yardr, wanted: &Wanted) -> Put {
    let mut put = Put::default();
    if let Err(why) = put_each(client, yardr, wanted, &mut put) {
        put.why = Some(why);
    }
    put
}

fn put_each(client: &Client, yardr: &Yardr, wanted: &Wanted, put: &mut Put) -> Result<(), String> {
    let LineWanted {
        depot, kind, name, ..
    } = &wanted.line;
    if wanted.make {
        build::make_line(client, yardr, &wanted.line, Selected::NoLine)?;
        put.made = true;
    }
    let board = client
        .flows()
        .map_err(|err| format!("The lines could not be read: {err}"))?;
    let told = board.depots.iter().find(|told| told.name == *depot);
    let (told, line) = told
        .and_then(|told| {
            let line =
                (told.flows.iter()).find(|flow| flow.name == *name && flow.flow_type == *kind)?;
            Some((told, line))
        })
        .ok_or_else(|| format!("{depot} doesn’t follow {name} any more."))?;
    for id in &wanted.beads {
        let bead = yardr.bead_now(id)?;
        if !bead.depot.is_empty() {
            return Err(format!("{id} is in {} by now.", bead.depot));
        }
        let to = model::assign_type(told, kind, &bead.kind)?;
        yardr
            .give_bead(id, &bead.revision, depot, to.as_deref())
            .map_err(|why| format!("{id}: {why}"))?;
        put.gone.push(id.clone());
        let first = line.stages.first().map(|stage| stage.stage.as_str());
        if let Some(first) = first
            && !line.stages.iter().any(|stage| stage.stage == bead.stage)
        {
            yardr
                .put_bead_at(id, first)
                .map_err(|why| format!("{id} is in {depot}, but not at {first}: {why}"))?;
        }
    }
    Ok(())
}

/// A picker of the form, whose pick `set` takes in.
fn picker(
    set: fn(&mut AssignForm, String),
) -> impl Fn(bool, &mut Window, &mut Context<Footplate>) -> Picker {
    move |search, window, cx| {
        Picker::new(
            search,
            move |this, value, window, cx| {
                let Some(form) = this.assign.as_mut().filter(|form| !form.busy) else {
                    return;
                };
                form.said = None;
                set(form, value);
                this.assign_picked(window, cx);
            },
            window,
            cx,
        )
    }
}

fn set_depot(form: &mut AssignForm, value: String) {
    if form.depot.as_ref() != Some(&value) {
        form.line = None;
    }
    form.depot = Some(value);
}

fn set_line(form: &mut AssignForm, value: String) {
    form.line = Some(value);
}

fn set_copy(form: &mut AssignForm, value: String) {
    form.copy = value;
}

impl AssignForm {
    fn onto<'a>(&self, model: &'a Model) -> Onto<'a> {
        if self.depot.as_deref() == Some(NEW_DEPOT_KEY) {
            return Onto::NewDepot;
        }
        let read = || model.depots().iter().filter(|depot| depot.error.is_empty());
        let depot = match &self.depot {
            Some(name) => read().find(|depot| depot.name == *name),
            None if read().count() == 1 => read().next(),
            None => None,
        };
        let Some(depot) = depot else {
            return Onto::Nowhere;
        };
        let picked = |key: &String| {
            (depot.flows.iter()).find(|flow| line_key(&flow.name, &flow.flow_type) == *key)
        };
        let line = match &self.line {
            Some(key) if key == build::NEW_LINE_KEY => return Onto::NewLine(depot),
            Some(key) => picked(key),
            None => None,
        };
        match line.or_else(|| line_for(depot, &self.beads)) {
            Some(line) => Onto::Line(depot, line),
            None if depot.flows.is_empty() => Onto::NewLine(depot),
            None => Onto::Nowhere,
        }
    }

    fn typed(&self, cx: &gpui::App) -> String {
        self.name.read(cx).value().trim().to_string()
    }

    fn ids(&self) -> Vec<&str> {
        self.beads.iter().map(|bead| bead.id.as_str()).collect()
    }
}

impl Footplate {
    /// Opens the form of the `lines-assign` shots once its beads are read: for
    /// the first, or in `lines-assign-new` for all of them with a new line.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_assign(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
        if self.assign_posed || !state.starts_with("lines-assign") {
            return;
        }
        let beads: Vec<String> = (self.model.iter())
            .flat_map(|model| model.unassigned())
            .map(|bead| bead.bead.clone())
            .collect();
        if beads.is_empty() || self.assigns_beads().is_none() {
            return;
        }
        self.assign_posed = true;
        if state == "lines-assign-rows" {
            return;
        }
        let new = state == "lines-assign-new";
        self.open_assign(&beads[..if new { beads.len() } else { 1 }], window, cx);
        let first = (self.model.iter())
            .flat_map(|model| model.depots())
            .find(|depot| depot.error.is_empty())
            .map(|depot| depot.name.clone());
        if let Some(form) = self.assign.as_mut() {
            form.depot = first;
            form.line = new.then(|| build::NEW_LINE_KEY.to_string());
        }
    }

    /// How a bead with no flow gets a line from this window, if it can: here,
    /// or by the yardmaster of a yard at an address.
    pub(crate) fn assigns_beads(&self) -> Option<LineChanges> {
        let how = self.line_changes().filter(|_| self.down.is_none())?;
        match how {
            LineChanges::Here => self.depot_cli().map(|_| how),
            LineChanges::Asked => self.yardmaster_line().map(|_| how),
            // No bead waits with the changes of a line.
            LineChanges::Draft => None,
        }
    }

    /// The button that opens the form for `beads`, where this window can.
    pub(crate) fn assign_button(
        &self,
        id: String,
        label: &'static str,
        beads: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        self.assigns_beads()?;
        let button = in_row(button_bezel(id, label));
        Some(button.on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.open_assign(&beads, window, cx);
        })))
    }

    /// Assign…: the form stands for those of `beads` that have no flow still.
    pub(crate) fn open_assign(
        &mut self,
        beads: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.assigns_beads().is_none() || self.assign.is_some() {
            return;
        }
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let loose = |bead: &FlowBead| Loose {
            id: bead.bead.clone(),
            title: bead.title.clone(),
            kind: bead.bead_type.clone(),
        };
        let beads: Vec<Loose> = (model.unassigned().iter())
            .filter(|bead| beads.contains(&bead.bead))
            .map(loose)
            .collect();
        if !beads.is_empty() {
            self.stand_assign(beads, window, cx);
        }
    }

    pub(crate) fn stand_assign(
        &mut self,
        beads: Vec<Loose>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.next_act();
        self.drop_removals();
        self.shut_go_to(window, cx);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. research"));
        cx.subscribe_in(
            &name,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter { .. } => this.assign_now(cx),
                InputEvent::Change => {
                    if let Some(form) = this.assign.as_mut() {
                        form.said = None;
                    }
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        self.assign_back = window.focused(cx);
        self.assign = Some(AssignForm {
            beads,
            depot: None,
            line: None,
            name,
            offered: String::new(),
            copy: String::new(),
            depots: picker(set_depot)(false, window, cx),
            lines: picker(set_line)(false, window, cx),
            starts: picker(set_copy)(false, window, cx),
            flows: None,
            busy: false,
            said: None,
        });
        window.blur(cx);
        self.ask_assign_flows(cx);
    }

    /// Cancel, or Esc. Beads that are on their way are not recalled: the
    /// window says what came of them.
    pub(crate) fn leave_assign(&mut self, cx: &mut Context<Self>) {
        self.assign = None;
        cx.notify();
    }

    /// What a pick leads to. New Depot… has its own form over this one, on a
    /// yard of this machine; a new line's name has the keys.
    fn assign_picked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let here = self.assigns_beads() == Some(LineChanges::Here);
        let Some(form) = self.assign.as_mut() else {
            return;
        };
        if here && form.depot.as_deref() == Some(NEW_DEPOT_KEY) {
            form.depot = None;
            return self.new_depot(window, cx);
        }
        let name = form.name.focus_handle(cx);
        let new = (self.model.as_ref()).is_some_and(|model| {
            (self.assign.as_ref()).is_some_and(|form| matches!(form.onto(model), Onto::NewLine(_)))
        });
        if new {
            cx.defer_in(window, move |_, window, cx| window.focus(&name, cx));
        }
    }

    /// A depot that was made over this form is the one its beads go to. Whether
    /// the form stands for it.
    pub(crate) fn assign_depot_made(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        let Some(form) = self.assign.as_mut() else {
            return false;
        };
        form.depot = Some(name.to_string());
        form.line = None;
        self.ask_assign_flows(cx);
        self.open_line_in(self.session, None, None, cx);
        true
    }

    /// The yard's flows, which a new line can be a copy of and whose names it
    /// can't have. Of a yard at an address they are the ones its depots follow.
    fn ask_assign_flows(&mut self, cx: &mut Context<Self>) {
        let far = self.assigns_beads() == Some(LineChanges::Asked);
        if far && let (Some(form), Some(model)) = (&mut self.assign, &self.model) {
            form.flows = Some(Ok(build::followed_flows(model.depots())));
            return cx.notify();
        }
        let (Some(form), Some(cli)) = (self.assign.as_ref(), self.depot_cli()) else {
            return;
        };
        let field = form.name.clone();
        self.on_yardr(
            cx,
            move || cli.flows(),
            move |this, flows, cx| {
                // Another form may have been opened meanwhile.
                if let Some(form) = this.assign.as_mut().filter(|form| form.name == field) {
                    form.flows = Some(flows);
                    cx.notify();
                }
            },
        );
    }

    /// Why the form's button is off, if it is: words of nothing where nothing
    /// needs saying.
    fn assign_held(&self, form: &AssignForm, cx: &gpui::App) -> Result<(), String> {
        let (Some(model), false) = (self.model.as_ref(), form.busy) else {
            return Err(String::new());
        };
        if self.assigns_beads().is_none() {
            return Err("The yard does not answer now. Try again once it does.".to_string());
        }
        let name = form.typed(cx);
        let (depot, kind) = match form.onto(model) {
            Onto::Nowhere => return Err(String::new()),
            Onto::NewDepot => return Ok(()),
            Onto::Line(depot, line) => (depot, line.flow_type.as_str()),
            Onto::NewLine(depot) => {
                match &form.flows {
                    None => return Err(String::new()),
                    Some(Err(why)) => return Err(why.clone()),
                    Some(Ok(flows)) => build::line_name_held(&name, flows)?,
                }
                let kind = new_kind(depot, &name);
                if depot.flows.iter().any(|flow| flow.flow_type == kind) {
                    return Err(format!(
                        "{} has a line for {kind} beads already.",
                        depot.name
                    ));
                }
                (depot, kind)
            }
        };
        (form.beads.iter())
            .try_for_each(|bead| model::assign_type(depot, kind, &bead.kind).map(|_| ()))
    }

    /// What the form says of what it would do.
    fn assign_note(&self, form: &AssignForm, cx: &gpui::App) -> Option<String> {
        let model = self.model.as_ref()?;
        let one = form.beads.len() == 1;
        let name = form.typed(cx);
        let (depot, kind, first) = match form.onto(model) {
            Onto::Nowhere => return None,
            Onto::NewDepot => {
                return Some(
                    "The yardmaster adds a depot, once you give the address to clone it from."
                        .to_string(),
                );
            }
            Onto::Line(depot, line) => {
                let first = (line.stages.first()).map(|at| names::stage(&line.stages, &at.stage));
                (depot, line.flow_type.as_str(), first)
            }
            // A copy's stages are not read here.
            Onto::NewLine(depot) => {
                let first = form
                    .copy
                    .is_empty()
                    .then(|| names::alone("backlog").to_string());
                (depot, new_kind(depot, &name), first)
            }
        };
        let mut said = Vec::new();
        if matches!(form.onto(model), Onto::NewLine(_)) && own_line(depot) && name.is_empty() {
            return Some(format!(
                "Its name is also the type of bead it is for, since {} has a line already.",
                depot.name
            ));
        }
        if matches!(form.onto(model), Onto::NewLine(_)) && own_line(depot) && !kind.is_empty() {
            said.push(format!(
                "The line is for the {kind} beads of {}, whose others keep theirs.",
                depot.name
            ));
        }
        let turned: Vec<(&str, String)> = (form.beads.iter())
            .filter_map(|bead| {
                let to = model::assign_type(depot, kind, &bead.kind).ok()??;
                (!to.is_empty()).then_some((bead.id.as_str(), to))
            })
            .collect();
        if let Some((_, to)) = turned.first() {
            let ids: Vec<&str> = turned.iter().map(|(id, _)| *id).collect();
            said.push(match (one, ids.len() == form.beads.len()) {
                (true, _) => format!("It becomes a {to} bead."),
                (_, true) => format!("They become {to} beads."),
                (_, false) if ids.len() == 1 => format!("{} becomes a {to} bead.", ids[0]),
                _ => format!("{} become {to} beads.", model::build_names(&ids)),
            });
        }
        let first = first.unwrap_or("the line’s first stage".to_string());
        said.push(match one {
            true => format!("It keeps its stage if the line has it, and starts at {first} if not."),
            false => {
                format!("Each keeps its stage if the line has it, and starts at {first} if not.")
            }
        });
        let they = if one { "It" } else { "They" };
        said.push(format!(
            "{they} can go to another depot later, but not back to No Flow."
        ));
        Some(said.join(" "))
    }

    /// The form's button, and Enter in it.
    pub(crate) fn assign_now(&mut self, cx: &mut Context<Self>) {
        let (Some(form), Some(model)) = (self.assign.as_ref(), self.model.as_ref()) else {
            return;
        };
        if self.assign_held(form, cx).is_err() {
            return;
        }
        let typed = form.typed(cx);
        let wanted = |depot: &FlowDepot, kind: &str, name: &str, copy: &str| LineWanted {
            depot: depot.name.clone(),
            kind: kind.to_string(),
            name: name.to_string(),
            copy: copy.to_string(),
        };
        let (line, make) = match form.onto(model) {
            Onto::Nowhere => return,
            Onto::NewDepot => (None, false),
            Onto::Line(depot, line) => {
                (Some(wanted(depot, &line.flow_type, &line.name, "")), false)
            }
            Onto::NewLine(depot) => {
                let kind = new_kind(depot, &typed);
                (Some(wanted(depot, kind, &typed, &form.copy)), true)
            }
        };
        if self.assigns_beads() == Some(LineChanges::Asked) {
            let asked = match &line {
                None => model::AssignAsked::NewDepot,
                Some(to) if make => model::AssignAsked::NewLine {
                    depot: &to.depot,
                    kind: &to.kind,
                    line: &to.name,
                    copy: &to.copy,
                },
                Some(to) => model::AssignAsked::Line {
                    depot: &to.depot,
                    kind: &to.kind,
                    line: &to.name,
                },
            };
            let words = asked.words(&form.ids());
            self.assign = None;
            // The line has the keys, not what had them before the form.
            self.assign_back = None;
            let this = cx.entity();
            let handle = self.handle;
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| this.ask_yardmaster_for(&words, window, cx))
                });
            });
            return cx.notify();
        }
        let (Some(line), Some(cli), Some(client)) = (line, self.depot_cli(), self.client.clone())
        else {
            return;
        };
        let wanted = Wanted {
            beads: form.ids().iter().map(|id| id.to_string()).collect(),
            line,
            make,
        };
        if let Some(form) = self.assign.as_mut() {
            form.busy = true;
            form.said = None;
        }
        let to = (wanted.line.name.clone(), wanted.line.kind.clone());
        let on = format!("{} in {}", wanted.line.name, wanted.line.depot);
        self.on_yardr(
            cx,
            move || put(&client, &cli, &wanted),
            move |this, put, cx| this.assigned(&to, &on, put, cx),
        );
    }

    /// What came of it: the form shuts over beads that all went, and else
    /// stands with the ones that did not, and why.
    fn assigned(
        &mut self,
        (line, kind): &(String, String),
        on: &str,
        put: Put,
        cx: &mut Context<Self>,
    ) {
        if put.made || !put.gone.is_empty() {
            self.open_line_in(self.session, None, None, cx);
        }
        let went = match put.gone.as_slice() {
            [] => String::new(),
            [one] => format!("{one} is on {on}"),
            more => format!("{} beads are on {on}", more.len()),
        };
        let form = self.assign.as_mut().filter(|form| form.busy);
        let Some(why) = put.why else {
            if form.is_some() {
                self.assign = None;
            }
            self.done(went, cx);
            return cx.notify();
        };
        let mut said = String::new();
        if !went.is_empty() {
            said = format!("{went}. ");
        } else if put.made {
            said = format!("The line {line} is made. ");
        }
        said.push_str(&why);
        match form {
            // Only what is left to do is tried again: the line stands by now.
            Some(form) if form.beads.iter().any(|bead| !put.gone.contains(&bead.id)) => {
                form.busy = false;
                form.beads.retain(|bead| !put.gone.contains(&bead.id));
                if put.made {
                    form.line = Some(line_key(line, kind));
                }
                form.said = Some(said);
            }
            form => {
                if form.is_some() {
                    self.assign = None;
                }
                self.notice(said, cx);
            }
        }
        cx.notify();
    }

    /// The keys are the form's while it stands, but under the depot's, and go
    /// back where they were once it has shut; its lists are told what they
    /// offer. Called at the start of each frame.
    pub(crate) fn sync_assign(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.assign.is_none() {
            if let Some(back) = self.assign_back.take() {
                let there = self.focus.contains(&back, window);
                window.focus(if there { &back } else { &self.focus }, cx);
            }
            return;
        }
        let covered = self.depots.form.is_some()
            || self.about.is_some()
            || self.feedback.is_some()
            || super::add_yard::in_dialog(self.adding.as_ref());
        let makes = self.changes_depots() || self.assigns_beads() == Some(LineChanges::Asked);
        let line = self.line.focus_handle(cx);
        let handle = self.handle;
        let (Some(form), Some(model)) = (self.assign.as_mut(), self.model.as_ref()) else {
            return;
        };
        let mut depots: Vec<Choice> = (model.depots().iter())
            .filter(|depot| depot.error.is_empty())
            .map(|depot| {
                let selector = format!("assign depot {}", depot.name);
                Choice::new(depot.name.clone(), depot.name.clone(), selector)
            })
            .collect();
        if makes {
            depots.push(Choice::new(NEW_DEPOT_KEY, NEW_DEPOT, "assign new depot"));
        }
        let (depot, line_now) = match form.onto(model) {
            Onto::Nowhere => (None, String::new()),
            Onto::NewDepot => (None, String::new()),
            Onto::Line(depot, line) => (Some(depot), line_key(&line.name, &line.flow_type)),
            Onto::NewLine(depot) => (Some(depot), build::NEW_LINE_KEY.to_string()),
        };
        let new = line_now == build::NEW_LINE_KEY;
        let depot = depot.or_else(|| model.depot(form.depot.as_ref()?));
        let chosen = (form.depot.clone())
            .or(depot.map(|depot| depot.name.clone()))
            .unwrap_or_default();
        form.depots
            .sync(depots, &chosen, picker(set_depot), window, cx);
        let mut lines: Vec<Choice> = (depot.iter())
            .flat_map(|depot| &depot.flows)
            .map(|flow| {
                let label = match flow.flow_type.as_str() {
                    "" => names::flow(&flow.name).to_string(),
                    kind => format!("{}, for {kind} beads", names::flow(&flow.name)),
                };
                let selector = format!("assign line {}", flow.name);
                let choice = Choice::new(line_key(&flow.name, &flow.flow_type), label, selector);
                match names::flow(&flow.name) == flow.name {
                    true => choice,
                    // Found by it as well.
                    false => choice.note(flow.name.clone()),
                }
            })
            .collect();
        lines.push(Choice::new(
            build::NEW_LINE_KEY,
            build::NEW_LINE,
            "assign new line",
        ));
        form.lines
            .sync(lines, &line_now, picker(set_line), window, cx);
        let store = (form.flows.iter().flatten().flatten())
            .filter(|flow| flow.source == "store")
            .map(|flow| flow.name.clone())
            .collect::<Vec<_>>();
        let copy = form.copy.clone();
        form.starts.sync(
            build::starts_choices(&store, "assign"),
            &copy,
            picker(set_copy),
            window,
            cx,
        );
        if let (Some(depot), true, Some(Ok(flows))) = (depot, new, &form.flows) {
            let stands = form.name.read(cx).value().to_string();
            let name = offer(depot, &form.beads, flows);
            if stands == form.offered && name != stands {
                form.offered = name.clone();
                let field = form.name.clone();
                set_input_value(handle, &field, name, cx);
            }
        }
        let lost = window.focused(cx).is_none()
            || self.focus.is_focused(window)
            || line.is_focused(window);
        if lost && !covered {
            let first: FocusHandle = match (new, depot) {
                (true, _) => form.name.focus_handle(cx),
                (_, None) => form.depots.state.focus_handle(cx),
                _ => form.lines.state.focus_handle(cx),
            };
            window.focus(&first, cx);
        }
    }

    pub(crate) fn assign_dialog(
        &self,
        dialog: Dialog,
        form: &AssignForm,
        weak: WeakEntity<Self>,
        palette: Palette,
        window: &Window,
        cx: &gpui::App,
    ) -> Dialog {
        let onto = (self.model.as_ref()).map_or(Onto::Nowhere, |model| form.onto(model));
        let asked = self.assigns_beads() == Some(LineChanges::Asked);
        let new = matches!(onto, Onto::NewLine(_));
        let picks = |selector: &'static str, picker: &Picker, off: bool, none: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .debug_selector(move || selector.to_string())
                .child(select(picker).placeholder(none).disabled(form.busy || off))
        };
        let named_beads = (form.beads.iter().take(NAMED)).map(|bead| {
            let selector = format!("assign bead {}", bead.id);
            div()
                .debug_selector(move || selector.clone())
                .flex()
                .items_baseline()
                .gap_2()
                .min_w_0()
                .child(div().min_w_0().truncate().child(bead.title.clone()))
                .child(
                    div()
                        .flex_none()
                        .text_size(rems(TYPE_LABEL))
                        .text_color(palette.faint)
                        .child(bead.id.clone()),
                )
        });
        let rest = form.beads.len().saturating_sub(NAMED);
        let beads = div()
            .flex()
            .flex_col()
            .gap_1()
            .children(named_beads)
            .children((rest > 0).then(|| {
                div()
                    .text_color(palette.faint)
                    .child(format!("and {rest} more"))
            }));
        let fields = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(named(
                "Depot",
                picks("assign depot", &form.depots, false, "Choose a Depot"),
            ))
            .children((!matches!(onto, Onto::NewDepot)).then(|| {
                let none = form.depot.is_none() && matches!(onto, Onto::Nowhere);
                named(
                    "Line",
                    picks("assign line", &form.lines, none, "Choose a Line"),
                )
            }))
            .children(new.then(|| {
                let field: Div = div()
                    .flex_1()
                    .min_w_0()
                    .debug_selector(|| "assign name".to_string())
                    .child(kit_input(&form.name).disabled(form.busy));
                named("Name", field)
            }))
            .children(new.then(|| {
                named(
                    "Starts As",
                    picks("assign starts", &form.starts, false, "Choose a Line"),
                )
            }));
        let held = self.assign_held(form, cx);
        let said = (form.said.clone()).or_else(|| held.clone().err().filter(|why| !why.is_empty()));
        let body = div()
            .debug_selector(|| "assign form".to_string())
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .pt_1()
            .text_size(rems(TYPE_BODY))
            .text_color(palette.text)
            .child(beads)
            .child(fields)
            .children(
                self.assign_note(form, cx)
                    .map(|note| setting_note("assign note", note, palette)),
            )
            .children(said.map(|said| fault_line("assign said", said, palette)));
        let act = match (asked, form.busy) {
            (true, _) => build::ASK_YARDMASTER,
            (_, true) => "Assigning…",
            _ => "Assign",
        };
        let title = match form.beads.len() {
            1 => "Assign to a Line".to_string(),
            many => format!("Assign {many} Beads to a Line"),
        };
        let (submit, cancel, ok) = (weak.clone(), weak.clone(), weak.clone());
        dialog
            .w(rems(FORM_WIDE).to_pixels(window.rem_size()))
            .title(title)
            .close_button(false)
            .overlay_closable(false)
            .keyboard(true)
            .on_ok(move |_, _, cx| {
                let _ = ok.update(cx, |this, cx| this.assign_now(cx));
                false
            })
            .on_close(move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.perform_leave(LeaveStep::Assign, window, cx)
                });
            })
            .child(body)
            .footer(
                DialogFooter::new()
                    .child(
                        button_bezel("assign cancel", if form.busy { "Close" } else { "Cancel" })
                            .on_click(move |_, window, cx| {
                                let _ = cancel.update(cx, |this, cx| {
                                    this.perform_leave(LeaveStep::Assign, window, cx)
                                });
                            }),
                    )
                    .child(
                        button_filled("assign save", act)
                            .disabled(held.is_err())
                            .on_click(move |_, _, cx| {
                                let _ = submit.update(cx, |this, cx| this.assign_now(cx));
                            }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn depot(flows: &[(&str, &str)]) -> FlowDepot {
        let flows: Vec<_> = (flows.iter())
            .map(
                |(name, kind)| json!({"name": name, "type": kind, "source": "store", "stages": []}),
            )
            .collect();
        serde_json::from_value(json!({"name": "web.site", "kind": "git", "travelling": 0,
            "elsewhere": [], "flows": flows}))
        .unwrap()
    }

    fn loose(kinds: &[&str]) -> Vec<Loose> {
        (kinds.iter().enumerate())
            .map(|(at, kind)| Loose {
                id: format!("yd-{at}"),
                title: "Sort the shelf".to_string(),
                kind: kind.to_string(),
            })
            .collect()
    }

    fn listed(names: &[&str]) -> Vec<ListedFlow> {
        (names.iter())
            .map(|name| ListedFlow {
                name: name.to_string(),
                source: "store".to_string(),
            })
            .collect()
    }

    /// Beads go to the line of their type where the depot has one, and else to
    /// its own; beads of two types to its own alone.
    #[test]
    fn a_depot_s_line_for_the_beads_is_offered_first() {
        let web = depot(&[("starter", ""), ("study", "research")]);
        let line = |kinds: &[&str]| line_for(&web, &loose(kinds)).map(|flow| flow.name.as_str());
        assert_eq!(line(&["research"]), Some("study"));
        assert_eq!(line(&["research", "research"]), Some("study"));
        assert_eq!(line(&["task"]), Some("starter"));
        assert_eq!(line(&["research", "task"]), Some("starter"));
        assert!(line_for(&depot(&[("study", "research")]), &loose(&["task"])).is_none());
        assert!(line_for(&depot(&[]), &loose(&["task"])).is_none());
    }

    /// A depot's own new line has the depot's name, where no flow has it; one
    /// beside its own is called as the beads it is for, or has no name yet.
    #[test]
    fn a_new_line_is_offered_a_name_that_is_free() {
        let own = |taken: &[&str]| offer(&depot(&[]), &loose(&["task"]), &listed(taken));
        assert_eq!(own(&[]), "web-site");
        assert_eq!(own(&["web-site", "web-site-2"]), "web-site-3");
        let web = depot(&[("starter", ""), ("study", "research")]);
        let beside = |kinds: &[&str], taken: &[&str]| offer(&web, &loose(kinds), &listed(taken));
        assert_eq!(beside(&["chore"], &["starter"]), "chore");
        assert_eq!(beside(&["chore"], &["chore"]), "");
        assert_eq!(beside(&["chore", "task"], &[]), "");
        assert_eq!(beside(&["research"], &[]), "");
        assert_eq!(new_kind(&web, "chore"), "chore");
        assert_eq!(new_kind(&depot(&[("study", "research")]), "web"), "");
    }
}
