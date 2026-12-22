//! The Routing page's edits (the Agents view's third entry, `agents.rs`):
//! Edit links… on a route's band and New route… in the pane's head, each in
//! the Edit panel a group's Edit… floats (`agents::edit_shell`), and Delete
//! route… in the popover that asks before what cannot be undone
//! (`agents::confirm_popover`). Each writes at once by `PutRoute`, with
//! `weighed` (the panel or the popover is the person's gate: no card, no
//! unlock), and the yard's answer is kept as one step of undo, which ⌘Z
//! (Ctrl+Z) makes once. What each sends, and what puts it back, are plain
//! functions here, tested with no screen.

use gpui::{
    App, Context, Div, Entity, Focusable, FontWeight, InteractiveElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Selectable as _, Sizable as _,
    button::{Button, ButtonGroup},
    input::{InputEvent, InputState, TextareaState},
};

use super::Footplate;
use super::agents::{
    CONFIRM_TALL, EDIT_KEY, EDIT_TALL, EditShell, Question, UNDO_KEY, WHY_TALL, confirm_popover,
    edit_line, edit_shell, routed, shown_stage,
};
use super::keys::{MAC, Row, row, spell};
use super::ui::{
    Choice, Picker, SEARCH_AT, input as kit_input, key_tip, select as kit_select,
    textarea as kit_textarea,
};
use super::yard::YardEntry;
use crate::api::{Route, RouteChange, RouteLink, RouteOp, WAIT, links_body};
use crate::model::Model;
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META};

/// What the Delete route… popover asks.
pub(crate) const DELETE_QUESTION: &str =
    "Delete this route? Beads it takes go to the next route that matches.";

/// What the Edit panel's foot says over Save on a route: every change of a
/// route moves where the stage's beads go and what they cost, so each is
/// sent `weighed`.
pub(crate) const ROUTE_WEIGHT_LINE: &str = "code: changes where the stage's beads go";

/// The key that deletes a route, which its menu names.
pub(crate) const DELETE_KEY: &str = "secondary-backspace";

/// The key that opens New route…, which the key hint bar names.
pub(crate) const NEW_KEY: &str = "n";

/// What a link's group picker says before a group is picked.
const NO_GROUP: &str = "pick a group";

/// What the chain's end is called where it names none: a bead no link
/// takes goes on to the next route that matches.
const END_NONE: &str = "nothing";

/// The panel, in pixels: wider than a group's, since each link holds a
/// picker, a condition and its remove mark on one line, and a condition
/// runs long (`Weekly<target+10,machine.load<80,…`).
const ROUTE_WIDE: f32 = 600.;
const PICKER_WIDE: f32 = 170.;
const MARK: f32 = 26.;

/// A route's chain as the panel edits it: each link's group and condition
/// in order (the first is the route's own group), and whether it ends in
/// `wait`, which the yard writes as the last link of the chain.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Chain {
    pub links: Vec<(String, String)>,
    pub wait: bool,
}

/// The chain of a route as read: its links up to the `wait`, which ends it.
pub(crate) fn chain_of(route: &Route) -> Chain {
    let mut chain = Chain::default();
    for (group, when) in route.links() {
        if group == WAIT {
            chain.wait = true;
            break;
        }
        chain.links.push((group.to_string(), when.to_string()));
    }
    chain
}

/// A route of `stage` with `chain` (each condition trimmed) and the filters
/// typed: a type, a label and a priority, each empty for none. None where
/// the chain has no first group, a link has no group, or the priority is
/// not a number of 0 or more.
pub(crate) fn route_of(stage: &str, chain: &Chain, filters: [&str; 3]) -> Option<Route> {
    let mut links = chain
        .links
        .iter()
        .map(|(group, when)| (group.trim(), when.trim()));
    let (group, when) = links.next()?;
    if group.is_empty() {
        return None;
    }
    let mut otherwise: Vec<RouteLink> = Vec::new();
    for (name, when) in links {
        if name.is_empty() {
            return None;
        }
        otherwise.push(RouteLink {
            name: name.to_string(),
            when: when.to_string(),
        });
    }
    if chain.wait {
        otherwise.push(RouteLink {
            name: WAIT.to_string(),
            when: String::new(),
        });
    }
    let [bead_type, label, priority] = filters.map(str::trim);
    let bead_priority = match priority {
        "" => None,
        typed => Some(typed.parse::<i64>().ok().filter(|p| *p >= 0)?),
    };
    let some = |text: &str| (!text.is_empty()).then(|| text.to_string());
    Some(Route {
        stage: stage.to_string(),
        bead_type: some(bead_type),
        label: some(label),
        bead_priority,
        group: group.to_string(),
        when: when.to_string(),
        otherwise,
        ..Default::default()
    })
}

/// One `PutRoute` call: its op, the route it names (none for an add), the
/// route to add, the chain to set and the chain it is held to. Every one is
/// sent `weighed`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RouteCall {
    pub op: RouteOp,
    pub id: String,
    pub route: Option<serde_json::Value>,
    pub edit: Option<serde_json::Value>,
    pub expect: Option<serde_json::Value>,
}

/// Whether two routes have the same chain: group, condition, the links
/// after it and the note, which is what a `set` changes and `expect` holds.
fn same_chain(one: &Route, other: &Route) -> bool {
    one.chain_body() == other.chain_body()
}

/// Where a route write did not go, and whether its words are a refusal: a
/// refusal or an unsent call stays in the panel or at its band; a call with
/// no answer may have saved, so the routes are read again.
fn route_failed_words(err: &crate::api::Error) -> (String, bool) {
    match err {
        crate::api::Error::Refused { .. } if !err.may_have_run() => (err.to_string(), true),
        crate::api::Error::Slow {
            idempotent: false,
            sent: false,
        } => (err.to_string(), true),
        _ => (
            format!("{err}: it may or may not have saved; the routes are read again"),
            false,
        ),
    }
}

/// A chain as `set` writes it: its first group with its condition, and the
/// links after it, `[]` where there are none, so that a link removed goes.
fn edit_body(route: &Route) -> serde_json::Value {
    serde_json::json!({
        "group": {"name": route.group, "when": route.when},
        "else": links_body(&route.otherwise),
    })
}

/// The call the panel's Save makes: for Edit links… (`read`, the route as
/// the page read it) a `set` of the new chain held to the one read, none
/// where the chain is the same; for New route… an `add` of `now`.
pub(crate) fn route_call(read: Option<&Route>, now: &Route) -> Option<RouteCall> {
    match read {
        Some(read) => (!same_chain(read, now)).then(|| RouteCall {
            op: RouteOp::Set,
            id: read.id.clone(),
            route: None,
            edit: Some(edit_body(now)),
            expect: Some(read.chain_body()),
        }),
        None => Some(RouteCall {
            op: RouteOp::Add,
            id: String::new(),
            route: Some(now.add_body()),
            edit: None,
            expect: None,
        }),
    }
}

/// The call Delete makes: an `rm` of the route, held to its chain as read.
pub(crate) fn delete_call(read: &Route) -> RouteCall {
    RouteCall {
        op: RouteOp::Rm,
        id: read.id.clone(),
        route: None,
        edit: None,
        expect: Some(read.chain_body()),
    }
}

/// What Routing's foot says while its last change can still be taken back
/// and the window draws no key hints, as `agents::group_undo_line` says a
/// group's: what the one undo puts back, by the change it was, then the
/// key as a button's tip writes it.
pub(crate) fn route_undo_line(op: RouteOp, key: &str) -> String {
    let words = match op {
        RouteOp::Set => "the route's change can be taken back",
        RouteOp::Add => "the new route can be taken out again",
        RouteOp::Rm => "the deleted route can be put back",
    };
    key_tip(words, key)
}

/// The one call that puts back what `op` did, from the yard's answer to it
/// (docs/api.md's `PutRoute`): a `set` of the `was` chain and note held to
/// the `is` one, an `rm` of the route an `add` made, an `add` of the route
/// an `rm` removed (which takes a new id). None where the answer changed
/// nothing: a `set` the yard took as already standing.
pub(crate) fn undo_call(op: RouteOp, change: &RouteChange) -> Option<RouteCall> {
    match op {
        RouteOp::Set => (!same_chain(&change.was, &change.is)).then(|| {
            let mut edit = edit_body(&change.was);
            edit["note"] = serde_json::json!(change.was.note);
            RouteCall {
                op: RouteOp::Set,
                id: change.is.id.clone(),
                route: None,
                edit: Some(edit),
                expect: Some(change.is.chain_body()),
            }
        }),
        RouteOp::Add => (!change.is.id.is_empty()).then(|| delete_call(&change.is)),
        RouteOp::Rm => (!change.was.id.is_empty()).then(|| RouteCall {
            op: RouteOp::Add,
            id: String::new(),
            route: Some(change.was.add_body()),
            edit: None,
            expect: None,
        }),
    }
}

/// Whether the undo of `op` still stands over the routes as read: the route
/// a `set` or an `add` left reads as it left it, and the route an `rm` took
/// is not back. A read that says otherwise (another change since, the route
/// gone) drops it.
pub(crate) fn undo_stands(op: RouteOp, change: &RouteChange, routes: &[Route]) -> bool {
    match op {
        RouteOp::Rm => routes.iter().all(|route| route.id != change.was.id),
        _ => routes
            .iter()
            .find(|route| route.id == change.is.id)
            .is_some_and(|route| same_chain(route, &change.is)),
    }
}

/// A chain in words, as the panel's foot says it before and after: its
/// groups with `›` between, `wait` at its end where it waits.
pub(crate) fn chain_words(route: &Route) -> String {
    route
        .links()
        .map(|(group, _)| group)
        .collect::<Vec<_>>()
        .join(" \u{203a} ")
}

/// What a link's group picker offers: each group of the yard in the store's
/// order, with the link's own first where the yard's list lacks it.
pub(crate) fn group_choices(current: &str, groups: &[String]) -> Vec<String> {
    let mut choices = Vec::new();
    if !current.is_empty() && !groups.iter().any(|group| group == current) {
        choices.push(current.to_string());
    }
    choices.extend(groups.iter().filter(|group| *group != WAIT).cloned());
    choices
}

/// A route condition is one line: strip line breaks that shift+Enter or
/// paste can insert in the wrapping condition textarea.
fn condition_line(raw: &str) -> String {
    raw.replace(['\r', '\n'], "")
}

/// One link of the panel: its group, picked, and its condition, typed.
#[derive(Clone)]
pub(crate) struct LinkDraft {
    pub group: String,
    pub when: Entity<TextareaState>,
}

/// The New route… panel's filters, each a field of the window's: a bead
/// type, a label and a priority, empty for none.
pub(crate) struct RouteFilters {
    pub bead_type: Entity<InputState>,
    pub label: Entity<InputState>,
    pub priority: Entity<InputState>,
}

impl RouteFilters {
    /// The three fields, each saving on Enter as Save does.
    pub fn new(window: &mut Window, cx: &mut Context<Footplate>) -> RouteFilters {
        let make = |hint: &'static str, window: &mut Window, cx: &mut Context<Footplate>| {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
            cx.subscribe_in(
                &field,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter {
                        secondary: false,
                        shift: false,
                    } => this.save_route_edit(cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            )
            .detach();
            field
        };
        RouteFilters {
            bead_type: make("any type", window, cx),
            label: make("no label", window, cx),
            priority: make("any priority", window, cx),
        }
    }

    fn all(&self) -> [&Entity<InputState>; 3] {
        [&self.bead_type, &self.label, &self.priority]
    }
}

/// The route panel's group pickers that are the kit's (`Select` over
/// [`Choice`]), one per link of the open panel, remade when another panel
/// opens or the link count changes.
pub(crate) struct RouteFields {
    pub links: Vec<Picker>,
    generation: u64,
}

/// A route's panel while it stands: Edit links… over the route as read
/// (`read`), or New route… (none) for the stage shown, the links as edited,
/// whether the chain ends in `wait`, a link whose picker is asked to open
/// once the panel stands drawn (`+ else`, shots), whether the save is with
/// the yard, and what the foot says of the last save that did not go, in
/// red where the yard refused it.
#[derive(Clone)]
pub(crate) struct RouteDraft {
    /// Distinguishes this open from a later one, whose panel a pending
    /// save must not close or mark as refused.
    pub generation: u64,
    pub read: Option<Route>,
    pub stage: String,
    pub links: Vec<LinkDraft>,
    pub wait: bool,
    pub open_asked: Option<usize>,
    pub sending: bool,
    pub said: Option<(String, bool)>,
}

impl RouteDraft {
    /// The route the panel is over, by id; none for New route….
    pub fn id(&self) -> Option<&str> {
        self.read.as_ref().map(|route| route.id.as_str())
    }
}

/// One `PutRoute` by the yard's client.
fn send(
    client: &crate::api::Client,
    call: RouteCall,
    me: &str,
) -> Result<RouteChange, crate::api::Error> {
    client.put_route(
        call.op,
        &call.id,
        call.route,
        call.edit,
        call.expect,
        me,
        true,
    )
}

impl Footplate {
    /// The route of the stage Routing shows with the id `id`, as read.
    fn shown_route(&self, id: &str) -> Option<(Route, String)> {
        let model = self.model.as_ref()?;
        let stages = routed(model);
        let shown = shown_stage(&stages, self.agents_stage.as_deref())?;
        let (stage, routes) = stages.iter().find(|(stage, _)| *stage == shown)?;
        let route = routes.iter().find(|route| route.id == id)?;
        Some(((*route).clone(), stage.to_string()))
    }

    /// The stage Routing shows, where it shows one.
    fn routing_stage(&self) -> Option<String> {
        let model = self.model.as_ref()?;
        let stages = routed(model);
        shown_stage(&stages, self.agents_stage.as_deref()).map(str::to_string)
    }

    /// A condition field of the panel, holding `when`; Enter in it saves.
    fn condition_field(
        &mut self,
        when: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        let initial = when.to_string();
        let field = cx.new(|cx| {
            let input = TextareaState::new(window, cx)
                .auto_grow(1, 3)
                .submit_on_enter(true)
                .placeholder("always");
            match initial.is_empty() {
                true => input,
                false => input.default_value(initial),
            }
        });
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.save_route_edit(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        field
    }

    /// The panel opens over `read` (Edit links…) or empty for `stage` (New
    /// route…), its links each a field of their own. Nothing where the
    /// window is not the operator's.
    fn open_route_panel(
        &mut self,
        read: Option<Route>,
        stage: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.next_act();
        if !self.model.as_ref().is_some_and(Model::is_operator) {
            return;
        }
        let chain = match read.as_ref() {
            Some(route) => chain_of(route),
            None => Chain {
                links: vec![(String::new(), String::new())],
                wait: false,
            },
        };
        let links = (chain.links.iter())
            .map(|(group, when)| LinkDraft {
                group: group.clone(),
                when: self.condition_field(when, window, cx),
            })
            .collect();
        for field in self.agents_route_filters.all() {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
        self.agents_edit_generation = self.agents_edit_generation.wrapping_add(1);
        self.agents_route_editing = Some(RouteDraft {
            generation: self.agents_edit_generation,
            read,
            stage,
            links,
            wait: chain.wait,
            open_asked: None,
            sending: false,
            said: None,
        });
        cx.notify();
    }

    /// Edit links… on a route: its panel floats under its band's ⋯.
    pub(crate) fn edit_route(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((route, stage)) = self.shown_route(id) {
            self.open_route_panel(Some(route), stage, window, cx);
        }
    }

    /// New route…: the panel floats under the head's button, with the
    /// filters over the links, for the stage shown.
    pub(crate) fn new_route(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.yard_entry() != YardEntry::Routing {
            return;
        }
        if let Some(stage) = self.routing_stage() {
            self.open_route_panel(None, stage, window, cx);
        }
    }

    /// The panel's route as it stands: the links as picked and typed, the
    /// end, and for New route… the filters typed. None where it cannot be
    /// saved as it stands (a link with no group, a priority not a number).
    pub(crate) fn route_now(&self, cx: &App) -> Option<Route> {
        let draft = self.agents_route_editing.as_ref()?;
        let chain = Chain {
            links: (draft.links.iter())
                .map(|link| {
                    (
                        link.group.clone(),
                        condition_line(&link.when.read(cx).value()),
                    )
                })
                .collect(),
            wait: draft.wait,
        };
        let filter_values = match draft.read {
            Some(_) => None,
            None => Some(
                self.agents_route_filters
                    .all()
                    .map(|field| field.read(cx).value()),
            ),
        };
        let filters = match filter_values.as_ref() {
            Some([bead_type, label, priority]) => {
                [bead_type.as_str(), label.as_str(), priority.as_str()]
            }
            None => ["", "", ""],
        };
        let mut now = route_of(&draft.stage, &chain, filters)?;
        if let Some(read) = draft.read.as_ref() {
            now.id = read.id.clone();
            now.note = read.note.clone();
        }
        Some(now)
    }

    /// The call the panel's Save would make now; none while nothing changed
    /// or the panel cannot be saved as it stands.
    pub(crate) fn route_save_call(&self, cx: &App) -> Option<RouteCall> {
        let draft = self.agents_route_editing.as_ref()?;
        route_call(draft.read.as_ref(), &self.route_now(cx)?)
    }

    /// The panel shuts with nothing saved: Cancel, esc, a press outside it.
    /// A field that held the focus is not drawn any more, so the window
    /// takes the keys again.
    pub(crate) fn shut_route_edit(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if self.agents_route_editing.take().is_none() {
            return;
        }
        let focus = self.focus.clone();
        match window {
            Some(window) => window.focus(&focus, cx),
            None => {
                let handle = self.handle;
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                });
            }
        }
        cx.notify();
    }

    /// Whether the focus stands in one of the route panel's fields: the
    /// keys are then the window's usual, and a space or an `r` is text.
    pub(crate) fn route_field_focused(&self, window: &Window, cx: &App) -> bool {
        let Some(draft) = self.agents_route_editing.as_ref() else {
            return false;
        };
        let filters = draft
            .read
            .is_none()
            .then(|| self.agents_route_filters.all());
        (draft.links.iter().map(|link| link.when.focus_handle(cx)))
            .chain(
                filters
                    .into_iter()
                    .flatten()
                    .map(|field| field.focus_handle(cx)),
            )
            .any(|handle| handle.is_focused(window))
    }

    /// At the start of each frame where a route's Edit panel stands: the
    /// kit's group Selects made per link where missing or the panel's links
    /// changed, given each link's choices and chosen group, and any link
    /// asked open (`+ else`, shots) opened once the panel stands drawn.
    pub(crate) fn sync_route_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.agents_shown() {
            return;
        }
        let Some(draft) = self.agents_route_editing.as_ref() else {
            return;
        };
        let generation = draft.generation;
        let count = draft.links.len();
        let panel_selector = match draft.id() {
            Some(id) => format!("agents route {id} edit"),
            None => "agents route new edit".to_string(),
        };
        let picks: Vec<Option<(Vec<String>, String)>> =
            (0..count).map(|at| self.link_pick_choices(at)).collect();
        let make_link = |at: usize| {
            move |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
                Picker::new(
                    searchable,
                    move |this, value, window, cx| {
                        this.pick_link_group(at, value, cx);
                        window.focus(&this.focus, cx);
                    },
                    window,
                    cx,
                )
            }
        };
        let mut fields = match self.agents_route_fields.take() {
            Some(fields) if fields.generation == generation && fields.links.len() == count => {
                fields
            }
            _ => RouteFields {
                links: (0..count)
                    .map(|at| {
                        let searchable = picks[at]
                            .as_ref()
                            .is_some_and(|(choices, _)| choices.len() > SEARCH_AT);
                        make_link(at)(searchable, window, cx)
                    })
                    .collect(),
                generation,
            },
        };
        for (at, pick) in picks.into_iter().enumerate() {
            let Some((choices, chosen)) = pick else {
                continue;
            };
            let items: Vec<Choice> = choices
                .into_iter()
                .map(|choice| {
                    let selector = format!("agents edit link {at} pick {choice}");
                    Choice::new(choice.clone(), choice, selector)
                })
                .collect();
            fields.links[at].sync(items, &chosen, make_link(at), window, cx);
        }
        // A list asked open opens in the frame that draws its panel, which
        // is one whose ⋯ or New route… button was drawn before (`kit_hang`).
        let drawn = self.panel_spots.drawn(&panel_selector);
        let asked = (self.agents_route_editing.as_mut())
            .filter(|_| drawn)
            .and_then(|draft| draft.open_asked.take());
        if let Some(at) = asked
            && let Some(picker) = fields.links.get(at)
        {
            picker.open_later(window, cx);
        }
        self.agents_route_fields = Some(fields);
    }

    /// The link of the open route panel whose group picker stands open, if
    /// one does.
    pub(crate) fn route_list_open(&self, cx: &App) -> Option<usize> {
        let fields = self.agents_route_fields.as_ref()?;
        self.agents_route_editing.as_ref()?;
        fields.links.iter().position(|picker| picker.is_open(cx))
    }

    /// What the open route panel's link `at` offers in its list, in the
    /// list's order, and the group it names now.
    pub(crate) fn link_pick_choices(&self, at: usize) -> Option<(Vec<String>, String)> {
        let link = self.agents_route_editing.as_ref()?.links.get(at)?;
        let groups: Vec<String> = (self.model.as_ref())
            .and_then(Model::groups)
            .map(|groups| groups.iter().map(|group| group.name.clone()).collect())
            .unwrap_or_default();
        Some((group_choices(&link.group, &groups), link.group.clone()))
    }

    /// A group picked for a link.
    pub(crate) fn pick_link_group(&mut self, at: usize, group: String, cx: &mut Context<Self>) {
        if let Some(link) =
            (self.agents_route_editing.as_mut()).and_then(|draft| draft.links.get_mut(at))
        {
            link.group = group;
        }
        cx.notify();
    }

    /// `+ else`: one more link at the chain's end, before its `wait`, with
    /// its group to pick and no condition, its picker opening once drawn.
    fn add_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.agents_route_editing.is_none() {
            return;
        }
        let when = self.condition_field("", window, cx);
        let Some(draft) = self.agents_route_editing.as_mut() else {
            return;
        };
        draft.links.push(LinkDraft {
            group: String::new(),
            when,
        });
        draft.open_asked = Some(draft.links.len() - 1);
        cx.notify();
    }

    /// A link's remove mark: it goes, but for the first while it is the
    /// only one, since a route takes its beads to a group.
    fn remove_link(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(draft) = self.agents_route_editing.as_mut()
            && draft.links.len() > 1
            && at < draft.links.len()
        {
            draft.links.remove(at);
            draft.open_asked = None;
            cx.notify();
        }
    }

    /// The chain's end: `wait`, or nothing.
    fn set_route_end(&mut self, wait: bool, cx: &mut Context<Self>) {
        if let Some(draft) = self.agents_route_editing.as_mut() {
            draft.wait = wait;
            cx.notify();
        }
    }

    /// Save on the route's panel: the call at once, weighed, with no card
    /// and no unlock, held to the route as the page read it. The panel shuts
    /// on the yard's answer and the band shows what it saved; a refusal
    /// stays at its foot in the yard's words. Nothing while nothing changed
    /// or a save is with the yard.
    pub(crate) fn save_route_edit(&mut self, cx: &mut Context<Self>) {
        let Some(call) = self.route_save_call(cx) else {
            return;
        };
        let Some(draft) = self.agents_route_editing.as_mut() else {
            return;
        };
        if draft.sending {
            return;
        }
        draft.sending = true;
        draft.said = None;
        let generation = draft.generation;
        let op = call.op;
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |client, me| send(client, call, me),
            move |this, answered, cx| {
                if this.session != session {
                    return;
                }
                this.change_in(session, cx, |m| m.route_put_read(&answered));
                let mine = (this.agents_route_editing.as_ref())
                    .is_some_and(|draft| draft.generation == generation);
                match answered {
                    Ok(change) => {
                        // A set the yard took as already standing has
                        // nothing to put back, so it replaces the undo
                        // with none.
                        this.agents_route_saved = undo_call(op, &change).map(|_| (op, change));
                        if mine {
                            this.shut_route_edit(None, cx);
                        }
                    }
                    Err(err) => {
                        let said = route_failed_words(&err);
                        if mine && let Some(draft) = this.agents_route_editing.as_mut() {
                            draft.sending = false;
                            draft.said = Some(said);
                        }
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// Delete route…: its popover stands at the band's ⋯, asking nothing of
    /// the yard yet.
    pub(crate) fn confirm_delete_route(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.shown_route(id).is_none() {
            return;
        }
        self.next_act();
        self.agents_route_confirm = Some(id.to_string());
        cx.notify();
    }

    /// The popover's Cancel, esc, or a press outside it: nothing is sent.
    pub(crate) fn cancel_delete_route(&mut self, cx: &mut Context<Self>) {
        self.agents_route_confirm = None;
        cx.notify();
    }

    /// The popover's Delete: the route goes at once, held to its chain as
    /// read. A refusal, or a call with no answer, is said at the band.
    pub(crate) fn delete_route(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((route, _)) = self.shown_route(id) else {
            return;
        };
        self.next_act();
        self.put_route_at_band(id.to_string(), delete_call(&route), false, cx);
    }

    /// ⌘Z (Ctrl+Z) on Routing: the last save, add or delete put back, once,
    /// by the one call the yard's answer names. A refusal, or a call with
    /// no answer, is said at the band (or over the page, for a route that
    /// has none).
    pub(crate) fn undo_route_save(&mut self, cx: &mut Context<Self>) {
        self.drop_stale_route_undo();
        let Some((op, change)) = self.agents_route_saved.take() else {
            return;
        };
        self.next_act();
        let Some(call) = undo_call(op, &change) else {
            cx.notify();
            return;
        };
        let band = match op {
            RouteOp::Rm => change.was.id.clone(),
            _ => change.is.id.clone(),
        };
        self.put_route_at_band(band, call, true, cx);
    }

    /// A delete or an undo: sent at once; what it did stands as the undo
    /// of a delete (an undo leaves none), and a refusal or no answer is kept
    /// for the band `band` to say.
    fn put_route_at_band(
        &mut self,
        band: String,
        call: RouteCall,
        undoing: bool,
        cx: &mut Context<Self>,
    ) {
        let op = call.op;
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |client, me| send(client, call, me),
            move |this, answered, cx| {
                if this.session != session {
                    return;
                }
                this.change_in(session, cx, |m| m.route_put_read(&answered));
                match answered {
                    Ok(change) if !undoing => {
                        this.agents_route_saved = Some((op, change));
                    }
                    Ok(_) => {}
                    Err(err) => {
                        let (words, _) = route_failed_words(&err);
                        let heading = match undoing {
                            true => "The route was not put back".to_string(),
                            false => "The route was not deleted".to_string(),
                        };
                        this.agents_route_failed = Some((band, heading, words));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// The undo of the last save stands only while the routes read as that
    /// save left them.
    pub(crate) fn drop_stale_route_undo(&mut self) {
        let Some((op, change)) = self.agents_route_saved.as_ref() else {
            return;
        };
        let stands = (self.model.as_ref())
            .and_then(Model::routes)
            .is_some_and(|routes| undo_stands(*op, change, routes));
        if !stands {
            self.agents_route_saved = None;
        }
    }

    /// Enter on Routing: the panel's Save where one stands, the popover's
    /// Delete where it stands, else Edit links… on the route walked to (or
    /// whose menu stands open).
    pub(crate) fn route_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.agents_route_editing.is_some() {
            return self.save_route_edit(cx);
        }
        if let Some(id) = self.agents_route_confirm.clone() {
            return self.delete_route(&id, cx);
        }
        if let Some((route, _)) = self.acted_route() {
            self.edit_route(&route.id, window, cx);
        }
    }

    /// ⌘⌫ (Ctrl+Backspace) on Routing: Delete route… on the route walked to.
    pub(crate) fn walked_delete_route(&mut self, cx: &mut Context<Self>) {
        if let Some((route, _)) = self.acted_route() {
            self.confirm_delete_route(&route.id, cx);
        }
    }

    /// What Routing's foot keeps of its key hint bar where the window draws
    /// none (`agents.rs`'s `undo_promise`): that the last change can be
    /// taken back, and by which key, exactly while the bar would name that
    /// undo, with neither the panel nor the popover standing.
    pub(crate) fn route_undo_promise(&self) -> Option<String> {
        if self.agents_route_editing.is_some() || self.agents_route_confirm.is_some() {
            return None;
        }
        (self.agents_route_saved.as_ref())
            .map(|(op, _)| route_undo_line(*op, &spell(UNDO_KEY, MAC)))
    }

    /// Routing's key hint bar, each key with its word: while the panel
    /// stands its keys alone (esc cancels, and Enter saves once it can), and
    /// while the popover does esc and Enter's Delete; else the walk, the
    /// menu, the group, the Edit and New route…, with the undo of the last
    /// change while it can be taken back.
    pub(crate) fn route_bar_keys(&self, cx: &App) -> Vec<Row> {
        if self.agents_route_editing.is_some() {
            let mut keys = vec![row("escape", "cancel", MAC)];
            if self.route_save_call(cx).is_some() {
                keys.push(row(EDIT_KEY, "save", MAC));
            }
            return keys;
        }
        if self.agents_route_confirm.is_some() {
            return vec![row("escape", "cancel", MAC), row(EDIT_KEY, "delete", MAC)];
        }
        let mut keys = if self.route_ids().is_empty() {
            Vec::new()
        } else {
            vec![
                row("\u{2191}\u{2193}", "route", MAC),
                row(".", "menu", MAC),
                row("g", "its group", MAC),
                row(EDIT_KEY, "edit links", MAC),
                row(NEW_KEY, "new route", MAC),
            ]
        };
        if self.agents_route_saved.is_some() {
            keys.push(row(UNDO_KEY, "undo", MAC));
        }
        keys
    }

    /// The Edit links… panel the band of the route `id` floats from its ⋯
    /// while it stands, by the kit's anchored layer (`agents::kit_hang`).
    pub(crate) fn route_band_panel(
        &self,
        id: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let draft = (self.agents_route_editing.as_ref()).filter(|d| d.id() == Some(id))?;
        let draft = draft.clone();
        self.route_panel(&draft, palette, cx)
    }

    /// What else the band of the route `id` floats from its ⋯ while it
    /// stands: its Delete popover, or the popover of a delete or an undo
    /// that did not go.
    pub(crate) fn route_band_float(
        &self,
        id: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let spot = format!("agents route {id} edit");
        if self.agents_route_confirm.as_deref() == Some(id) {
            let deleted = id.to_string();
            return Some(confirm_popover(
                Question::new(
                    format!("agents route {id} confirm"),
                    DELETE_QUESTION.to_string(),
                    self.panel_spots.hang(&spot, CONFIRM_TALL),
                ),
                "delete",
                "Delete",
                true,
                palette,
                cx,
                Footplate::cancel_delete_route,
                move |this, cx| this.delete_route(&deleted, cx),
            ));
        }
        if let Some((_, heading, words)) =
            (self.agents_route_failed.as_ref()).filter(|(band, _, _)| band == id)
        {
            return Some(super::agents::why_panel(
                format!("agents route {id}"),
                heading.clone(),
                words,
                None,
                self.panel_spots.hang(&spot, WHY_TALL),
                palette,
                cx,
            ));
        }
        None
    }

    /// The words of a delete or an undo that did not go whose route has no
    /// band to say them at (an undo of a delete, whose route is gone): a
    /// line over the page, in red, until the next act.
    pub(crate) fn route_failed_line(&self, ids: &[String], palette: Palette) -> Option<Div> {
        let (_, heading, words) =
            (self.agents_route_failed.as_ref()).filter(|(band, _, _)| !ids.contains(band))?;
        Some(
            div()
                .debug_selector(|| "agents route failed".to_string())
                .text_size(rems(TYPE_BODY))
                .text_color(palette.warn)
                .child(format!("{heading}: {words}")),
        )
    }

    /// The head's New route… button on Routing, with the panel floating
    /// under it while New route… stands open.
    pub(crate) fn new_route_button(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let button = Button::new("agents new route")
            .outline()
            .label("New route\u{2026}")
            .debug_selector(|| "agents new route".to_string())
            .min_h(px(28.))
            .py_0()
            .text_size(rems(TYPE_META))
            .on_click(cx.listener(|this, _, window, cx| this.new_route(window, cx)));
        let panel = (self.agents_route_editing.as_ref())
            .filter(|draft| draft.read.is_none())
            .cloned()
            .and_then(|draft| self.route_panel(&draft, palette, cx));
        super::agents::kit_hang(
            div().relative().flex_none().child(button),
            "agents route new edit".to_string(),
            &self.panel_spots,
            panel,
        )
    }

    /// The `agents-routing-edit`, `agents-routing-edit-pick` and
    /// `agents-routing-delete` shots: the seventh band's Edit links… panel
    /// open as read (with its first group picker open in `-pick`), or its
    /// Delete route… popover, as a press would leave either (a shot has no
    /// pointer). Posed once, when the routes are first read.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_route_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The shot's yard is a unix one's alone.
        #[cfg(unix)]
        {
            let id = crate::shot::FRAME_ROUTE_EDIT;
            match std::env::var("FOOTPLATE_SHOT").as_deref() {
                Ok("agents-routing-edit") if self.agents_route_editing.is_none() => {
                    self.edit_route(id, window, cx);
                }
                Ok("agents-routing-edit-pick") if self.agents_route_editing.is_none() => {
                    self.edit_route(id, window, cx);
                    if let Some(draft) = self.agents_route_editing.as_mut() {
                        draft.open_asked = Some(0);
                    }
                }
                Ok("agents-routing-delete") if self.agents_route_confirm.is_none() => {
                    self.confirm_delete_route(id, cx)
                }
                _ => {}
            }
        }
        #[cfg(not(unix))]
        let _ = (window, cx);
    }

    /// The route's panel (the Edit panel a group's Edit… floats): for New
    /// route… the filters first, then each link a line of its own (its
    /// group the kit's Select, its condition a field, its remove mark), and
    /// the chain's end, `wait` or nothing, with `+ else` beside it; at its
    /// foot the chain as it was → as it is, the weight line, what the last
    /// save that did not go says, and Cancel and Save. None until its kit
    /// Selects are made, at the start of the frame (`sync_route_fields`).
    fn route_panel(
        &self,
        draft: &RouteDraft,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let fields = (self.agents_route_fields.as_ref())
            .filter(|fields| fields.links.len() == draft.links.len())?;
        let mono = select::mono(cx);
        let mut lines = div();
        if draft.read.is_none() {
            let filters = &self.agents_route_filters;
            for (label, selector, line) in [
                ("Type", "agents edit type", &filters.bead_type),
                ("Label", "agents edit label", &filters.label),
                ("Priority", "agents edit priority", &filters.priority),
            ] {
                lines = lines.child(edit_line(
                    label,
                    div()
                        .debug_selector(move || selector.to_string())
                        .child(kit_input(line)),
                    palette,
                ));
            }
        }
        let only = draft.links.len() == 1;
        for (at, link) in draft.links.iter().enumerate() {
            let picker = format!("agents edit link {at}");
            let column = div()
                .flex_none()
                .w(px(PICKER_WIDE))
                .debug_selector(move || picker.clone())
                .child(kit_select(&fields.links[at]).placeholder(NO_GROUP));
            let condition_selector = format!("agents edit link {at} when");
            let condition = div()
                .debug_selector(move || condition_selector.clone())
                .flex_1()
                .min_w_0()
                .text_size(rems(TYPE_CODE))
                .when_some(mono.clone(), |el, mono| el.font_family(mono))
                .child(kit_textarea(&link.when));
            let remove_selector = format!("agents edit link {at} remove");
            let removable = !only;
            let remove = div()
                .id(SharedString::from(remove_selector.clone()))
                .debug_selector(move || remove_selector.clone())
                .flex_none()
                .size(px(MARK))
                .rounded(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(rems(TYPE_LABEL))
                .map(|el| match removable {
                    true => el
                        .text_color(palette.faint)
                        .cursor_pointer()
                        .hover(|style| style.bg(palette.hover).text_color(palette.text))
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_link(at, cx))),
                    false => el.text_color(palette.disabled),
                })
                .child("\u{00d7}");
            let control = div()
                .flex()
                .items_start()
                .gap_1p5()
                .child(column)
                .child(condition)
                .child(remove);
            lines = lines.child(edit_line(
                if at == 0 { "Group" } else { "Else" },
                control,
                palette,
            ));
        }
        let more = Button::new("agents edit else")
            .outline()
            .label("+ else")
            .debug_selector(|| "agents edit else".to_string())
            .min_h(px(26.))
            .py_0()
            .text_size(rems(TYPE_META))
            .on_click(cx.listener(|this, _, window, cx| this.add_link(window, cx)));
        let end = ButtonGroup::new("agents edit end")
            .outline()
            .small()
            .children(
                [(WAIT, true), (END_NONE, false)]
                    .into_iter()
                    .map(|(word, wait)| {
                        let selector = format!("agents edit end {word}");
                        Button::new(SharedString::from(selector.clone()))
                            .label(word)
                            .selected(draft.wait == wait)
                            .tab_stop(false)
                            .debug_selector(move || selector.clone())
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.set_route_end(wait, cx)),
                            )
                    }),
            );
        lines = lines.child(edit_line(
            "End",
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(end)
                .child(more),
            palette,
        ));
        let now = self.route_now(cx);
        let call = now
            .as_ref()
            .and_then(|now| route_call(draft.read.as_ref(), now));
        let changes = match (draft.read.as_ref(), now.as_ref(), call.is_some()) {
            (Some(read), Some(now), true) => {
                vec![("Links", chain_words(read), chain_words(now))]
            }
            _ => Vec::new(),
        };
        let selector = match draft.id() {
            Some(id) => format!("agents route {id} edit"),
            None => "agents route new edit".to_string(),
        };
        Some(
            edit_shell(
                EditShell {
                    title: match draft.read {
                        Some(_) => "Edit Links".to_string(),
                        None => "New Route".to_string(),
                    },
                    hang: self.panel_spots.hang(&selector, EDIT_TALL),
                    selector,
                    wide: ROUTE_WIDE,
                    changes,
                    weight: call.is_some().then_some(ROUTE_WEIGHT_LINE),
                    said: draft.said.clone(),
                    can_save: call.is_some() && !draft.sending,
                    sending: draft.sending,
                    save: |this, cx| this.save_route_edit(cx),
                    cancel: |this, window, cx| this.shut_route_edit(window, cx),
                },
                lines,
                palette,
                cx,
            )
            .text_size(rems(TYPE_CODE))
            .font_weight(FontWeight::NORMAL),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(id: &str, group: &str, when: &str, otherwise: &[(&str, &str)]) -> Route {
        Route {
            id: id.into(),
            stage: "new".into(),
            label: Some("difficulty:3".into()),
            group: group.into(),
            when: when.into(),
            otherwise: (otherwise.iter())
                .map(|(name, when)| RouteLink {
                    name: (*name).into(),
                    when: (*when).into(),
                })
                .collect(),
            ..Default::default()
        }
    }

    /// An unanswered route write says the routes are read again, not the
    /// group; a refusal keeps the yard's words.
    #[test]
    fn route_write_failures_say_the_routes_are_read_again() {
        let refused = crate::api::Error::Refused {
            code: "error".into(),
            message: "the route changed".into(),
        };
        assert_eq!(
            route_failed_words(&refused),
            ("the route changed".into(), true)
        );

        let unanswered = crate::api::Error::Slow {
            idempotent: false,
            sent: true,
        };
        let (words, refused) = route_failed_words(&unanswered);
        assert!(!refused);
        assert!(words.contains("the routes are read again"));
        assert!(!words.contains("the group is read again"));

        let edge_no_answer = crate::api::Error::Refused {
            code: "no_answer".into(),
            message: "the edge did not answer".into(),
        };
        let (words, refused) = route_failed_words(&edge_no_answer);
        assert!(!refused);
        assert!(words.contains("may or may not have saved"));
        assert!(words.contains("the routes are read again"));
    }

    /// The panel reads a chain up to its `wait`, and writes it back with the
    /// conditions trimmed and the `wait` last; a link with no group, or a
    /// priority that is no number, cannot be saved.
    #[test]
    fn a_chain_is_read_to_its_wait_and_written_back_with_it_last() {
        let read = route("r7", "builders", "5h<90", &[("muse", ""), (WAIT, "")]);
        let chain = chain_of(&read);
        assert_eq!(
            chain,
            Chain {
                links: vec![
                    ("builders".into(), "5h<90".into()),
                    ("muse".into(), String::new())
                ],
                wait: true,
            }
        );
        let mut now = route_of("new", &chain, ["", "", ""]).unwrap();
        assert_eq!(chain_words(&now), "builders \u{203a} muse \u{203a} wait");
        now.id = "r7".into();
        now.label = read.label.clone();
        assert!(same_chain(&read, &now));
        let mut gap = chain.clone();
        gap.links.push((String::new(), String::new()));
        assert_eq!(route_of("new", &gap, ["", "", ""]), None);
        assert_eq!(route_of("new", &chain, ["", "", "high"]), None);
        assert_eq!(route_of("new", &chain, ["", "", "-1"]), None);
        let typed = route_of("new", &chain, [" task ", "eyes", "1"]).unwrap();
        assert_eq!(
            typed.add_body(),
            serde_json::json!({"stage": "new", "type": "task", "label": "eyes",
                "bead_priority": 1, "group": "builders", "when": "5h<90",
                "else": [{"name": "muse"}, {"name": "wait"}]})
        );
        assert_eq!(
            condition_line("5h<90,\nweekly<80\r\n,machine.load<80"),
            "5h<90,weekly<80,machine.load<80"
        );
    }

    /// With no key hint bar the foot still says that Routing's last change
    /// can be taken back: what the undo puts back, by the change it was,
    /// and the key after it, on a Mac and elsewhere.
    #[test]
    fn the_foot_says_what_the_undo_puts_back_and_its_key_for_each_change() {
        assert_eq!(
            route_undo_line(RouteOp::Set, "\u{2318}Z"),
            "the route's change can be taken back (\u{2318}Z)"
        );
        assert_eq!(
            route_undo_line(RouteOp::Add, "Ctrl+Z"),
            "the new route can be taken out again (Ctrl+Z)"
        );
        assert_eq!(
            route_undo_line(RouteOp::Rm, "Ctrl+Z"),
            "the deleted route can be put back (Ctrl+Z)"
        );
        // Each names the key the bar named, whatever the change.
        for op in [RouteOp::Set, RouteOp::Add, RouteOp::Rm] {
            for (mac, key) in [(true, "(\u{2318}Z)"), (false, "(Ctrl+Z)")] {
                assert!(route_undo_line(op, &spell(UNDO_KEY, mac)).ends_with(key));
            }
        }
    }

    /// Edit links… sends a `set` of the new chain held to the one read, and
    /// nothing where the chain is the same; New route… an `add`; Delete an
    /// `rm` held to the chain read. Each undo is the one call the answer
    /// names, and a `set` that changed nothing has none.
    #[test]
    fn each_write_and_its_undo_is_the_one_call_the_yard_names() {
        let read = route("r7", "builders", "", &[]);
        let now = route("r7", "builders", "", &[("muse-builders", "5h<90")]);
        assert_eq!(route_call(Some(&read), &read), None);
        let set = route_call(Some(&read), &now).unwrap();
        assert_eq!(set.op, RouteOp::Set);
        assert_eq!(set.id, "r7");
        assert_eq!(
            set.edit,
            Some(
                serde_json::json!({"group": {"name": "builders", "when": ""},
                "else": [{"name": "muse-builders", "when": "5h<90"}]})
            )
        );
        assert_eq!(set.expect, Some(serde_json::json!({"group": "builders"})));
        let add = route_call(None, &now).unwrap();
        assert_eq!((add.op, add.id.as_str()), (RouteOp::Add, ""));
        assert_eq!(add.route, Some(now.add_body()));
        let rm = delete_call(&now);
        assert_eq!((rm.op, rm.expect), (RouteOp::Rm, Some(now.chain_body())));

        // A set put back: the was chain and note over the is chain.
        let change = RouteChange {
            was: read.clone(),
            is: now.clone(),
        };
        let back = undo_call(RouteOp::Set, &change).unwrap();
        assert_eq!(back.op, RouteOp::Set);
        assert_eq!(
            back.edit,
            Some(
                serde_json::json!({"group": {"name": "builders", "when": ""},
                "else": [], "note": ""})
            )
        );
        assert_eq!(back.expect, Some(now.chain_body()));
        let same = RouteChange {
            was: read.clone(),
            is: read.clone(),
        };
        assert_eq!(undo_call(RouteOp::Set, &same), None);
        // An add put back is an rm of what it made; an rm an add of what it
        // took.
        let added = RouteChange {
            was: Route::default(),
            is: now.clone(),
        };
        assert_eq!(undo_call(RouteOp::Add, &added), Some(delete_call(&now)));
        let removed = RouteChange {
            was: now.clone(),
            is: Route::default(),
        };
        let back = undo_call(RouteOp::Rm, &removed).unwrap();
        assert_eq!((back.op, back.route), (RouteOp::Add, Some(now.add_body())));

        // The undo stands while the routes read as the change left them.
        assert!(undo_stands(
            RouteOp::Set,
            &change,
            std::slice::from_ref(&now)
        ));
        assert!(!undo_stands(
            RouteOp::Set,
            &change,
            std::slice::from_ref(&read)
        ));
        assert!(!undo_stands(RouteOp::Add, &added, &[]));
        assert!(undo_stands(RouteOp::Rm, &removed, &[]));
        assert!(!undo_stands(
            RouteOp::Rm,
            &removed,
            std::slice::from_ref(&now)
        ));
    }

    /// A link's picker offers the yard's groups, the link's own first where
    /// the list lacks it, and never `wait`, which is the chain's end.
    #[test]
    fn a_links_picker_offers_the_yards_groups_and_keeps_its_own() {
        let groups = vec!["builders".to_string(), "muse-builders".to_string()];
        assert_eq!(group_choices("builders", &groups), groups);
        assert_eq!(
            group_choices("gone", &groups),
            vec!["gone", "builders", "muse-builders"]
        );
        assert_eq!(group_choices("", &groups), groups);
    }
}
