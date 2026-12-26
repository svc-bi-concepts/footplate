//! Routing's pages of the depots: who works each stage of a depot's lines,
//! by which route, and what the yard would do there now. The yard-wide
//! routes, which Routing edits, are `agents.rs`'s page and
//! `route_edit.rs`'s; which of the two shows is [`RoutingAt`].
//!
//! The list under Routing has the stages of the yard-wide routes under
//! "Yard-Wide", then each depot. A depot's page has a table for each of its
//! lines, its stages in the line's order. What serves a stage is read from
//! the yard's `Line` ([`Served`]): it names the route a plain task of the
//! operator's takes and every other one that is in effect there. The route
//! itself, its place in the yard's order and what its links would do now are
//! `Routes`'. Nothing is matched here: where `Line` has not answered, a stage
//! shows the group `Flows` names and the depot's own routes, and no verdict.
//!
//! Nothing here writes. A press on a stage opens it in Lines, and
//! `FromRouting` is the way back.

use std::collections::BTreeSet;

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, MouseButton, Pixels, Point, SharedString,
    Stateful, Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{Disableable, IconName, Sizable};

use super::Footplate;
use super::agents::{
    AGENT_RUNNER, DOTS, LinkState, NAME_CHAR, RouteLayout, RowState, Rung, crumbs, dots_control,
    group_model, harness_words, kit_hang, ladder, link_mark, menu_frame, menu_on_right_press,
    page_group, page_row, routed, shell_word, shown_stage,
};
use super::chrome::{read_failed, row_shell};
use super::providers::{ASKING, Lamp, counted, lamp, meta_line, quiet};
use super::ui::{self, tip_words, tipped_row};
use super::words::{begun, capital};
use super::yard::YardEntry;
use crate::api::{Group, LineFlow, LineStage, Providers, Route, WAIT};
use crate::model::{ContextSubject, FlowView, Mode, Model, Selected};
use crate::names;
use crate::select;
use crate::theme::{Palette, TYPE_LABEL, TYPE_META, TYPE_SECTION};

/// What a stage says that no route serves and that is no end of its line.
pub(crate) const NO_ROUTE: &str = "No route: beads wait here";

/// What one says whose routes take some beads and no plain task of the
/// operator's.
const NO_PLAIN: &str = "No route takes the operator's plain tasks";

/// What the end of a line says, where nobody works.
const ENDS: &str = "Ends the line";

/// What a yard with no route at all says, up to the word that opens Lines.
const NO_ROUTES: &str = "A route says who works a stage. This yard has none, so every bead waits where it is. Its operator sets them stage by stage: open a line under";

/// The rest of that sentence, after that word.
const NO_ROUTES_END: &str = "and choose who works its stages.";

/// What the page says to a person who is not the yard's operator.
const NOT_OPERATOR: &str =
    "The yard tells its routes to its operator alone. Ask them who works a stage.";

/// The room a stage's name has at the least and at the most, and the column
/// that says which route it is, in rems.
const STAGE_LEAST: f32 = 6.;
const STAGE_MOST: f32 = 12.;
const ROUTE_WIDE: f32 = 14.;

/// The heads of a line's table over their columns: the groups' takes what
/// the others leave, as in the rows, and the last stands over the ⋯.
fn stage_heads(stage: f32, palette: Palette) -> Div {
    let head = |key: &'static str, words: &'static str| {
        div()
            .debug_selector(move || format!("routing head {key}"))
            .child(words)
    };
    ui::group_heads(Vec::new(), palette)
        .child(head("stage", "Stage").flex_none().w(rems(stage)))
        .child(head("links", "Goes To").flex_1().min_w_0())
        .child(head("route", "Route").flex_none().w(rems(ROUTE_WIDE)))
        .child(div().flex_none().w(px(DOTS)))
}

/// What Routing shows: a stage of the yard-wide routes, or a depot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RoutingAt {
    Wide(String),
    Depot(String),
}

/// A stage opened in Lines from Routing, for as long as its drawer stands
/// open, and where Routing stood.
#[derive(Debug, Clone)]
pub(crate) struct FromRouting {
    yard: String,
    subject: ContextSubject,
    depot: String,
    band: String,
    at: Point<Pixels>,
}

/// Who serves a stage, as far as the yard has said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Served<'a> {
    /// The route a plain task of the operator's takes, by its place in the
    /// stage's routes.
    Route(usize),
    /// Routes serve it, and none takes a plain task of the operator's.
    Others,
    /// No route serves it: a bead there waits.
    Nobody,
    /// It ends the line, and no route serves it.
    Ends,
    /// The yard has not said which route: the group `Flows` names for it,
    /// where it names one.
    Unread(Option<&'a str>),
}

/// A stage of a depot's line with the routes that serve it, in the order the
/// yard tries them.
#[derive(Debug)]
pub(crate) struct StageRow<'a> {
    /// The stage in its line, whatever the depot: `<type>/<stage>`.
    pub key: String,
    pub stage: &'a str,
    /// What the stage is called in its line.
    pub shown: String,
    pub routes: Vec<&'a Route>,
    pub served: Served<'a>,
}

/// A line of a depot.
#[derive(Debug)]
pub(crate) struct LineRows<'a> {
    pub name: &'a str,
    pub flow_type: &'a str,
    pub stages: Vec<StageRow<'a>>,
}

/// The depot's own routes among `routes`.
fn own_of<'a>(routes: &'a [Route], depot: &str) -> Vec<&'a Route> {
    (routes.iter())
        .filter(|route| route.depot.as_deref() == Some(depot))
        .collect()
}

/// The depots Routing lists: the ones the yard serves lines of, in its
/// order, then any that only a route names.
pub(crate) fn routing_depots(model: &Model) -> Vec<&str> {
    let mut depots: Vec<&str> = (model.depots().iter())
        .map(|depot| depot.name.as_str())
        .collect();
    let named: BTreeSet<&str> = (model.routes().unwrap_or_default().iter())
        .filter_map(|route| route.depot.as_deref())
        .filter(|depot| !depot.is_empty() && !depots.contains(depot))
        .collect();
    depots.extend(named);
    depots
}

/// What Routing holds, each counted as what it is; none until the routes
/// were read.
pub(crate) fn routing_words(model: &Model) -> Option<String> {
    let routes = model.routes()?;
    let lines: usize = model.depots().iter().map(|depot| depot.flows.len()).sum();
    Some(match routes.is_empty() {
        true => "no routes".to_string(),
        false => [
            counted(routes.len(), "route", "routes"),
            counted(routing_depots(model).len(), "depot", "depots"),
            counted(lines, "line", "lines"),
        ]
        .join(" \u{b7} "),
    })
}

/// What a depot holds, for its page's head and its row under the pointer.
fn depot_words(model: &Model, depot: &str) -> String {
    let own = own_of(model.routes().unwrap_or_default(), depot).len();
    let lines = model.depot(depot).map_or(0, |depot| depot.flows.len());
    let own = match own {
        0 => "no routes of its own".to_string(),
        own => format!("{} of its own", counted(own, "route", "routes")),
    };
    format!("{own} \u{b7} {}", counted(lines, "line", "lines"))
}

/// One stage as `line` says it is served, else as `Flows` does (`group`).
fn stage_row<'a>(
    key: String,
    (stage, shown): (&'a str, String),
    terminal: bool,
    group: &'a str,
    line: Option<&LineStage>,
    routes: &'a [Route],
    depot: &str,
) -> StageRow<'a> {
    let named = (!group.is_empty()).then_some(group);
    let (listed, served) = match line {
        Some(line) => {
            let first = line.route.as_ref().map(|route| route.id.as_str());
            let ids: Vec<&str> = (first.into_iter())
                .chain(line.other_routes.iter().map(|other| other.id.as_str()))
                .collect();
            let listed: Vec<&Route> = (routes.iter())
                .filter(|route| ids.contains(&route.id.as_str()))
                .collect();
            let served = match first {
                Some(id) => (listed.iter().position(|route| route.id == id))
                    // The two reads are of two moments: the next brings it.
                    .map_or(Served::Unread(named), Served::Route),
                None if ids.is_empty() && terminal => Served::Ends,
                None if ids.is_empty() => Served::Nobody,
                None => Served::Others,
            };
            (listed, served)
        }
        None => {
            let at = |route: &&Route| route.stage == stage;
            let own: Vec<&Route> = own_of(routes, depot).into_iter().filter(at).collect();
            // A yard-wide one may serve it for other beads.
            let any = !own.is_empty() || routes.iter().any(|r| r.is_default() && at(&r));
            let served = match named {
                None if terminal && !any => Served::Ends,
                None if !any => Served::Nobody,
                named => Served::Unread(named),
            };
            (own, served)
        }
    };
    StageRow {
        key,
        stage,
        shown,
        routes: listed,
        served,
    }
}

/// The lines of `depot` with who serves each stage, in the order the yard
/// serves the lines and their stages; and the depot's own routes that no
/// stage of them has.
pub(crate) fn depot_lines<'a>(
    model: &'a Model,
    depot: &str,
) -> (Vec<LineRows<'a>>, Vec<&'a Route>) {
    let routes = model.routes().unwrap_or_default();
    let read = model.routing_line(depot);
    let key = |flow_type: &str, stage: &str| format!("{flow_type}/{stage}");
    let flows = model.depot(depot).map(|depot| depot.flows.as_slice());
    let lines: Vec<LineRows> = (flows.unwrap_or_default().iter())
        .map(|flow| {
            let line: Option<&LineFlow> = read.and_then(|read| {
                (read.iter()).find(|l| l.name == flow.name && l.flow_type == flow.flow_type)
            });
            let stages = (flow.stages.iter())
                .map(|at| {
                    let line =
                        line.and_then(|line| line.stages.iter().find(|l| l.stage == at.stage));
                    stage_row(
                        key(&flow.flow_type, &at.stage),
                        (&at.stage, names::stage(&flow.stages, &at.stage)),
                        at.terminal,
                        &at.group,
                        line,
                        routes,
                        depot,
                    )
                })
                .collect();
            LineRows {
                name: &flow.name,
                flow_type: &flow.flow_type,
                stages,
            }
        })
        .collect();
    let placed: BTreeSet<&str> = (lines.iter())
        .flat_map(|line| &line.stages)
        .flat_map(|stage| &stage.routes)
        .map(|route| route.id.as_str())
        .collect();
    // A seat's names a role and no stage, and is out of no line for that.
    let rest = (own_of(routes, depot).into_iter())
        .filter(|route| route.role.is_empty())
        .filter(|route| !placed.contains(route.id.as_str()))
        .collect();
    (lines, rest)
}

/// Whether two routes take the same beads: the yard's rule for a depot's own
/// route to set a yard-wide one aside there.
fn same_beads(a: &Route, b: &Route) -> bool {
    fn word(word: &Option<String>) -> &str {
        word.as_deref().unwrap_or_default()
    }
    fn labels(route: &Route) -> BTreeSet<&str> {
        (route.label.iter().chain(&route.and_labels))
            .map(String::as_str)
            .filter(|label| !label.is_empty())
            .collect()
    }
    a.stage == b.stage
        && a.role == b.role
        && word(&a.bead_type) == word(&b.bead_type)
        && labels(a) == labels(b)
        && a.bead_priority == b.bead_priority
        && word(&a.originator) == word(&b.originator)
}

/// What a yard-wide route says of the depots whose own route stands in its
/// place; none where no depot has one.
pub(crate) fn set_aside_words(route: &Route, routes: &[Route]) -> Option<String> {
    let mut depots: Vec<&str> = (routes.iter())
        .filter(|own| !own.is_default() && same_beads(own, route))
        .filter_map(|own| own.depot.as_deref())
        .collect();
    depots.dedup();
    (!depots.is_empty()).then(|| format!("Set aside in {}", depots.join(", ")))
}

/// Whose beads a route takes.
pub(crate) fn whose_words(route: &Route) -> String {
    match route.originator.as_deref().unwrap_or_default() {
        "" => "only the operator's beads".to_string(),
        "any" => "everyone's beads".to_string(),
        who => format!("only {who}'s beads"),
    }
}

/// What a group is, where it is more than a name: an agent group's harness
/// and model, a person's group with who is in it, a script's, another
/// yard's. None where the yard's groups were not read.
pub(crate) fn group_is(
    name: &str,
    groups: Option<&[Group]>,
    providers: Option<&Providers>,
) -> Option<String> {
    let Some(group) = groups?.iter().find(|group| group.name == name) else {
        return Some("not a group of this yard".to_string());
    };
    Some(match group.runner.as_str() {
        AGENT_RUNNER => format!(
            "{} \u{b7} {}",
            harness_words(group, providers),
            group_model(group)
        ),
        "manual" => match group.members.as_slice() {
            [] => "people: anyone".to_string(),
            [one] => format!("a person: {one}"),
            many => format!("people: {}", many.join(", ")),
        },
        "exec" => "a script".to_string(),
        "peer" if group.config.peer.is_empty() => "another yard".to_string(),
        "peer" => format!("another yard: {}", group.config.peer),
        other => other.to_string(),
    })
}

/// A link of a depot's route: the group by the name it has in the depot, and
/// what the yard says of it now.
struct Named {
    name: String,
    is: Option<String>,
}

/// The name `group` has in `depot`: a yard-wide route may name each depot's
/// own by a template.
fn in_depot(group: &str, depot: &str) -> String {
    group.replace("{depot}", depot)
}

impl Footplate {
    /// Whether Routing stands in the view.
    pub(crate) fn routes_walked(&self) -> bool {
        self.agents_shown() && self.yard_entry() == YardEntry::Routing
    }

    /// What Routing shows: the depot or the stage that was picked, where the
    /// yard has it, else the first stage of the yard-wide routes, else the
    /// first depot. None before the routes were read, and where the yard has
    /// none.
    pub(crate) fn routing_at(&self) -> Option<RoutingAt> {
        let model = self.model.as_ref()?;
        if model.routes()?.is_empty() {
            return None;
        }
        let depots = routing_depots(model);
        let picked = self.routing_depot.as_deref();
        if let Some(depot) = picked.filter(|picked| depots.contains(picked)) {
            return Some(RoutingAt::Depot(depot.to_string()));
        }
        match shown_stage(&routed(model), self.agents_stage.as_deref()) {
            Some(stage) => Some(RoutingAt::Wide(stage.to_string())),
            None => (depots.first()).map(|depot| RoutingAt::Depot(depot.to_string())),
        }
    }

    /// The stage of the yard-wide routes Routing shows, where it shows one.
    pub(crate) fn routing_stage(&self) -> Option<String> {
        match self.routing_at()? {
            RoutingAt::Wide(stage) => Some(stage),
            RoutingAt::Depot(_) => None,
        }
    }

    /// The depot Routing shows, where it shows one.
    pub(crate) fn depot_routed(&self) -> Option<String> {
        match self.routing_at()? {
            RoutingAt::Depot(depot) => Some(depot),
            RoutingAt::Wide(_) => None,
        }
    }

    /// The route `id` of the stage Routing shows, as read: a yard-wide one.
    pub(crate) fn shown_route(&self, id: &str) -> Option<(Route, String)> {
        let stage = self.routing_stage()?;
        let route = (self.model.as_ref()?.routes()?.iter())
            .find(|route| route.id == id && route.is_default() && route.stage == stage)?;
        Some((route.clone(), stage))
    }

    /// The rows the keys walk on the depot's page: its stages, line by line.
    pub(crate) fn stage_keys(&self) -> Vec<String> {
        let (Some(model), Some(depot)) = (self.model.as_ref(), self.depot_routed()) else {
            return Vec::new();
        };
        (depot_lines(model, &depot).0.into_iter())
            .flat_map(|line| line.stages)
            .map(|stage| stage.key)
            .collect()
    }

    /// Shows `at` as a press on its row in the list does, from its top.
    pub(crate) fn show_routing(&mut self, at: RoutingAt, cx: &mut Context<Self>) {
        self.screen_open = None;
        match at {
            RoutingAt::Wide(stage) => {
                self.agents_stage = Some(stage);
                self.routing_depot = None;
            }
            RoutingAt::Depot(depot) => self.routing_depot = Some(depot),
        }
        self.agents_routes_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        // A menu or the walk stands on a row of the page left.
        self.leave_page(cx);
        cx.notify();
    }

    /// Everything Routing's list has to show, in its order.
    pub(crate) fn routing_places(&self) -> Vec<RoutingAt> {
        let Some(model) = (self.model.as_ref())
            .filter(|model| model.routes().is_some_and(|routes| !routes.is_empty()))
        else {
            return Vec::new();
        };
        let wide = routed(model).into_iter();
        (wide.map(|(stage, _)| RoutingAt::Wide(stage.to_string())))
            .chain((routing_depots(model).into_iter()).map(|d| RoutingAt::Depot(d.to_string())))
            .collect()
    }

    /// Asks the yard, at each frame that Routing shows, for what it has not
    /// said yet: the routes, where the view was opened on another yard, and
    /// the line of the depot that shows.
    pub(crate) fn sync_routing(&mut self, cx: &mut Context<Self>) {
        if !self.routes_walked() || self.down.is_some() {
            return;
        }
        let Some(model) = self.model.as_ref().filter(|model| model.is_operator()) else {
            return;
        };
        let never = model.routes().is_none()
            && !model.routes_asking()
            && !model.routes_unserved()
            && model.routes_notice().is_none();
        if never {
            self.change(cx, Model::ask_routing);
        }
        let Some(depot) = self.depot_routed() else {
            return;
        };
        if (self.model.as_ref()).is_some_and(|model| model.routing_line_wanted(&depot)) {
            self.change(cx, |model| model.read_routing_line(&depot));
        }
    }

    /// [`Footplate::leave_page`] as another yard is shown: the stage of a
    /// depot that was walked to stays the one, for the depot of that name.
    pub(crate) fn leave_yards_page(&mut self, cx: &gpui::App) {
        let stage = (self.agents_open && self.agents_entry == YardEntry::Routing)
            .then(|| self.agents_band.take())
            .flatten()
            .filter(|band| band.contains('/'));
        self.leave_page(cx);
        self.agents_band = stage;
    }

    /// The rows under Routing in the list: the stages of the yard-wide
    /// routes, where the yard has some, then the depots, each with how many
    /// routes are its own. `in_view` brings the chosen one in view.
    pub(crate) fn routing_rows(
        &self,
        model: &Model,
        in_view: impl Fn() -> Option<AnyElement>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(at) = self.routing_at() else {
            return Vec::new();
        };
        let label = |key: &'static str, title: &'static str| {
            div()
                .debug_selector(move || format!("routing label {key}"))
                .pl(px(super::agents::STAGE_INDENT + 16.))
                .pt_2()
                .pb_1()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(title)
                .into_any_element()
        };
        let mut rows = Vec::new();
        let wide = routed(model);
        if !wide.is_empty() {
            rows.push(label("wide", "Yard-Wide"));
        }
        let ids: Vec<&str> = wide.iter().map(|(stage, _)| *stage).collect();
        let called = names::wide(model.depots(), &ids);
        for ((stage, routes), called) in wide.iter().zip(&called) {
            let shown = at == RoutingAt::Wide(stage.to_string());
            rows.push(
                self.stage_row((stage, called), routes, shown, palette, cx)
                    .children(shown.then(&in_view).flatten())
                    .into_any_element(),
            );
        }
        let routes = model.routes().unwrap_or_default();
        let depots = routing_depots(model);
        if !depots.is_empty() {
            rows.push(label("depots", "Depots"));
        }
        for depot in depots {
            let shown = at == RoutingAt::Depot(depot.to_string());
            let id = format!("routing depot {depot}");
            let count = format!("{id} count");
            let own = own_of(routes, depot).len();
            let tip = tip_words(capital(&depot_words(model, depot)));
            let picked = depot.to_string();
            rows.push(
                tipped_row(row_shell(id.clone(), shown, palette), &id, tip)
                    .pl(px(super::agents::STAGE_INDENT))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.show_routing(RoutingAt::Depot(picked.clone()), cx)
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(rems(TYPE_LABEL))
                            .child(depot.to_string()),
                    )
                    .child(
                        div()
                            .debug_selector(move || count.clone())
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(own.to_string()),
                    )
                    .children(shown.then(&in_view).flatten())
                    .into_any_element(),
            );
        }
        rows
    }

    /// The head of a depot's page: `Routing › web`, with what it holds.
    pub(crate) fn routed_head(&self, model: &Model, depot: &str, palette: Palette) -> ui::PaneHead {
        ui::pane_head("agents", "", palette)
            .lead(crumbs(&["Routing", depot], palette))
            .quiet(depot_words(model, depot))
    }

    /// What stands on Routing where there are no rows to show, or over the
    /// ones an earlier read left: that the yard is asked, why a read failed
    /// with what asks again, that the yard has no such call, that the person
    /// is not its operator, that it has no routes. Each looks its own, and
    /// whether the rows follow.
    pub(crate) fn routing_state(
        &self,
        body: Stateful<Div>,
        model: Option<&Model>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> (Stateful<Div>, bool) {
        let glyph = || ui::track_glyph_at(32., palette.faint).into_any_element();
        let asking = |body: Stateful<Div>| {
            body.child(quiet("agents asking", ASKING.to_string(), palette).mb(px(10.)))
        };
        let Some(model) = model else {
            return (asking(body), false);
        };
        if !model.is_operator() {
            let state = ui::empty_state(
                "routing not operator",
                glyph(),
                "For the Operator",
                NOT_OPERATOR,
                None,
                palette,
            );
            return (body.child(state), false);
        }
        if model.routes_unserved() {
            let state = ui::empty_state(
                "agents too old",
                glyph(),
                "This Yard Cannot Say",
                &format!("{}.", crate::model::ROUTES_TOO_OLD),
                None,
                palette,
            );
            return (body.child(state), false);
        }
        let read = model.routes();
        let depot = self.depot_routed();
        // Of the depot that shows, its line: the routes stand without it.
        let of_line = |ask: fn(&Model, &str) -> bool| {
            (depot.as_deref()).is_some_and(|depot| ask(model, depot))
        };
        let line_notice = (depot.as_deref())
            .and_then(|depot| model.routing_line_notice(depot))
            .filter(|_| !of_line(Model::routing_line_unserved));
        // The notice names the read as well, which stands over it here.
        let why = |notice: &'_ str| match notice.split_once(": ") {
            Some((_, why)) => begun(why),
            None => begun(notice),
        };
        let failed = (model.routes_notice())
            .map(|why| ("The routes could not be read.", why))
            .or(line_notice.map(|why| ("Who works this depot's stages could not be read.", why)));
        let body = match failed {
            Some((what, notice)) => {
                let again = ui::button_bezel("routing again", "Try Again")
                    .disabled(model.routes_asking() || of_line(Model::routing_line_asking))
                    .on_click(cx.listener(|this, _, _, cx| this.change(cx, Model::ask_routing)));
                body.child(
                    div()
                        .pb_5()
                        .child(read_failed(
                            "agents notice",
                            what,
                            &why(notice),
                            again,
                            palette,
                        ))
                        .when(read.is_some(), |el| {
                            el.child(
                                quiet(
                                    "routing kept",
                                    "What was read before stands below.".to_string(),
                                    palette,
                                )
                                .pt_3(),
                            )
                        }),
                )
            }
            None if read.is_none() => asking(body),
            None if of_line(|m, d| m.routing_line(d).is_none() && !m.routing_line_unserved(d)) => {
                body.child(
                    quiet(
                        "routing asking line",
                        "Asking the yard who works each stage\u{2026}".to_string(),
                        palette,
                    )
                    .mb(px(10.)),
                )
            }
            None if of_line(Model::routing_line_unserved) => body.child(
                quiet(
                    "routing line too old",
                    "This yard's yardr does not say which route a bead takes: the groups its lines name and the depot's own routes are listed.".to_string(),
                    palette,
                )
                .mb(px(10.)),
            ),
            None => body,
        };
        match read {
            None => (body, false),
            Some([]) => (body.child(self.no_routes(palette, cx)), false),
            Some(_) => (body, true),
        }
    }

    /// The page of a yard that has no route: what that means and who sets
    /// one, with "Lines" the link there. Each word is a piece of its own, so
    /// that the sentence wraps round the link as prose does.
    fn no_routes(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let words = |text: &str| {
            (text.split_whitespace())
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        let sentence = div()
            .debug_selector(|| "agents routes in lines".to_string())
            .w_full()
            .flex()
            .flex_wrap()
            .justify_center()
            .items_baseline()
            .gap_x_1()
            .children(words(NO_ROUTES))
            .child(
                ui::kit_link(
                    "agents routes lines open".to_string(),
                    Mode::Timetable.label(),
                )
                .text_size(rems(crate::theme::TYPE_BODY))
                // In a text a link is underlined at rest too.
                .text_decoration_1()
                .on_click(
                    cx.listener(|this, _, window, cx| this.set_mode(Mode::Timetable, window, cx)),
                ),
            )
            .children(words(NO_ROUTES_END));
        ui::empty_state_with(
            "agents routes none",
            ui::track_glyph_at(32., palette.faint).into_any_element(),
            "No Routes",
            sentence.into_any_element(),
            None,
            palette,
        )
    }

    /// A depot's page: a table for each of its lines, on one `line` a stage
    /// where the pane has the room, and one for the routes of its own that no
    /// stage of its lines has.
    pub(crate) fn depot_page(
        &self,
        body: Stateful<Div>,
        model: &Model,
        depot: &str,
        line: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let mut body = body;
        if let Some(error) = (model.depot(depot))
            .map(|depot| depot.error.as_str())
            .filter(|error| !error.is_empty())
        {
            body = body.child(
                super::chrome::fault_line(
                    "routing depot failed",
                    format!("The lines of {depot} could not be read: {error}"),
                    palette,
                )
                .pb_3(),
            );
        }
        let (lines, rest) = depot_lines(model, depot);
        let longest = (lines.iter())
            .flat_map(|line| &line.stages)
            .map(|stage| stage.shown.chars().count())
            .max()
            .unwrap_or(0);
        // The names are semibold, a little wider than what is measured by.
        let stage_wide =
            (longest as f32 * NAME_CHAR * 1.12 * TYPE_LABEL).clamp(STAGE_LEAST, STAGE_MOST);
        let layout = match line {
            true => RouteLayout::Line(stage_wide),
            false => RouteLayout::Two,
        };
        for (at, line) in lines.iter().enumerate() {
            body = body.child(table_title(
                format!("routing line {}/{}", line.flow_type, line.name),
                (names::flow(line.name), line.name),
                match line.flow_type {
                    "" => "every bead type without a line of its own".to_string(),
                    of => format!("beads of type {of}"),
                },
                at == 0,
                palette,
            ));
            if line.stages.is_empty() {
                body = body.child(quiet(
                    "routing line empty",
                    "This line has no stages.".to_string(),
                    palette,
                ));
                continue;
            }
            let heads = match layout {
                RouteLayout::Line(stage) => Some(stage_heads(stage, palette)),
                RouteLayout::Two => None,
            };
            let count = line.stages.len();
            let first = at == 0;
            let rows: Vec<AnyElement> = (line.stages.iter().enumerate())
                .map(|(place, stage)| {
                    self.depot_stage(
                        model,
                        depot,
                        stage,
                        (place, count, first),
                        layout,
                        palette,
                        cx,
                    )
                })
                .collect();
            body = body.child(
                page_group(&format!("routing table {}", line.flow_type), palette)
                    .children(heads)
                    .children(rows),
            );
        }
        if lines.is_empty() && rest.is_empty() {
            return body.child(quiet(
                "routing no lines",
                "This depot has no line, and no route of its own.".to_string(),
                palette,
            ));
        }
        if rest.is_empty() {
            return body;
        }
        let count = rest.len();
        body.child(table_title(
            "routing rest".to_string(),
            ("Outside the Lines", "Outside the Lines"),
            "this depot's own routes that no stage above has".to_string(),
            lines.is_empty(),
            palette,
        ))
        .child(
            page_group("routing outside", palette).children(rest.iter().enumerate().map(
                |(place, route)| {
                    let selector = format!("routing outside {}", route.id);
                    page_row(
                        selector.clone(),
                        (place == 0, place + 1 == count),
                        RowState::Rest,
                        false,
                        palette,
                    )
                    .child(self.route_line(
                        model,
                        depot,
                        route,
                        selector,
                        Some(names::alone(&route.stage)),
                        line,
                        palette,
                    ))
                },
            )),
        )
    }

    /// A stage of a depot's line as a row: its name, who takes a plain task
    /// of the operator's there, by which route and whose beads that takes,
    /// with how many routes more, which open under it. A press opens the
    /// stage in Lines.
    #[allow(clippy::too_many_arguments)]
    fn depot_stage(
        &self,
        model: &Model,
        depot: &str,
        row: &StageRow<'_>,
        (place, count, first_line): (usize, usize, bool),
        layout: RouteLayout,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = row.key.clone();
        let selector = format!("routing stage {key}");
        let one = matches!(layout, RouteLayout::Line(_));
        let opened = self
            .routing_opened
            .contains(&(depot.to_string(), key.clone()));
        let route = match row.served {
            Served::Route(at) => row.routes.get(at).copied(),
            _ => None,
        };
        let says = |words: &str, state: Option<Lamp>, warns: bool| {
            let says = format!("{selector} says");
            div()
                .debug_selector(move || says.clone())
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .text_size(rems(TYPE_LABEL))
                .text_color(match warns {
                    true => palette.warn,
                    false => palette.faint,
                })
                .children(state.map(|state| lamp(state, palette)))
                .child(div().min_w_0().child(words.to_string()))
                .into_any_element()
        };
        let goes = match (row.served, route) {
            (_, Some(route)) => self
                .route_links(model, depot, route, &selector, palette)
                .into_any_element(),
            (Served::Nobody, _) => says(NO_ROUTE, Some(Lamp::Failed), true),
            (Served::Others, _) => says(NO_PLAIN, Some(Lamp::Off), false),
            (Served::Ends, _) => says(ENDS, None, false),
            (Served::Unread(Some(group)), _) => self
                .group_cell(model, group, &selector, palette)
                .into_any_element(),
            (Served::Unread(None), _) | (Served::Route(_), None) => says(
                match row.routes.is_empty() {
                    true => "Not known",
                    false => "Not known who takes a plain task",
                },
                None,
                false,
            ),
        };
        let more = row.routes.len() - usize::from(route.is_some());
        let which = div()
            .debug_selector({
                let selector = format!("{selector} route");
                move || selector.clone()
            })
            .min_w_0()
            .flex()
            .map(|el| match layout {
                RouteLayout::Line(_) => el.flex_none().w(rems(ROUTE_WIDE)).flex_col().items_start(),
                RouteLayout::Two => el.flex_wrap().items_center().gap_x_4(),
            })
            .children(
                route.map(|route| self.scope_lines(model, route, &selector, (false, one), palette)),
            )
            .when(more > 0, |el| {
                let toggled = (depot.to_string(), key.clone());
                let label = match (opened, route.is_some()) {
                    (true, _) => "Hide Routes".to_string(),
                    (false, true) => format!(
                        "{more} More {}",
                        ["Routes", "Route"][usize::from(more == 1)]
                    ),
                    (false, false) => {
                        format!("Show {}", counted(more, "Route", "Routes"))
                    }
                };
                el.child(
                    div()
                        // A press on a control is not the row's.
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            ui::in_row(ui::button_plain(format!("{selector} more"), label))
                                .small()
                                .ml(px(-8.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_stage_routes(toggled.clone(), cx)
                                })),
                        ),
                )
            });
        let menu_key = stage_menu_key(&key);
        let open = self.providers_menu.as_deref() == Some(menu_key.as_str());
        let menu = (self.menu_at_dots(&menu_key))
            .then(|| self.open_menu_for(&menu_key))
            .flatten()
            .map(|popup| menu_frame(format!("{selector} menu list"), popup, cx));
        let dots = dots_control(
            format!("{selector} menu"),
            self.menu_at_dots(&menu_key),
            cx.listener({
                let key = key.clone();
                move |this, _, _, cx| this.toggle_stage_menu(&key, cx)
            }),
        );
        let end = div()
            .flex_none()
            .w(px(DOTS))
            .flex()
            .justify_end()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(kit_hang(
                dots,
                format!("{selector} edit"),
                &self.panel_spots,
                menu,
            ));
        let name = div()
            .debug_selector({
                let selector = format!("{selector} name");
                move || selector.clone()
            })
            .min_w_0()
            .truncate()
            .text_size(rems(TYPE_LABEL))
            .font_weight(FontWeight::SEMIBOLD)
            .child(row.shown.clone());
        let named =
            |name: Div| ui::named(name, format!("{selector} called"), &row.shown, row.stage);
        let walked = self.agents_band.as_deref() == Some(key.as_str());
        let first = place == 0;
        let last = place + 1 == count && !opened;
        let shell = page_row(
            selector.clone(),
            (first && !one, last),
            RowState::of(walked, open),
            true,
            palette,
        );
        let shell = match layout {
            RouteLayout::Line(stage) => shell
                .child(named(name.flex_none().w(rems(stage))))
                .child(div().flex_1().min_w_0().child(goes))
                .child(which)
                .child(end),
            RouteLayout::Two => shell.items_start().child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        (div().flex().items_center())
                            .child(named(name.flex_1()))
                            .child(end),
                    )
                    .child(goes)
                    .child(which),
            ),
        };
        let shell = shell
            .when(
                self.agents_group_scroll_to.as_deref() == Some(key.as_str()),
                |shell| {
                    let top = first && first_line;
                    shell.child(self.brought_in_view(&self.agents_routes_scroll, top, cx))
                },
            )
            .on_click(cx.listener({
                let key = key.clone();
                move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() == 1 {
                        this.open_routed_stage(&key, window, cx);
                    }
                }
            }));
        let shell = menu_on_right_press(shell, menu_key, cx);
        if !opened {
            return shell.into_any_element();
        }
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(shell)
            .child(self.opened_routes(model, depot, row, place + 1 == count, one, palette))
            .into_any_element()
    }

    /// The routes of a stage whose row stands open, in the order the yard
    /// tries them, numbered.
    fn opened_routes(
        &self,
        model: &Model,
        depot: &str,
        row: &StageRow<'_>,
        last: bool,
        one: bool,
        palette: Palette,
    ) -> Div {
        let selector = format!("routing stage {} routes", row.key);
        div()
            .debug_selector({
                let selector = selector.clone();
                move || selector.clone()
            })
            .w_full()
            .px(px(ui::GROUP_SIDE))
            .pb_3()
            .flex()
            .flex_col()
            .gap_3()
            .when(last, |el| {
                el.rounded_b(px(super::metrics::RADIUS_CARD - 1.))
            })
            .child(
                meta_line(
                    match row.served {
                        Served::Unread(_) => "This depot's own routes here:".to_string(),
                        _ => "The yard tries these in this order:".to_string(),
                    },
                    palette,
                )
                .debug_selector(move || format!("{selector} order")),
            )
            .children(row.routes.iter().enumerate().map(|(place, route)| {
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .w(rems(1.25))
                            .text_size(rems(TYPE_META))
                            .line_height(rems(1.25))
                            .text_color(palette.faint)
                            .child((place + 1).to_string()),
                    )
                    .child(self.route_line(
                        model,
                        depot,
                        route,
                        format!("routing stage {} {}", row.key, route.id),
                        None,
                        one,
                        palette,
                    ))
            }))
    }

    /// One route in a list of them: what it takes, whose beads and whether it
    /// is the depot's own, then where they go.
    #[allow(clippy::too_many_arguments)]
    fn route_line(
        &self,
        model: &Model,
        depot: &str,
        route: &Route,
        selector: String,
        stage: Option<&str>,
        one: bool,
        palette: Palette,
    ) -> Div {
        let takes = capital(&super::agents::takes_what(route));
        let takes = match stage {
            Some(stage) => format!("{stage}: {}", super::agents::takes_what(route)),
            None => takes,
        };
        let marker = selector.clone();
        let words = div()
            .min_w_0()
            .when(one, |el| el.flex_none().w(rems(ROUTE_WIDE)))
            .flex()
            .flex_col()
            .child(
                div()
                    .debug_selector({
                        let selector = format!("{selector} takes: {takes}");
                        move || selector.clone()
                    })
                    .text_size(rems(TYPE_LABEL))
                    .line_height(rems(1.25))
                    .child(takes),
            )
            .child(self.scope_lines(model, route, &selector, (true, one), palette));
        let links = self.route_links(model, depot, route, &selector, palette);
        div()
            .debug_selector(move || marker.clone())
            .flex_1()
            .min_w_0()
            .flex()
            .map(|el| match one {
                true => el.items_start().gap_3(),
                false => el.flex_col().gap_1(),
            })
            .child(words)
            .child(links.when(one, |el| el.flex_1()))
    }

    /// Whether a route is yard-wide or the depot's own, whose beads it takes,
    /// what more it asks of them where the row has not said it (`takes_said`),
    /// and that it stands in front of a yard-wide one.
    fn scope_lines(
        &self,
        model: &Model,
        route: &Route,
        selector: &str,
        (takes_said, one): (bool, bool),
        palette: Palette,
    ) -> Div {
        let own = !route.is_default();
        let scope = match own {
            true => "This depot's own",
            false => "Yard-wide",
        };
        let takes = super::agents::takes_what(route);
        let whose = match takes_said || takes == super::agents::PLAIN {
            true => whose_words(route),
            false => format!("{takes} \u{b7} {}", whose_words(route)),
        };
        let before = own
            && (model.routes().unwrap_or_default().iter())
                .any(|wide| wide.is_default() && same_beads(wide, route));
        // On a line of their own a dot parts them, which ends the one before
        // it, so that no line begins with one.
        let line = |name: &str, words: String, more: bool| {
            let selector = format!("{selector} {name}: {words}");
            div()
                .debug_selector(move || selector.clone())
                .child(match more && !one {
                    true => format!("{words} \u{b7}"),
                    false => words,
                })
        };
        div()
            .min_w_0()
            .flex()
            .map(|el| match one {
                true => el.flex_col(),
                false => el.flex_wrap().gap_x_1(),
            })
            .text_size(rems(TYPE_META))
            .line_height(rems(1.125))
            .text_color(palette.faint)
            .child(line("scope", scope.to_string(), true).text_color(palette.text))
            .child(line("whose", capital(&whose), before))
            .when(before, |el| {
                let words = "In place of the yard-wide one".to_string();
                el.child(line("before", words, false))
            })
    }

    /// Where a route's beads go: its groups in the order they are tried,
    /// each with its condition, what the yard says it would do now and what
    /// it is, and the wait where the chain ends in one.
    fn route_links(
        &self,
        model: &Model,
        depot: &str,
        route: &Route,
        selector: &str,
        palette: Palette,
    ) -> Div {
        let rungs = ladder(route, &chrono::Local::now());
        let waits = route.links().any(|(group, _)| group == WAIT);
        let groups = model.groups();
        let after = |at: usize| {
            (at > 0).then(|| {
                div()
                    .flex_none()
                    .mx(px(10.))
                    .text_size(rems(TYPE_LABEL))
                    .text_color(palette.faint)
                    .child("\u{203a}")
            })
        };
        let count = rungs.len();
        div()
            .debug_selector({
                let selector = format!("{selector} links");
                move || selector.clone()
            })
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_y_1()
            .children(rungs.into_iter().enumerate().map(|(at, rung)| {
                let named = Named {
                    name: in_depot(rung.group, depot),
                    is: group_is(&in_depot(rung.group, depot), groups, model.providers()),
                };
                // The yard judges a template by its own name, which is no
                // group: that says nothing of the depot's.
                let rung = match named.name == rung.group {
                    true => rung,
                    false => Rung {
                        state: match groups
                            .into_iter()
                            .flatten()
                            .any(|group| group.name == named.name && group.limit == 0)
                        {
                            true => LinkState::Paused,
                            false => LinkState::Unread,
                        },
                        why: "",
                        ..rung
                    },
                };
                div()
                    .max_w_full()
                    .flex()
                    .items_center()
                    .children(after(at))
                    .child(link_mark(
                        format!("{selector} link {at}"),
                        &named.name,
                        &rung,
                        named.is.as_deref(),
                        palette,
                    ))
            }))
            .when(waits, |el| {
                el.child(
                    div()
                        .debug_selector({
                            let selector = format!("{selector} waits");
                            move || selector.clone()
                        })
                        .flex()
                        .items_center()
                        .children(after(count))
                        .child(
                            div()
                                .text_size(rems(TYPE_LABEL))
                                .text_color(palette.faint)
                                .child("Waits"),
                        ),
                )
            })
    }

    /// The group `Flows` names for a stage, where the yard has not said by
    /// which route: what it is, and no verdict.
    fn group_cell(&self, model: &Model, group: &str, selector: &str, palette: Palette) -> Div {
        let is = group_is(group, model.groups(), model.providers());
        div().min_w_0().child(link_mark(
            format!("{selector} link 0"),
            group,
            &Rung {
                group,
                when: "",
                state: LinkState::Unread,
                why: "",
            },
            is.as_deref(),
            palette,
        ))
    }

    /// The routes of a stage stand open under its row, or shut again.
    fn toggle_stage_routes(&mut self, at: (String, String), cx: &mut Context<Self>) {
        self.next_act();
        if !self.routing_opened.remove(&at) {
            self.routing_opened.insert(at);
        }
        cx.notify();
    }

    /// A stage's ⋯ menu stands open, or shuts again.
    pub(crate) fn toggle_stage_menu(&mut self, key: &str, cx: &mut Context<Self>) {
        let key = stage_menu_key(key);
        let open = self.providers_menu.as_deref() == Some(key.as_str());
        self.next_act();
        if !open {
            self.providers_menu = Some(key);
        }
        cx.notify();
    }

    /// The stage the keys act on where Routing shows a depot, by its key.
    pub(crate) fn acted_stage(&self) -> Option<String> {
        self.depot_routed()?;
        self.acted_band()
    }

    /// The agent group Show Group opens for the stage `key`: the first that
    /// its route for a plain task names; of a stage with none, the first of
    /// its other routes'.
    pub(crate) fn stage_group(&self, key: &str) -> Option<String> {
        let model = self.model.as_ref()?;
        let depot = self.depot_routed()?;
        let agents = self.agent_group_names();
        let (lines, _) = depot_lines(model, &depot);
        let row = (lines.into_iter())
            .flat_map(|line| line.stages)
            .find(|row| row.key == key)?;
        let first = match row.served {
            Served::Route(at) => row.routes.get(at).copied(),
            Served::Unread(Some(group)) => {
                return (agents.into_iter()).find(|agent| agent == group);
            }
            _ => None,
        };
        (first.into_iter())
            .chain(row.routes.iter().copied())
            .flat_map(|route| route.links().map(|(group, _)| in_depot(group, &depot)))
            .find(|group| agents.contains(group))
    }

    /// The items of a stage's menu: nothing that changes a route. None where
    /// the page has the stage no more.
    pub(crate) fn stage_menu(&self, key: &str) -> Option<Vec<super::agents::MenuEntry>> {
        use super::agents::MenuEntry;
        let model = self.model.as_ref()?;
        let depot = self.depot_routed()?;
        let (lines, _) = depot_lines(model, &depot);
        let row = (lines.iter())
            .flat_map(|line| &line.stages)
            .find(|row| row.key == key)?;
        let entry =
            |word: &str, label: &str, disabled: bool, act: super::agents::MenuAct| MenuEntry {
                selector: format!("routing stage {key} menu {word}"),
                label: label.to_string(),
                separated: false,
                danger: false,
                disabled,
                act,
                more: super::agents::MenuMore::default(),
            };
        let of = || key.to_string();
        let mut entries = vec![entry("open", "Open Stage", false, {
            let key = of();
            Box::new(move |this, window, cx| this.open_routed_stage(&key, window, cx))
        })];
        let wide = match row.served {
            Served::Route(at) => row.routes.get(at).filter(|route| route.is_default()),
            _ => None,
        };
        if let Some(route) = wide {
            let (stage, id) = (route.stage.clone(), route.id.clone());
            entries.push(entry(
                "wide",
                "Show Yard-Wide Route",
                false,
                Box::new(move |this, _, cx| {
                    this.show_routing(RoutingAt::Wide(stage.clone()), cx);
                    this.agents_row_to = true;
                    this.arrive_at(Some(id.clone()));
                }),
            ));
        }
        if row.routes.len() > 1 || !matches!(row.served, Served::Route(_)) && !row.routes.is_empty()
        {
            let at = (depot.clone(), of());
            let label = match self.routing_opened.contains(&at) {
                true => "Hide Routes",
                false => "Show All Routes",
            };
            entries.push(entry(
                "routes",
                label,
                false,
                Box::new(move |this, _, cx| this.toggle_stage_routes(at.clone(), cx)),
            ));
        }
        let group = self.stage_group(key);
        entries.push(entry("group", "Show Group", group.is_none(), {
            Box::new(move |this, _, cx| {
                if let Some(group) = &group {
                    this.show_group(group, cx);
                }
            })
        }));
        entries.push(entry("copy", "Copy Command", false, {
            Box::new(move |this, _, cx| this.copy_depot_command(cx))
        }));
        Some(entries)
    }

    /// Copy Command on a depot's page: `yardr route list --depot <depot>` on
    /// the clipboard, which lists what the page does.
    pub(crate) fn copy_depot_command(&mut self, cx: &mut Context<Self>) {
        self.next_act();
        if let Some(depot) = self.depot_routed() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!(
                "yardr route list --depot {}",
                shell_word(&depot)
            )));
        }
        cx.notify();
    }

    /// Opens the stage `key` of the depot that shows where its line is: in
    /// Lines, the flow's list with the stage's drawer beside it. The drawer
    /// has the way back.
    pub(crate) fn open_routed_stage(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(depot) = self.depot_routed() else {
            return;
        };
        let found = self.model.as_ref().and_then(|model| {
            (depot_lines(model, &depot).0.into_iter()).find_map(|line| {
                let row = line.stages.iter().find(|row| row.key == key)?;
                Some((
                    line.name.to_string(),
                    line.flow_type.to_string(),
                    row.stage.to_string(),
                ))
            })
        });
        let Some((flow, flow_type, stage)) = found else {
            return;
        };
        self.next_act();
        let from = FromRouting {
            yard: self.yard.clone(),
            subject: ContextSubject::Stage {
                depot: depot.clone(),
                flow: flow.clone(),
                flow_type: flow_type.clone(),
                stage: stage.clone(),
            },
            depot: depot.clone(),
            band: key.to_string(),
            at: self.agents_routes_scroll.offset(),
        };
        self.set_mode(Mode::Timetable, window, cx);
        self.select(
            Selected::Flow(depot.clone(), flow.clone(), flow_type.clone()),
            window,
            cx,
        );
        self.set_flow_view(FlowView::List, cx);
        self.open_station(depot, flow, flow_type, stage, cx);
        self.from_routing = Some(from);
        cx.notify();
    }

    /// Whether the stage's drawer that stands open was opened from Routing,
    /// in this yard, and so leads back there.
    pub(crate) fn leads_to_routing(&self) -> bool {
        (self.from_routing.as_ref())
            .zip(self.context.as_ref())
            .is_some_and(|(from, open)| from.yard == self.yard && from.subject == open.subject)
    }

    /// Back to Routing, where it was left: the depot, the place in its page
    /// and the row.
    pub(crate) fn back_to_routing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.from_routing.take() else {
            return;
        };
        self.open_entry(YardEntry::Routing, window, cx);
        self.routing_depot = Some(from.depot);
        self.agents_band = Some(from.band);
        self.agents_group_scroll_to = None;
        self.agents_routes_scroll.set_offset(from.at);
        cx.notify();
    }

    /// The drawer's button back to Routing.
    pub(crate) fn routing_back(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.leads_to_routing().then(|| {
            ui::button_symbol(
                "context to routing",
                IconName::ChevronLeft,
                ui::tip_of("Back to Routing", Some("Esc".into())),
            )
            .on_click(cx.listener(|this, _, window, cx| this.back_to_routing(window, cx)))
            .into_any_element()
        })
    }
}

/// The key a stage's ⋯ menu is kept open by, among the Yard view's menus.
pub(crate) fn stage_menu_key(key: &str) -> String {
    format!("stage {key}")
}

/// The name over a table of a depot's page, and what it is of.
fn table_title(
    selector: String,
    (title, id): (&str, &str),
    of: String,
    first: bool,
    palette: Palette,
) -> Div {
    let key = format!("{selector} name");
    div()
        .debug_selector(move || selector.clone())
        .flex_none()
        .when(!first, |el| el.pt_6())
        .pb_2()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap_x_2()
        .child(ui::named(
            div()
                .text_size(rems(TYPE_SECTION))
                .line_height(select::line_of(TYPE_SECTION))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(title.to_string())),
            key,
            title,
            id,
        ))
        .child(meta_line(of, palette))
}
