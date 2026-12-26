//! The timetable's views: the arrivals pane with its panel of
//! tracks and departures board, the lines' flows, and the beads that
//! travel with no line.

use std::collections::HashSet;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, MouseButton, Pixels, ScrollHandle, SharedString,
    Stateful, Window, div, prelude::*, px, relative, rems, rgba,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::button::Button;

use super::Footplate;
use super::ask::section_head;
use super::assign::{ASSIGN, ASSIGN_ALL};
use super::build::{NEW_LINE, NEW_LINE_KEY, first_line_depot, flowless};
use super::chrome::row_shell;
use super::metrics::{
    BACKLOG_TITLES, BUILD_ACTS, BUILD_ACTS_CHAT, BoardColumns, CONTEXT_WIDTH, CONTROL_H,
    CONTROL_ROW_H, FLOW_EDIT, FLOW_ID, HEAD_INSET, LINE_COLUMN, LINE_DOTS, LINE_HEAD, LINES_SIDE,
    LIST_INSET, PANE_SIDE, QUIET_NAME, RADIUS_CARD, RADIUS_CONTROL, ROW_LAMP, ROW_LAMP_GAP,
    ROW_SIDE, SUB_ROW_INDENT, TABLE_MAX, board_columns, flow_head_fits, flow_meta, grown,
    panel_head_chip_fits, words_wide,
};
use super::panel::{
    buffer_stop, column_rule, fault_line, lines_too_old, panel_card, panel_stage_name, waits_head,
};
use super::screen::screen_control;
use super::state::Counts;
use super::ui::{
    Choice, MarkShape, Picker, SEARCH_AT, Tip, button_plain, count_chip, empty_state, fold_chevron,
    group, group_row, kit_link, measure, outcome_glyph, pane_head, segmented, select as kit_select,
    status_mark, text_measured, text_measured_in, tip_words, tipped, tipped_row, track_glyph_at,
    yard_mark,
};
use super::words::{
    ALL_DEPOTS, ALL_YARDS, backlog_words, bead_waits, bead_words, capital, chip_you,
    decide_move_words, depot_lamp, flow_origin_words, flow_path, flow_status, headcode_color,
    lamp_dot, landed_age, line_counts, moving_tip, next_stage, node_words, on_you_words,
    panel_beads, plural, remark_color, stage_group_words, stage_lamp, stands_still, station_node,
    waiting_words, who_words, your_turn_tip,
};
use crate::api::{Arrival, Flow, FlowBead, FlowDepot, FlowLanding, FlowStage};
use crate::model::{
    self, FlowView, Mode, Model, OverviewFilter, Selected, short_bead, stage_age, you_first,
};
use crate::names;
use crate::select;
use crate::settings;
use crate::theme::{
    Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_SECTION, TYPE_TITLE, veiled,
};

/// Lines' waiting words, worded: the accent run with the quiet run after
/// it, each where any are. A yard from before `Waiting` keeps its one
/// accent line from the remarks of the beads it shows, worded by `old`,
/// which the panel's summary and the board's banner word apart; one that
/// serves the call counts the open asks with the beads to move after
/// them. The panel and the banner draw the same pair, so the two never
/// disagree.
fn lines_waits_words(
    model: &Model,
    old: impl Fn(usize) -> String,
) -> (Option<String>, Option<String>) {
    match model.waiting_too_old() {
        true => {
            let waiting = model.waiting_on_you().len();
            match waiting > 0 {
                true => (Some(old(waiting)), None),
                false => (None, None),
            }
        }
        false => decide_move_words(model.decisions_count(), model.parked_count()),
    }
}

/// How wide the glyph of a [`button_symbol`] is.
const PLUS_GLYPH: f32 = 16.;

/// The list's Depots head, which says under the pointer what a depot is, with
/// `plus`, the way to one more, at its end over the rows' counts.
pub(crate) fn depots_head(plus: Option<Button>, palette: Palette) -> impl IntoElement {
    let head = div()
        .id("depots head")
        .flex_1()
        .min_w_0()
        .child(section_head("Depots", "Depots", String::new(), palette));
    let head = tipped_row(
        head,
        "depots head",
        tip_words("A depot is one project's code, with the flows its work goes through."),
    );
    // The square is higher than the words, and its glyph stands within it: it
    // takes no height of the row, and the glyph ends where the counts do.
    div()
        .flex()
        .items_center()
        .child(head)
        .children(plus.map(|plus| {
            div()
                .flex_none()
                .h(px(0.))
                .mt_2()
                .mr(px(HEAD_INSET - (CONTROL_ROW_H - PLUS_GLYPH) / 2.))
                .flex()
                .items_center()
                .child(plus)
        }))
}

/// What a flow's name says under the pointer: what a flow is, then its type
/// and where it comes from.
fn flow_tip(flow: &Flow) -> Tip {
    let tip = names_id(
        tip_words("A flow is the way a bead goes, stage by stage."),
        names::flow(&flow.name),
        &flow.name,
    );
    match flow_origin_words(flow) {
        about if about.is_empty() => tip,
        about => tip.help(about),
    }
}

/// What the head of the stage `id`, called `shown`, says under the pointer.
fn stage_tip(shown: &str, id: &str) -> Tip {
    let tip = tip_words("A stage is one step of a flow, worked by one group.");
    names_id(tip, shown, id)
}

/// `tip` with the id of what is called `shown`, where that is another word.
pub(crate) fn names_id(tip: Tip, shown: &str, id: &str) -> Tip {
    match names::real(shown, id) {
        Some(real) => tip.rows(vec![real.into()]),
        None => tip,
    }
}

/// What a bead's row says under the pointer: why it stands still, whole, with
/// what the yard says is not met, and the id of the stage the row names
/// (`named`). None where it says neither.
fn bead_tip(
    model: &Model,
    bead: &FlowBead,
    stage: Option<&FlowStage>,
    named: Option<(&FlowStage, &str)>,
) -> Option<Tip> {
    let still = stands_still(model, bead, stage);
    let real = named.and_then(|(stage, shown)| names::real(shown, &stage.stage));
    let tip = match (still, real) {
        (None, None) => return None,
        (None, Some(real)) => tip_words(real),
        (Some(still), real) => {
            let tip = tip_words(super::words::capital(&still.words));
            let tip = tip.rows(real.into_iter().map(Into::into).collect());
            match still.why.is_empty() {
                true => tip,
                false => tip.help(super::words::begun(&still.why)),
            }
        }
    };
    Some(tip)
}

/// The pane where nothing is under way: what would stand here, in the words
/// Lines is read by.
fn nothing_under_way(palette: Palette) -> Div {
    empty_state(
        "lines empty",
        track_glyph_at(40., palette.faint).into_any_element(),
        "Nothing Under Way",
        "Each depot has flows, and each flow has stages. A bead, one piece of work, shows here while it goes from stage to stage.",
        None,
        palette,
    )
}

/// What the empty Lines say in a yard whose depots have no flow, over the
/// Overview (`title` is of all of them) and on the page of one, with the
/// button that makes the first where the window may.
fn no_flow_yet(title: &str, button: Option<Button>, palette: Palette) -> Div {
    empty_state(
        "first line",
        track_glyph_at(40., palette.faint).into_any_element(),
        title,
        "A line is the flow a depot’s beads follow, from stage to stage.",
        button,
        palette,
    )
}

/// The same in a row over beads that travel with no flow: `says` who has
/// none.
fn no_flow_row(says: String, button: Button, palette: Palette) -> Div {
    let at = format!("first line {says}");
    div()
        .debug_selector(|| "first line".to_string())
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .debug_selector(move || at)
                .min_w_0()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(says),
        )
        .child(button)
}

/// What scrolls under a head of Lines. Its rows stand in one child
/// ([`page_rows`]) with their room over them, so that a page scrolled to its
/// first child shows that room too.
fn page_scroll(id: &'static str, handle: &ScrollHandle) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .track_scroll(handle)
        .flex()
        .flex_col()
}

/// The rows of the Overview and of a depot's page, whose cards are as wide as
/// the pane.
fn lines_page() -> Div {
    div().w_full().min_w_0().px_4().py_3().flex().flex_col()
}

/// The rows of such a page.
fn page_rows() -> Div {
    div()
        .flex_none()
        .w_full()
        .px(px(PANE_SIDE))
        .py_4()
        .flex()
        .flex_col()
}

/// What stands where a page was whose thing the yard no longer has.
fn gone(title: &str, sentence: &str, palette: Palette) -> Div {
    empty_state(
        "lines gone",
        track_glyph_at(40., palette.faint).into_any_element(),
        title,
        sentence,
        None,
        palette,
    )
}

/// The crumb a head stands at, in the title's place: it is what ends in an
/// ellipsis where the pane is narrow.
fn crumb_here(selector: String, words: String) -> Stateful<Div> {
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .min_w_0()
        .truncate()
        .text_size(rems(TYPE_TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(words)
}

/// What stands between two crumbs.
fn crumb_mark(palette: Palette) -> Div {
    div()
        .flex_none()
        .text_size(rems(TYPE_BODY))
        .text_color(palette.faint)
        .child("›")
}

/// The width of each of Build's two pickers, in rems: the flow's at the least.
const BUILD_PICKER: f32 = 7.5;

/// How wide Build's flow picker is, in rems, for a flow of `chars`
/// characters: its name whole, since no other words of the pane say it, up to
/// a name past any use.
pub(crate) fn build_flow_wide(chars: usize) -> f32 {
    (words_wide(chars, 16.) / 16. + 3.).clamp(BUILD_PICKER, 2.5 * BUILD_PICKER)
}

/// A flow's value in Build's flow picker: a depot may have two of one name.
fn flow_key(name: &str, flow_type: &str) -> String {
    format!("{flow_type}\0{name}")
}

/// `parts` in one line of a bead's row or card, and after them what it waits
/// for, whose place in the line is told where it is the reader: that part is
/// in the accent.
fn waits_joined(
    mut parts: Vec<String>,
    waits: Option<(&str, bool)>,
) -> (String, Option<std::ops::Range<usize>>) {
    let Some((words, you)) = waits else {
        return (parts.join(" · "), None);
    };
    parts.push(words.to_string());
    let line = parts.join(" · ");
    let from = line.len() - words.len();
    let at = you.then_some(from..line.len());
    (line, at)
}

/// That line as it is drawn, found in tests by `key`.
fn waits_text(
    key: &str,
    (line, you): (String, Option<std::ops::Range<usize>>),
    palette: Palette,
) -> AnyElement {
    match you {
        Some(at) => text_measured_in(key, line, at, palette.text_accent),
        None => text_measured(key, line),
    }
}

/// The mark of what waits in a backlog: a ring.
fn backlog_mark(palette: Palette) -> Div {
    status_mark(MarkShape::Ring, palette.disabled, palette)
}

/// A press inside a board's column: its words stay in line with the head's.
fn column_press(id: String, palette: Palette) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .mx(px(-6.))
        .px(px(6.))
        .py_1()
        .rounded(px(RADIUS_CONTROL))
        .hover(|style| style.bg(palette.under_pointer(false)))
        .active(|style| style.bg(palette.open))
}

/// A stage's column on a flow's board with its head: its name with its lamp,
/// its group's words under it, or the buffer stop at the end of the flow, and
/// the track as the head's rule. The heads are as high as each other, their
/// words at the foot, so that the rules stand level across the columns.
fn column_head(flow: &Flow, stage: &FlowStage, lamp: &'static str, palette: Palette) -> Div {
    let at = format!("column {} {}", flow.name, stage.stage);
    let shown = names::stage(&flow.stages, &stage.stage);
    let of = |part: &str| {
        let at = format!("{at} {part}");
        move || at.clone()
    };
    let name = div()
        .id(SharedString::from(format!("{at} name")))
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .children(lamp_dot(lamp, format!("{at} lamp"), palette))
        .child(
            div()
                .debug_selector(of("head"))
                .truncate()
                .text_size(rems(TYPE_SECTION))
                .font_weight(FontWeight::SEMIBOLD)
                .child(shown.clone()),
        );
    let words = div().text_size(rems(TYPE_META)).text_color(palette.faint);
    let words = match stage.terminal {
        true => words
            .flex()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child("the end of the flow")
            .child(buffer_stop(format!("{at} stop"), palette)),
        false => words
            .debug_selector(of("group"))
            .child(stage_group_words(stage)),
    };
    grown(LINE_COLUMN)
        .debug_selector({
            let at = at.clone();
            move || at.clone()
        })
        .flex_none()
        .px_2()
        .flex()
        .flex_col()
        .child(
            div().pb_1().child(
                div()
                    .min_h(rems(LINE_HEAD))
                    .flex()
                    .flex_col()
                    .justify_end()
                    .child(tipped_row(
                        name,
                        &format!("{at} name"),
                        stage_tip(&shown, &stage.stage),
                    ))
                    .child(words),
            ),
        )
        .child(column_rule(lamp, stage.human, palette).debug_selector(of("rule")))
}

/// A row of the arrivals board on one line, in pixels at the least.
const BOARD_ROW: f32 = 36.;
/// The room Screen takes after a status, its gap with it, in pixels at the
/// usual text size.
const BOARD_SCREEN: f32 = 60.;

/// Where the guide beside an open depot's flows stands on their ground, in
/// pixels: under the middle of the depot's lamp.
const GUIDE: f32 = ROW_SIDE + ROW_LAMP / 2.;
/// The room between the guide's line and a flow row's fill.
const GUIDE_GAP: f32 = 3.;
/// What a flow's row keeps inside its fill, so that its words start as far in
/// as every sub-row's of a list ([`SUB_ROW_INDENT`]).
const FLOW_ROW_PAD: f32 = SUB_ROW_INDENT - GUIDE - 1. - GUIDE_GAP;

/// The status menu's first row, which brings every line back.
const ALL_STATUSES: &str = "All Statuses";

/// The least a depot's page keeps beside its settings, in pixels at the usual
/// text size.
const DEPOT_BESIDE: f32 = 360.;

/// The status menu's width in the head, in rems.
const FILTER_WIDE: f32 = 12.;

const FILTERS: [OverviewFilter; 4] = [
    OverviewFilter::Moving,
    OverviewFilter::YourTurn,
    OverviewFilter::Held,
    OverviewFilter::Late,
];

/// What a depot is, by the kind the yard serves: a repository or a plain
/// folder. A flow's source is another matter.
pub(super) fn depot_kind(depot: &FlowDepot) -> Option<(IconName, &'static str)> {
    match depot.kind.as_str() {
        "git" => Some((IconName::GitBranch, "Git repository")),
        "dir" => Some((IconName::Folder, "Directory")),
        _ => None,
    }
}

/// The open depot's line under its name and its row's tooltip say the same:
/// what it is, how many lines it has and how many beads are in transit.
pub(super) fn depot_summary(depot: &FlowDepot) -> (Option<IconName>, String) {
    let lines = plural(depot.flows.len(), "", "line", "lines");
    let counts = format!("{lines} · {} in transit", depot.travelling);
    match depot_kind(depot) {
        Some((icon, kind)) => (Some(icon), format!("{kind} · {counts}")),
        None => (None, counts),
    }
}

/// The head of rows that fold in Lines' column: its chevron before its
/// words, and how many rows it holds at the right.
fn folded_head(
    id: &'static str,
    code: &'static str,
    title: &'static str,
    count: usize,
    open: bool,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .px(px(HEAD_INSET))
        .pt_3()
        .pb_1()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.faint)
        .hover(|style| style.text_color(palette.text))
        .child(div().flex_none().child(fold_chevron(open, palette.faint)))
        .child(
            div()
                .debug_selector(move || format!("section {code}"))
                .flex_1()
                .min_w_0()
                .truncate()
                .child(title),
        )
        .child(
            div()
                .debug_selector(move || format!("section {code} count"))
                .flex_none()
                .font_weight(FontWeight::NORMAL)
                .child(count.to_string()),
        )
}

/// What one row of Lines' column holds, in the shape every list's row has:
/// the lamp's room at its left (a mark where it has a state), its name at
/// the label size, and a count or a few words quiet at its right.
fn lines_row(
    lamp: Option<AnyElement>,
    name: String,
    right: String,
    palette: Palette,
) -> [AnyElement; 2] {
    [
        div()
            .flex_none()
            .w(px(ROW_LAMP + ROW_LAMP_GAP))
            .h(select::line_of(TYPE_LABEL))
            .flex()
            .items_center()
            .children(lamp)
            .into_any_element(),
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_LABEL))
                    .child(name),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(right),
            )
            .into_any_element(),
    ]
}

impl Footplate {
    pub(crate) fn toggle_quiet(&mut self, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.toggle_quiet();
            Vec::new()
        });
    }

    /// The arrivals head's toggle sets which view stands: the
    /// departures board where true, the panel where false.
    pub(crate) fn set_departures(&mut self, departures: bool, cx: &mut Context<Self>) {
        // The two are one row and one scroll: each starts at its top.
        if (self.model.as_ref()).is_some_and(|m| m.departures() != departures) {
            self.decision.set_offset(gpui::point(px(0.), px(0.)));
        }
        self.change(cx, |m| {
            m.set_departures(departures);
            Vec::new()
        });
    }

    /// The status menu picks what the Overview keeps; `None` brings every
    /// line back. Another filter starts at its first line.
    pub(crate) fn set_overview_filter(
        &mut self,
        filter: Option<OverviewFilter>,
        cx: &mut Context<Self>,
    ) {
        self.decision.set_offset(gpui::point(px(0.), px(0.)));
        self.change(cx, |m| {
            m.set_overview_filter(filter);
            Vec::new()
        });
    }

    /// The flow list's group head sets whether the stage's rows stand under
    /// it.
    pub(crate) fn toggle_stage_fold(
        &mut self,
        depot: &str,
        name: &str,
        flow_type: &str,
        stage: &str,
        cx: &mut Context<Self>,
    ) {
        let (depot, name, flow_type, stage) = (
            depot.to_string(),
            name.to_string(),
            flow_type.to_string(),
            stage.to_string(),
        );
        self.change(cx, |m| {
            m.toggle_stage_fold(&depot, &name, &flow_type, &stage);
            Vec::new()
        });
    }

    /// The timetable's list: under Depots every depot at once and the board
    /// of arrivals, then the depots with beads under way, the open one with
    /// its lines under it, No Flow while beads travel with none, and the
    /// depots with none under way folded under Quiet Depots.
    pub(crate) fn list_timetable(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut body = self
            .list_body()
            .children((self.several_yards()).then(|| self.all_yards_tree_row(model, palette, cx)))
            .child(depots_head(self.depots_plus(cx), palette))
            .child(self.arrivals_tree_row(model, palette, cx))
            .child(self.eta_tree_row(model, palette, cx));
        for depot in (model.depots().iter()).filter(|depot| depot.travelling > 0) {
            body = body.child(self.depot_group(model, depot, false, palette, cx));
        }
        if !model.unassigned().is_empty() {
            body = body.child(self.no_flow_tree_row(model, palette, cx));
        }
        let quiet = model.quiet_rows();
        if !quiet.is_empty() {
            let open = model.quiet_expanded();
            body = body.child(
                folded_head(
                    "quiet",
                    "Quiet depots",
                    "Quiet Depots",
                    quiet.len(),
                    open,
                    palette,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_quiet(cx))),
            );
            for row in quiet.iter().filter(|_| open) {
                if let Some(depot) = model.depot(&row.name) {
                    body = body.child(self.depot_group(model, depot, true, palette, cx));
                }
            }
        }
        self.column(
            super::ui::scrolls(body, &self.rows),
            palette,
            top,
            window,
            cx,
        )
    }

    /// Whether the depot's own row is the chosen one: its page is open, or a
    /// bead opened from it. While one of its flows is, the flow's row is
    /// filled and the depot's is not.
    fn depot_chosen(model: &Model, depot: &str) -> bool {
        let back = Selected::Line(depot.to_string());
        model.selected() == Some(&back)
            || matches!(model.selected(), Some(Selected::Bead(_))) && model.bead_back() == back
    }

    /// A depot's row, and where the depot is open its flows under it, the two
    /// on one ground a step off the column's, which ends where the flows do.
    /// It is inset as a row is and starts at the row's top, so that the row
    /// stands where it stood shut. A row on it is transparent at rest, so the
    /// pointer's fill stands on this ground as it does on the column's.
    pub(super) fn depot_group(
        &self,
        model: &Model,
        depot: &FlowDepot,
        quiet: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let row = match quiet {
            true => self.quiet_tree_row(model, depot, palette, cx),
            false => self.depot_tree_row(model, depot, palette, cx),
        };
        if !model.depot_expanded(&depot.name) || depot.flows.is_empty() {
            return row;
        }
        let id = format!("recess {}", depot.name);
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .mx(px(LIST_INSET))
            .my(px(1.))
            // With the last row's own margin, 4 px of ground under it.
            .pb(px(3.))
            .rounded(px(RADIUS_CONTROL))
            .bg(palette.ground)
            .flex()
            .flex_col()
            .child(row.mx_0().mt_0())
            .child(self.open_depot_flows(model, depot, palette, cx))
    }

    /// One tree row's shell: the list row's shape — the open row filled,
    /// a row under the pointer told by a fainter fill — opening `to`.
    fn tree_row(
        &self,
        id: String,
        to: Selected,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        row_shell(id, open, palette)
            .items_start()
            .gap_0()
            .children(self.row_in_view(open, false))
            .on_click(
                cx.listener(move |this, _, window, cx| this.row_pressed(to.clone(), window, cx)),
            )
    }

    /// A flow's name, disambiguated where its depot serves that name
    /// for more than one type. An empty type is the depot's own flow. It is
    /// the id, for selectors and where a line is edited.
    pub(super) fn flow_label(depot: &FlowDepot, flow: &Flow) -> String {
        Self::flow_called(depot, flow, &flow.name)
    }

    /// That label as it is read, by the flow's name of [`names::flow`].
    pub(super) fn flow_shown(depot: &FlowDepot, flow: &Flow) -> String {
        Self::flow_called(depot, flow, names::flow(&flow.name))
    }

    fn flow_called(depot: &FlowDepot, flow: &Flow, name: &str) -> String {
        let same_name = depot
            .flows
            .iter()
            .filter(|other| other.name == flow.name)
            .count()
            > 1;
        if !same_name {
            return name.to_string();
        }
        let kind = match flow.flow_type.is_empty() {
            true => "depot flow".to_string(),
            false => format!("type {}", flow.flow_type),
        };
        format!("{name} · {kind}")
    }

    /// A flow's element id includes its type: a depot can serve two
    /// flows with the same name.
    fn flow_element_id(kind: &str, depot: &FlowDepot, flow: &Flow) -> SharedString {
        SharedString::from(format!(
            "{kind} {:?} {:?} {:?}",
            depot.name, flow.name, flow.flow_type
        ))
    }

    /// The All Yards row of the list: the beads under way in every yard, with
    /// how many there are in the ones that were read.
    pub(crate) fn all_yards_tree_row(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let yards = self.settings.yards.iter();
        let count: usize = (yards.filter_map(|yard| self.yard_beads(yard).ok()))
            .map(|model| model.travelling())
            .sum();
        let row = self
            .tree_row(
                "row all yards".to_string(),
                Selected::AllYards,
                model.all_yards_chosen(),
                palette,
                cx,
            )
            .children(lines_row(
                None,
                ALL_YARDS.to_string(),
                count.to_string(),
                palette,
            ));
        tipped_row(row, "row all yards", tip_words(Self::ALL_YARDS_TIP))
    }

    /// The All Depots row of the list: every depot's lines as tracks, with how
    /// many beads are in transit in the yard. It stands open for a bead opened
    /// from it too, which has no row of its own. (Its selector stays
    /// `row arrivals`, the selection it opens.)
    pub(crate) fn arrivals_tree_row(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let row = self
            .tree_row(
                "row arrivals".to_string(),
                Selected::Arrivals,
                model.arrivals_row().selected && !model.departures(),
                palette,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.set_departures(false, cx)))
            .children(lines_row(
                None,
                ALL_DEPOTS.to_string(),
                model.travelling().to_string(),
                palette,
            ));
        tipped_row(row, "row arrivals", tip_words(Self::ARRIVALS_TIP))
    }

    /// The Arrivals row of the list: the beads under way by when each is
    /// expected, the board the Overview's selection shows with its flag set.
    pub(crate) fn eta_tree_row(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let row = self
            .tree_row(
                "row arrivals board".to_string(),
                Selected::Arrivals,
                model.arrivals_row().selected && model.departures(),
                palette,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.set_departures(true, cx)))
            .children(lines_row(
                None,
                "Arrivals".to_string(),
                String::new(),
                palette,
            ));
        tipped_row(row, "row arrivals board", tip_words(Self::ETA_TIP))
    }

    /// One depot's tree row: its lamp, its name, and at the right how many
    /// beads are in transit, whatever they wait for. The lamp and the tooltip
    /// say how they stand. It opens the depot's page.
    fn depot_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let on_you_beads = model.on_you_beads();
        let state = depot_lamp(depot, &on_you_beads, model.me(), model.waiting_too_old());
        let (_, mut about) = depot_summary(depot);
        if state == "fault" {
            about.push_str(" · Failed or stalled work");
        }
        let on_you = model.depot_on_you(&depot.name);
        if on_you > 0 {
            about.push_str(&format!(" · {}", on_you_words(on_you)));
        }
        let lamp = lamp_dot(state, format!("row lamp {}", depot.name), palette);
        let selector = format!("row {}", depot.name);
        let row = self
            .tree_row(
                selector.clone(),
                Selected::Line(depot.name.clone()),
                Self::depot_chosen(model, &depot.name),
                palette,
                cx,
            )
            .children(lines_row(
                lamp.map(IntoElement::into_any_element),
                depot.name.clone(),
                depot.travelling.to_string(),
                palette,
            ));
        tipped_row(row, &selector, tip_words(about))
    }

    /// The No flow row: the beads that travel with no flow, with how
    /// many at its right.
    pub(crate) fn no_flow_tree_row(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let selector = "row No flow".to_string();
        let row = self
            .tree_row(
                selector.clone(),
                Selected::NoLine,
                model.no_line_row().is_some_and(|row| row.selected),
                palette,
                cx,
            )
            .children(lines_row(
                None,
                model::NO_FLOW.to_string(),
                model.unassigned().len().to_string(),
                palette,
            ));
        tipped_row(
            row,
            &selector,
            tip_words("Beads that are under way with no stages to pass."),
        )
    }

    /// The flows of the depot that stands open, each a row under its own: the
    /// moving ones first, then the quiet ones with a backlog, and the ones
    /// with no bead at all under a fold of their own, beside a guide that
    /// starts under the depot's lamp and ends with them.
    fn open_depot_flows(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (flows, folded) = model.tree_flows(depot);
        let id = format!("guide {}", depot.name);
        let mut group = div()
            .debug_selector(move || id.clone())
            .ml(px(GUIDE))
            .border_l_1()
            .border_color(palette.strong)
            .flex_none()
            .flex()
            .flex_col();
        for flow in flows {
            group = group.child(self.flow_tree_row(model, depot, flow, palette, cx));
        }
        if folded.is_empty() {
            return group;
        }
        let open = model.quiet_flows_open(&depot.name);
        group = group.child(self.quiet_flows_row(&depot.name, folded.len(), open, palette, cx));
        if open {
            for flow in folded {
                group = group.child(self.flow_tree_row(model, depot, flow, palette, cx));
            }
        }
        group
    }

    /// The fold of a depot's lines with no bead: a flow row's columns, its
    /// chevron in the lamp's, and how many there are at the right. A press
    /// opens no line.
    fn quiet_flows_row(
        &self,
        depot: &str,
        count: usize,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let depot = depot.to_string();
        row_shell(format!("quiet lines {depot}"), false, palette)
            .ml(px(GUIDE_GAP))
            .mr_0()
            .pl(px(FLOW_ROW_PAD - ROW_LAMP - ROW_LAMP_GAP))
            .gap_0()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change(cx, |m| {
                    m.toggle_quiet_flows(&depot);
                    Vec::new()
                })
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(ROW_LAMP + ROW_LAMP_GAP))
                    .child(fold_chevron(open, palette.faint)),
            )
            .child(div().flex_1().child("Quiet Lines"))
            .child(div().ml_2().flex_none().child(count.to_string()))
    }

    /// One line's row under its open depot's: its name, and at the right how
    /// many beads are in transit on it, or a quiet line's backlog. It opens
    /// the line, and stands open while the line or a bead opened from it does.
    fn flow_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        flow: &Flow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = Self::flow_label(depot, flow);
        let travelling = Model::flow_travelling(flow);
        let quiet = travelling == 0;
        let right = match (quiet, model::backlog_count(flow)) {
            (true, 0) => String::new(),
            (true, backlog) => backlog_words(backlog),
            _ => travelling.to_string(),
        };
        let back = Model::flow_row(depot, flow);
        let open = model.shown_row().as_ref() == Some(&back);
        let selector = format!("flow row {} {label}", depot.name);
        let row = self
            .tree_row(selector.clone(), back, open, palette, cx)
            .ml(px(GUIDE_GAP))
            .mr_0()
            .pl(px(FLOW_ROW_PAD))
            .when(quiet && !open, |el| el.text_color(palette.faint))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_LABEL))
                    .child(Self::flow_shown(depot, flow)),
            )
            .child(
                div()
                    .ml_2()
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(right),
            );
        tipped_row(row, &selector, flow_tip(flow))
    }

    /// One quiet depot's tree row under the Quiet Depots head: its name
    /// with its backlog where any waits. It opens the depot's page.
    fn quiet_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let right = match Model::depot_backlog(depot) {
            0 => String::new(),
            backlog => backlog_words(backlog),
        };
        let selector = format!("row {}", depot.name);
        let row = self
            .tree_row(
                selector.clone(),
                Selected::Line(depot.name.clone()),
                Self::depot_chosen(model, &depot.name),
                palette,
                cx,
            )
            .children(lines_row(None, depot.name.clone(), right, palette));
        tipped_row(row, &selector, tip_words(depot_summary(depot).1))
    }

    /// One row of the arrivals board: when the bead is expected, its title
    /// with its short id quiet after it, the stage it stands at, its flow's
    /// depot, and how it stands last, in its tone. The rows stand in the
    /// served order. With `columns` it is one line, each cell as wide as the
    /// column's longest words; with none the title stands over the others.
    /// The status is never cut: it wraps past its column. A press opens the
    /// bead. A worked row says under the pointer which session works it, from
    /// the bead's flows row, which is where the yard says so, and where the
    /// window is the operator's it carries Screen, which opens that session's
    /// screen over the window instead of the bead.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn arrival_row(
        &self,
        model: &Model,
        row: &Arrival,
        first: bool,
        columns: Option<BoardColumns>,
        more: f32,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bead = row.bead.clone();
        let sel = Selected::Bead(row.bead.clone());
        let remark = you_first(&row.remark, model.me());
        let color = remark_color(&row.remark, &row.tone, &row.held_by, model.me(), palette);
        let tip = model
            .flow_bead(&row.bead)
            .and_then(|(found, _)| who_words(model, found).map(|(tip, _)| tip));
        // One cell, named for the tests by the part of the row it is.
        let cell = |part: &str, words: String| {
            let selector = format!("arrival {part} {bead}");
            div()
                .debug_selector(move || selector.clone())
                .flex_none()
                .whitespace_nowrap()
                .child(words)
        };
        let expected = cell("expected", row.expected.clone())
            .text_size(rems(TYPE_CODE))
            .text_color(match row.expected.as_str() {
                "—" => palette.faint,
                _ => palette.text,
            })
            .when_some(mono.clone(), |el, mono| el.font_family(mono));
        let title = div()
            .debug_selector({
                let bead = bead.clone();
                move || format!("arrival bead {bead}")
            })
            .flex_1()
            .min_w_0()
            .flex()
            .flex_row()
            .items_baseline()
            .gap_1p5()
            .child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .debug_selector({
                        let bead = bead.clone();
                        move || format!("arrival title {bead}")
                    })
                    .child(row.title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.faint)
                    .when_some(mono, |el, mono| el.font_family(mono))
                    .child(short_bead(&row.bead)),
            );
        let stage = cell("platform", model.stage_shown(&row.bead, &row.platform));
        let line = cell(
            "line",
            match row.line.is_empty() {
                true => "no flow".to_string(),
                false => row.line.clone(),
            },
        );
        let status = div()
            .text_color(color)
            .when(!remark.is_empty(), |el| {
                el.debug_selector({
                    let bead = bead.clone();
                    move || format!("arrival remark {bead}")
                })
            })
            .child(remark);
        let screen = model
            .screen_for_bead(&row.bead)
            .map(|session| screen_control(session, format!("arrival screen {bead}"), palette, cx));
        let id = format!("arrival {bead}");
        let el = group_row(id.clone(), first, palette)
            .text_size(rems(TYPE_BODY))
            .hover(|style| style.bg(palette.under_pointer(false)))
            .active(|style| style.bg(palette.open))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .map(|el| match tip {
                Some(tip) => tipped_row(el, &id, tip_words(tip)),
                None => el,
            });
        match columns {
            Some(columns) => el
                .min_h(px(BOARD_ROW))
                .child(expected.w(px(columns.expected)))
                .child(title)
                .child(stage.w(px(columns.stage)))
                .child(line.w(px(columns.line)))
                .child(status.flex_none().w(px(columns.status)).text_right())
                .when(more > 0., |el| {
                    el.child(
                        div()
                            .flex_none()
                            .w(px(more))
                            .ml(px(-12.))
                            .flex()
                            .justify_end()
                            .children(screen),
                    )
                }),
            None => el
                .items_baseline()
                // Where the yard expects none of them, no room is kept.
                .when(
                    (model.arrival_rows().iter())
                        .any(|row| !matches!(row.expected.as_str(), "" | "—")),
                    |el| el.child(expected.min_w(rems(3.5))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap_2()
                                .child(title)
                                .children(screen),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_baseline()
                                .gap_x_3()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap_x_1()
                                        .child(stage)
                                        .child("\u{b7}")
                                        .child(line),
                                )
                                // On the words' line where it fits there, else
                                // under them, and at the row's end in either.
                                .child(status.flex_none().max_w_full().ml_auto().text_right()),
                        ),
                ),
        }
    }

    /// What the Overview's row says under the pointer.
    pub(crate) const ARRIVALS_TIP: &str = "Lines across all depots.";

    /// What the Arrivals row says under the pointer.
    pub(crate) const ETA_TIP: &str = "The beads under way, by when each is expected.";

    /// What the All Yards row says under the pointer.
    pub(crate) const ALL_YARDS_TIP: &str = "The beads under way in all your yards.";

    /// What the window holds of the yard's beads, or why it has none to show.
    pub(super) fn yard_beads(&self, yard: &settings::Yard) -> Result<&Model, String> {
        if let Some(why) = self.unreached.get(&yard.name) {
            return Err(format!("Not reached: {why}"));
        }
        let model = (self.model_of(&yard.name)).ok_or("Not read yet")?;
        match (model.flows_too_old(), model.flows_refused()) {
            (true, _) => Err(model::LINES_TOO_OLD.to_string()),
            (false, Some(why)) => Err(super::words::begun(why)),
            _ => Ok(model),
        }
    }

    /// All Yards: under the name of each yard, in the settings' order, its
    /// beads under way that the picked status keeps, or in one line why there
    /// are none. A press on a bead opens it in its own yard, and what else can
    /// be done with it is its menu's (`triage.rs`).
    pub(crate) fn talk_all_yards(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut head = pane_head("all yards", ALL_YARDS, palette)
            .side(LINES_SIDE)
            .tip(tip_words(Self::ALL_YARDS_TIP));
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
        }
        if let Some(picked) = self.lines_filter() {
            head = head.after(picked);
        }
        let mut page = lines_page().gap_4();
        let mut kept = false;
        for yard in &self.settings.yards {
            // A yard with nothing the status keeps has no group; one whose
            // beads can't be read still says so.
            let beads = self
                .yard_beads(yard)
                .map(|model| self.all_yards_kept(model));
            kept |= beads.as_ref().is_ok_and(|beads| !beads.is_empty());
            if self.triage.filter.is_none() || !beads.is_ok_and(|beads| beads.is_empty()) {
                page = page.child(self.yard_group(yard, palette, cx));
            }
        }
        if let Some(filter) = self.triage.filter.filter(|_| !kept) {
            page = page.child(
                div()
                    .debug_selector(|| "all yards filtered empty".to_string())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(format!("No beads {}.", filter.words())),
            );
        }
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(head)
            .children(self.lead_status(palette, cx))
            .child(
                page_scroll("all yards", &self.decision)
                    .debug_selector(|| "all yards page".to_string())
                    .child(page),
            )
    }

    /// One yard of All Yards: its mark and its name with what waits there, as
    /// its row of the switcher has them, over its beads.
    fn yard_group(&self, yard: &settings::Yard, p: Palette, cx: &mut Context<Self>) -> Div {
        let name = yard.name.clone();
        let read = self.yard_beads(yard);
        let waits = (read.as_ref().ok().map(|model| Counts::of(model)))
            .filter(|counts| counts.waiting() > 0)
            .map(|counts| {
                let (number, words) = counts.switcher();
                let id = format!("all yards count {name}");
                let count = div()
                    .id(SharedString::from(id.clone()))
                    .flex_none()
                    .text_color(p.text_accent)
                    .child(text_measured(&id, number));
                tipped_row(count, &id, tip_words(words))
            });
        let head = div()
            .debug_selector({
                let name = name.clone();
                move || format!("all yards head {name}")
            })
            .px_2()
            .py_1()
            .flex()
            .items_center()
            .gap_2()
            .child(yard_mark(&name, p))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(yard.title()),
            )
            .children(waits);
        let group = div().flex_none().w_full().flex().flex_col().child(head);
        let beads = read.map(|model| (model, self.all_yards_kept(model)));
        let (model, beads) = match beads {
            Ok((model, beads)) if !beads.is_empty() => (model, beads),
            none => {
                let words = none
                    .err()
                    .unwrap_or_else(|| "Nothing in transit".to_string());
                let id = format!("all yards line {name}");
                return group.child(
                    div()
                        .debug_selector({
                            let id = id.clone();
                            move || id.clone()
                        })
                        // Under the name, past the yard's mark.
                        .pl(px(ROW_LAMP + 16.))
                        .pr_2()
                        .pb_1()
                        .text_size(rems(TYPE_META))
                        .text_color(p.faint)
                        .child(text_measured(&id, words)),
                );
            }
        };
        let (asked, now) = (model.on_you_beads(), self.dashboard.now().to_utc());
        group.children(beads.into_iter().map(|(bead, stage)| {
            let (to, id) = (name.clone(), bead.bead.clone());
            let selector = format!("all yards bead {name} {id}");
            let said = self.asked_words(&name, bead, stage);
            let row = Self::bead_row(
                selector,
                model,
                stage,
                bead,
                &asked,
                &now,
                Some((yard, said)),
                p,
                cx,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_in_yard(&to, Some(id.clone()), window, cx)
            }));
            self.triage_row(row, &name, &bead.bead, p, cx)
        }))
    }

    /// The arrivals pane: the panel of tracks, or the arrivals board where
    /// that row of the list is the open one. The head carries the panel's
    /// filters where the panel stands. The form of the yard's first line stands
    /// in the panel's place.
    pub(crate) fn talk_arrivals(
        &self,
        model: &Model,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rem = f32::from(window.rem_size());
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let head = self.arrivals_head(model, pane_width, window, palette, cx);
        let body = match (self.new_line_form(), model.departures()) {
            (Some(form), _) => page_scroll("first line form", &self.decision)
                .child(self.build_new_line_block(model, form, pane_width, palette, cx))
                .into_any_element(),
            (None, true) => self
                .departures_board(model, pane_width, rem, palette, cx)
                .into_any_element(),
            (None, false) => self
                .panel(model, pane_width, window, palette, cx)
                .into_any_element(),
        };
        pane.child(head)
            .children(self.lead_status(palette, cx))
            .child(body)
    }

    /// The arrivals pane's head: its title, over the panel the status menu and
    /// the plain totals, which stand in a second row where the first has no
    /// room for them.
    pub(crate) fn arrivals_head(
        &self,
        model: &Model,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // The view names itself: the tracks of every depot, or the board of
        // when each bead is expected.
        let (title, tip) = match model.departures() {
            false => ("Lines", Self::ARRIVALS_TIP),
            true => ("Arrivals", Self::ETA_TIP),
        };
        let mut head = pane_head("arrivals", title, palette)
            .side(LINES_SIDE)
            .tip(tip_words(tip));
        let yard = self.yard_lead(palette, cx);
        let led = yard.is_some();
        if let Some(yard) = yard {
            head = head.lead(yard);
        }
        // The form of a new line has the panel's place, and nothing to filter.
        if model.departures() || self.new_line_form().is_some() {
            return head;
        }
        let rem = f32::from(window.rem_size());
        let picked = self.lines_filter();
        let stats = Self::stats_said(model);
        let wide: f32 = stats
            .iter()
            .map(|(_, words, _)| {
                super::home::text_width(window, words, TYPE_META, FontWeight::NORMAL) + rem * 1.5
            })
            .sum();
        // The title, the menu and the yard's button beside them.
        let beside = rem * (6. + FILTER_WIDE + if led { 14. } else { 0. });
        let totals = Self::panel_stats(stats, palette);
        if let Some(picked) = picked {
            head = head.after(picked);
        }
        match wide + beside <= pane_width {
            true => head.trail(totals),
            false => head.second(totals),
        }
    }

    /// The menu of the statuses, where it has something to pick.
    fn lines_filter(&self) -> Option<Div> {
        self.lines_picker.as_ref().map(|picker| {
            div()
                .debug_selector(|| "lines filter".to_string())
                .flex_none()
                .w(rems(FILTER_WIDE))
                .child(kit_select(picker).placeholder(ALL_STATUSES))
        })
    }

    /// Brings the status menu in step with the Overview, or with All Yards,
    /// which has a pick of its own and counts the beads of every yard. Its counts are beads,
    /// even where several stand on one line, and the picked status stays in it
    /// though none is left with it, so that a filter is never on unseen.
    pub(super) fn sync_lines_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.all_yards_shown();
        let Some(model) = self.model.as_ref().filter(|model| {
            all || !self.home_open
                && !self.sheet_open()
                && self.new_line_form().is_none()
                && !model.departures()
                && model.selected() == Some(&Selected::Arrivals)
        }) else {
            self.lines_picker = None;
            return;
        };
        let (stats, picked) = match all {
            true => (self.all_yards_stats(), self.triage.filter),
            false => (model.overview_stats(), model.overview_filter()),
        };
        let mut items = vec![
            Choice::new(ALL_STATUSES, ALL_STATUSES, "option all")
                .note(stats.in_transit.to_string()),
        ];
        for filter in FILTERS {
            let count = match filter {
                OverviewFilter::Moving => stats.moving,
                OverviewFilter::YourTurn => stats.your_turn,
                OverviewFilter::Held => stats.held,
                OverviewFilter::Late => stats.late,
            };
            if count > 0 || picked == Some(filter) {
                items.push(
                    Choice::new(
                        filter.label(),
                        filter.label(),
                        format!("option {}", filter.label()),
                    )
                    .note(count.to_string()),
                );
            }
        }
        if items.len() == 1 {
            self.lines_picker = None;
            return;
        }
        let make = |searchable, window: &mut Window, cx: &mut Context<Self>| {
            Picker::new(
                searchable,
                |this, value, window, cx| {
                    window.focus(&this.focus, cx);
                    let filter = FILTERS.into_iter().find(|f| f.label() == value);
                    match this.all_yards_shown() {
                        true => {
                            this.decision.set_offset(gpui::point(px(0.), px(0.)));
                            this.triage.filter = filter;
                            cx.notify();
                        }
                        false => this.set_overview_filter(filter, cx),
                    }
                },
                window,
                cx,
            )
        };
        let mut picker = self
            .lines_picker
            .take()
            .unwrap_or_else(|| make(false, window, cx));
        picker.sync(
            items,
            picked.map_or(ALL_STATUSES, OverviewFilter::label),
            make,
            window,
            cx,
        );
        self.lines_picker = Some(picker);
    }

    /// The Overview's totals, each with its words and what it says under the
    /// pointer: those with none are not there, but how many are in transit is.
    fn stats_said(model: &Model) -> Vec<(&'static str, String, Option<String>)> {
        let stats = model.overview_stats();
        [
            ("stat transit", stats.in_transit, "in transit", None),
            (
                "stat moving",
                stats.moving,
                OverviewFilter::Moving.words(),
                moving_tip(stats.moving, &model.working_split()),
            ),
            (
                "stat turn",
                stats.your_turn,
                OverviewFilter::YourTurn.words(),
                your_turn_tip(model.waiting_too_old(), stats.to_decide, stats.to_move),
            ),
            ("stat held", stats.held, OverviewFilter::Held.words(), None),
            ("stat late", stats.late, OverviewFilter::Late.words(), None),
        ]
        .into_iter()
        .filter(|(id, count, _, _)| *count > 0 || *id == "stat transit")
        .map(|(id, count, words, tip)| (id, format!("{count} {words}"), tip))
        .collect()
    }

    /// The totals in one quiet line, the reader's own in the accent.
    fn panel_stats(
        stats: Vec<(&'static str, String, Option<String>)>,
        palette: Palette,
    ) -> impl IntoElement + use<> {
        let mut row = div()
            .debug_selector(|| "panel stats".to_string())
            .flex()
            .items_center()
            .flex_wrap()
            .gap_x_2()
            .min_w_0()
            .max_w_full()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint);
        for (at, (id, words, tip)) in stats.into_iter().enumerate() {
            let said = div()
                .id(id)
                .debug_selector(move || id.to_string())
                .when(id == "stat turn", |el| el.text_color(palette.text_accent))
                .child(words);
            row = row.child(
                div()
                    .flex_none()
                    .flex()
                    .gap_2()
                    .items_center()
                    .when(at > 0, |el| el.child("·"))
                    .child(match tip {
                        Some(tip) => tipped_row(said, id, tip_words(tip)),
                        None => said,
                    }),
            );
        }
        row
    }

    /// The arrivals board: the served rows in the served order under their
    /// column heads, with the waits over them and how many of the beads they
    /// are under them. It scrolls down alone: the bead's title gives way, and
    /// where that is not enough each row is two lines.
    pub(crate) fn departures_board(
        &self,
        model: &Model,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mono = select::mono(cx);
        let page = page_scroll("arrivals", &self.decision);
        let mut list = page_rows().gap_3();
        let (accent, quiet) = lines_waits_words(model, waits_head);
        let waits = accent.is_some() || quiet.is_some();
        if waits {
            list = list.child(self.waits_banner(accent, quiet, palette, cx));
        }
        let rows = model.arrival_rows();
        if rows.is_empty() {
            // What waits for the reader is said though nothing is under way.
            let page = page.when(waits, |el| el.child(list));
            return match model.arrivals_too_old() {
                true => page.child(lines_too_old(palette)),
                false => page.child(nothing_under_way(palette)),
            };
        }
        // Each column is as wide as its longest words, or its head's.
        let longest = |head: &str, of: &dyn Fn(&Arrival) -> usize| {
            rows.iter()
                .map(of)
                .max()
                .unwrap_or(0)
                .max(head.chars().count())
        };
        let columns = [
            longest("Expected", &|row| row.expected.chars().count()),
            longest("Stage", &|row| {
                (model.stage_shown(&row.bead, &row.platform))
                    .chars()
                    .count()
            }),
            longest("Depot", &|row| match row.line.is_empty() {
                true => "no flow".len(),
                false => row.line.chars().count(),
            }),
            longest("Status", &|row| row.remark.chars().count()),
        ];
        let screens = rows
            .iter()
            .any(|row| model.screen_for_bead(&row.bead).is_some());
        let more = match screens {
            true => BOARD_SCREEN * rem / 16.,
            false => 0.,
        };
        let columns = board_columns(pane_width, rem, columns, more);
        let mut table = group("arrivals table", palette)
            .flex_none()
            .children(columns.map(|columns| self.departures_head(columns, more, palette)));
        for (at, row) in rows.iter().enumerate() {
            table = table.child(self.arrival_row(
                model,
                row,
                at == 0,
                columns,
                more,
                mono.clone(),
                palette,
                cx,
            ));
        }
        list = list.child(measure(TABLE_MAX, false, table).flex_none());
        // The board caps at 15 rows; the total is complete.
        let travelling = model.travelling();
        let shown = rows.len();
        if travelling > shown {
            list = list.child(
                div()
                    .debug_selector(|| "arrivals capped".to_string())
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(format!("{shown} of {travelling} shown")),
            );
        }
        page.child(list)
    }

    /// The arrivals board's column heads, over the rows' own columns.
    pub(crate) fn departures_head(
        &self,
        columns: BoardColumns,
        more: f32,
        palette: Palette,
    ) -> impl IntoElement + use<> {
        let cell = |words: &'static str, width: f32| {
            div()
                .flex_none()
                .w(px(width))
                .whitespace_nowrap()
                .child(words)
        };
        div()
            .debug_selector(|| "departures head".to_string())
            .w_full()
            .px_4()
            .pt_2()
            .pb_1()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(palette.line)
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(cell("Expected", columns.expected))
            .child(div().flex_1().min_w_0().truncate().child("Bead"))
            .child(cell("Stage", columns.stage))
            .child(cell("Depot", columns.line))
            .child(cell("Status", columns.status).text_right())
            .when(more > 0., |el| {
                el.child(div().flex_none().w(px(more - 12.)))
            })
    }

    /// The panel: one section per depot with beads under way — each moving
    /// flow a card with its track of stages and their counts — the beads with no
    /// flow in their own section, and the quiet flows folded under Quiet
    /// Lines. What a stage's mark means is said by the stage under the
    /// pointer. The panel scrolls down over the sections, and a track that
    /// does not fit goes on in a second row.
    pub(crate) fn panel(
        &self,
        model: &Model,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mono = select::mono(cx);
        let page = page_scroll("panel", &self.decision).debug_selector(|| "panel".to_string());
        let mut body = lines_page().gap_4();
        // Beads may travel in a yard with no flow yet: the way to its first
        // line stands over them, and alone where there are none.
        let bare = first_line_depot(model);
        let mut first_line = bare.and_then(|depot| self.first_line_button(depot, cx));
        let unread = model.depots().iter().any(|depot| !depot.error.is_empty());
        let alone = model.unassigned().is_empty()
            && !unread
            && model.depots().iter().all(|depot| depot.travelling == 0);
        if let Some(depot) = bare.filter(|_| !alone)
            && let Some(button) = first_line.take()
        {
            // One whose flows could not be read may have some.
            let says = match unread {
                true => format!("{depot} has no flow yet."),
                false => "No depot has a flow yet.".to_string(),
            };
            body = body.child(no_flow_row(says, button, palette));
        }
        // A filter keeps the depots with a matching flow or Elsewhere bead,
        // and any depot whose flows could not be read, so that an unreadable
        // depot is never hidden by it.
        let filter = model.overview_filter();
        let mut empty = true;
        let mut matched = false;
        for depot in model
            .depots()
            .iter()
            .filter(|depot| depot.travelling > 0 || !depot.error.is_empty())
        {
            let matches = filter.is_none_or(|filter| {
                Model::moving_flows(depot)
                    .into_iter()
                    .any(|flow| model.flow_matches(flow, filter))
                    || model.any_matches(&depot.elsewhere, filter)
            });
            if !matches && depot.error.is_empty() {
                continue;
            }
            matched |= matches;
            empty = false;
            body = body.child(self.panel_depot(
                model,
                depot,
                true,
                filter,
                mono.clone(),
                pane_width,
                window,
                palette,
                cx,
            ));
        }
        if !model.unassigned().is_empty()
            && filter.is_none_or(|filter| model.any_matches(model.unassigned(), filter))
        {
            empty = false;
            matched = true;
            body = body.child(self.panel_loose(model, palette, cx));
        }
        // The path of every line with nothing under way, of the depots with
        // nothing in transit too.
        let quiet: Vec<_> = (model.depots().iter())
            .filter(|_| filter.is_none())
            .flat_map(|depot| {
                (Model::quiet_flows(depot).into_iter()).map(move |flow| (depot, flow))
            })
            .collect();
        if !quiet.is_empty() {
            empty = false;
            body = body.child(self.panel_quiet_flows(quiet, model.quiet_lines_open(), palette, cx));
        }
        match filter {
            // Nothing the filter keeps is said, so that a filter is never on
            // unseen.
            Some(filter) if !matched => {
                body = body.child(
                    div()
                        .debug_selector(|| "panel filtered empty".to_string())
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(format!("No beads {}.", filter.words())),
                );
            }
            _ if empty => {
                return page.child(match (model.flows_too_old(), first_line) {
                    (true, _) => lines_too_old(palette),
                    (false, Some(button)) => no_flow_yet("No Lines Yet", Some(button), palette),
                    (false, None) => nothing_under_way(palette),
                });
            }
            _ => {}
        }
        page.child(body)
    }

    /// One depot's section on the panel: its head, its error where its flows
    /// could not be read, one track per moving flow in the served order,
    /// and its Elsewhere beads' line where beads
    /// stand in no stage of its flows. The head opens the depot's page; on
    /// that page (`headed` false) the section stands with no head, and its
    /// Elsewhere beads stand each as a card. The rows never shrink: squeezed,
    /// their cards would spill over the next row, so the panel scrolls
    /// instead. With the Overview's `filter` on, only the tracks with a
    /// matching bead stand, whole, and the Elsewhere
    /// line only where one of its beads matches; the error stands whatever.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn panel_depot(
        &self,
        model: &Model,
        depot: &FlowDepot,
        headed: bool,
        filter: Option<OverviewFilter>,
        mono: Option<SharedString>,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let to = Selected::Line(depot.name.clone());
        // The depot's own page has its head already: the section there is
        // its flows alone.
        let mut section = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .when(headed, |el| {
                el.child(
                    div()
                        .id(SharedString::from(format!("panel depot {}", depot.name)))
                        .debug_selector({
                            let depot = depot.name.clone();
                            move || format!("panel depot {depot}")
                        })
                        .flex()
                        .items_center()
                        .h(px(36.))
                        .gap_2()
                        .hover(|style| style.text_color(palette.link))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select(to.clone(), window, cx)
                        }))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(rems(TYPE_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(depot.name.clone()),
                        )
                        .child(count_chip(depot.travelling, palette).flex_none()),
                )
            });
        if !depot.error.is_empty() {
            section = section.child(fault_line(
                format!("panel fault {}", depot.name),
                "This depot's flows could not be read.",
                &depot.error,
                palette,
            ));
        }
        // A depot's own page shows whole tracks for its quiet lines too; the
        // Overview has theirs at its foot.
        let quiet = (!headed).then(|| Model::quiet_flows(depot));
        for flow in Model::moving_flows(depot)
            .into_iter()
            .filter(|flow| filter.is_none_or(|filter| model.flow_matches(flow, filter)))
            .chain(quiet.into_iter().flatten())
        {
            section = section
                .child(self.panel_track(model, depot, flow, pane_width, window, palette, cx));
        }
        // Its beads in no stage of its flows: one line that opens the depot
        // on the Overview, and on the depot's own page each a card.
        if !depot.elsewhere.is_empty()
            && filter.is_none_or(|filter| model.any_matches(&depot.elsewhere, filter))
        {
            section = section.child(match headed {
                true => self
                    .panel_elsewhere(model, depot, palette, cx)
                    .into_any_element(),
                false => self
                    .elsewhere_column(depot, mono.clone(), palette, cx)
                    .into_any_element(),
            });
        }
        section
    }

    /// One line's track, a card of its own: its head over its stages, left to
    /// right in travel order, with how many beads stand at each. The head opens
    /// the line and a stage its drawer.
    #[allow(clippy::too_many_arguments)]
    fn panel_track(
        &self,
        model: &Model,
        depot: &FlowDepot,
        flow: &Flow,
        pane_width: f32,
        window: &Window,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let rem = f32::from(window.rem_size());
        let available = (pane_width - 4. * rem - 2.).max(1.);
        let on_you = model.flow_on_you(&depot.name, &flow.name, &flow.flow_type);
        let selector = format!("{} {}", depot.name, Self::flow_label(depot, flow));
        // The ⋯ of the line stands on its depot's page alone; a right press has
        // its menu anywhere.
        let own = matches!(model.selected(), Some(Selected::Line(_)));
        let dots = (own.then(|| self.line_dots(&depot.name, flow, cx))).flatten();
        let head = self.panel_track_head(depot, flow, on_you, pane_width, rem, p, cx);
        panel_card(p)
            .gap_2()
            .id(Self::flow_element_id("panel track", depot, flow))
            .debug_selector(move || format!("panel track {selector}"))
            .map(|card| self.line_pressed(card, &depot.name, flow, cx))
            .child(match dots {
                Some(dots) => div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(head))
                    .child(dots)
                    .into_any_element(),
                None => head.into_any_element(),
            })
            .child(self.stage_track(model, depot, flow, available, window, p, cx))
    }

    /// A line's stages, the same on the Overview, on its depot's page and over
    /// its own list, which alone has the backlog's stage. Where they do not fit,
    /// the ones that hold a bead keep their names, then those beside them, and
    /// then the track goes on in a second row, so that no count is out of reach
    /// and nothing scrolls sideways.
    #[allow(clippy::too_many_arguments)]
    fn stage_track(
        &self,
        model: &Model,
        depot: &FlowDepot,
        flow: &Flow,
        available: f32,
        window: &Window,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let rem = f32::from(window.rem_size());
        let mut track = div()
            .w_full()
            .min_w_0()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2();
        let single = matches!(model.selected(), Some(Selected::Flow(..)));
        let stages: Vec<_> = flow
            .stages
            .iter()
            .filter(|s| single || s.stage != "backlog")
            .collect();
        let asked = model.on_you_beads();
        let measure = |text: &str| {
            super::home::text_width(window, text, TYPE_META, FontWeight::SEMIBOLD).ceil()
        };
        let filter = model
            .overview_filter()
            .filter(|_| model.selected() == Some(&Selected::Arrivals));
        let counts: Vec<_> = stages
            .iter()
            .map(|stage| {
                let total = stage.beads.len();
                let n = filter.map_or(0, |f| {
                    stage
                        .beads
                        .iter()
                        .filter(|b| model::bead_matches_in(b, f, &asked))
                        .count()
                });
                let label = if n > 0 && n < total {
                    format!("{n} of {total}")
                } else {
                    total.to_string()
                };
                (n, label)
            })
            .collect();
        let shown: Vec<String> = (stages.iter())
            .map(|stage| names::stage(&flow.stages, &stage.stage))
            .collect();
        let widths: Vec<_> = stages
            .iter()
            .enumerate()
            .map(|(i, stage)| {
                let occupied = !stage.beads.is_empty();
                let neighbour = stages[i.saturating_sub(1)..=(i + 1).min(stages.len() - 1)]
                    .iter()
                    .any(|s| !s.beads.is_empty());
                let priority = if occupied {
                    0
                } else if neighbour {
                    1
                } else {
                    2
                };
                let count = if occupied {
                    (measure(&counts[i].1) + rem * 0.75).max(24.) + 4.
                } else {
                    0.
                };
                (priority, count, measure(&shown[i]) + rem * 0.375 + 2.)
            })
            .collect();
        let size = |i: usize, level: usize| {
            let (priority, count, label) = widths[i];
            12. + count + if priority <= level { label } else { 0. }
        };
        let fits = |level, spacing| {
            (0..stages.len()).map(|i| size(i, level)).sum::<f32>()
                + stages.len().saturating_sub(1) as f32 * spacing
                <= available
        };
        let level = if widths.iter().all(|(priority, _, _)| *priority == 2)
            || fits(2, 16.)
            || !fits(0, 16.)
        {
            2
        } else if fits(1, 16.) {
            1
        } else {
            0
        };
        let gap = if fits(level, 28.) { 7. } else { 4. };
        let mut at = 0;
        while at < stages.len() {
            let mut row = div().w_full().min_w_0().flex().items_center().gap(px(gap));
            let mut used = 0.;
            let mut end = at;
            while end < stages.len() {
                let width = size(end, level);
                if end > at && used + 16. + width > available {
                    break;
                }
                used += width + if end > at { 16. } else { 0. };
                end += 1;
            }
            // Avoid an orphan stop on the last row when a pair fits.
            if end + 1 == stages.len()
                && end - at >= 3
                && size(end, level) + size(end - 1, level) + 16. <= available
            {
                end -= 1;
            }
            for i in at..end {
                let stage = stages[i];
                if i > at {
                    row = row.child(div().flex_1().min_w(px(4.)).h(px(1.)).bg(p.strong));
                }
                row = row.child(self.panel_station(
                    model,
                    depot,
                    flow,
                    stage,
                    &counts[i],
                    widths[i].0 <= level || end == at + 1,
                    &asked,
                    p,
                    cx,
                ));
            }
            track = track.child(row);
            at = end;
        }
        track
    }

    /// One track's head above its stages: the flow's name, its type or its
    /// source where that is not the yard's own, and at the right who the flow
    /// waits for, with its backlog where it has one. It opens the flow. The
    /// head holds one line: the name ends in gpui's `truncate()` ellipsis at
    /// its width, and what follows stands whole at the right. Where the chip
    /// would leave too little width to read the flow name, it yields, as
    /// `panel_head_chip_fits` decides.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn panel_track_head(
        &self,
        depot: &FlowDepot,
        flow: &Flow,
        on_you: usize,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chip = match flow.flow_type.is_empty() {
            true => model::source_words(&flow.source),
            false => flow.flow_type.clone(),
        };
        let roomy = pane_width > 32. * rem;
        let (mut status, tone) = flow_status(flow, on_you);
        let counts = line_counts(flow, &HashSet::new(), "", false);
        let busy = counts.working > 0 || counts.held > 0;
        if counts.waiting == 0 && !busy && tone != "you" {
            status = "Quiet".to_string();
        } else if counts.waiting > 0 && busy && tone != "you" && roomy {
            status.push_str(&format!(" · {} waiting", counts.waiting));
        }
        let color = match tone {
            "you" => palette.text_accent,
            _ => palette.faint,
        };
        // What is held and the backlog stay quiet beside the reader's own.
        let mut quiet = Vec::new();
        if counts.held > 0 && tone != "held" && roomy {
            quiet.push(format!("{} held", counts.held));
        }
        if counts.backlog > 0 {
            quiet.push(backlog_words(counts.backlog));
        }
        let backlog = match quiet.is_empty() {
            true => String::new(),
            false => format!("· {}", quiet.join(" · ")),
        };
        let name = names::flow(&flow.name);
        let name_len = name.chars().count();
        // The name identifies where the chip classifies: where showing the
        // chip leaves the name narrower than both itself and four readable
        // chars with an ellipsis, the chip yields.
        let show_chip = panel_head_chip_fits(
            pane_width,
            rem,
            name_len,
            chip.chars().count(),
            status.chars().count(),
            backlog.chars().count(),
        );
        let selector = format!("{} {}", depot.name, Self::flow_label(depot, flow));
        let to = Selected::Flow(
            depot.name.clone(),
            flow.name.clone(),
            flow.flow_type.clone(),
        );
        let name_selector = format!("panel head {selector} name");
        let part = |part: &str, words: String| {
            let at = format!("panel head {selector} {part}");
            div()
                .debug_selector(move || at.clone())
                .flex_none()
                // Rows align by their foot, which is lower under the name's
                // larger line: this puts both on one base.
                .pb(px(2.))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        let id = format!("panel head {selector}");
        let head = div()
            .id(Self::flow_element_id("panel head", depot, flow))
            .debug_selector({
                let id = id.clone();
                move || id.clone()
            })
            .min_w_0()
            .w_full()
            .min_h(px(24.))
            .flex()
            .flex_row()
            .items_baseline()
            .gap_2()
            .hover(|style| style.text_color(palette.link))
            .on_click(cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)))
            .child(
                div()
                    .debug_selector({
                        let name_selector = name_selector.clone();
                        move || name_selector.clone()
                    })
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text_measured(&name_selector, name.to_string())),
            )
            .when(show_chip, |el| el.child(part("chip", format!("· {chip}"))))
            .child(div().flex_1())
            .child(part("status", status).text_color(color))
            .when(!backlog.is_empty(), |el| el.child(part("backlog", backlog)));
        tipped_row(head, &id, flow_tip(flow))
    }

    /// The beads at a stage, for its drawer, which scrolls the whole list. The
    /// ones the Overview's filter keeps stand first there. A press opens the
    /// bead over the pane.
    pub(super) fn station_beads(
        &self,
        model: &Model,
        stage: &FlowStage,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut list = div().flex().flex_col().px_2().py_2().text_color(p.text);
        if stage.beads.is_empty() {
            return list.child(
                div()
                    .p_2()
                    .text_size(rems(TYPE_BODY))
                    .text_color(p.faint)
                    .child("No beads at this stage."),
            );
        }
        let on_you = model.on_you_beads();
        let asked = &on_you;
        if !stage.group.is_empty() {
            list = list.child(
                div()
                    .px_2()
                    .py_1()
                    .text_size(rems(TYPE_META))
                    .text_color(p.faint)
                    .child(stage_group_words(stage)),
            );
        }
        let now = self.dashboard.now().to_utc();
        let mut beads = panel_beads(&stage.beads, asked, model.me(), model.waiting_too_old());
        if let Some(filter) = model
            .overview_filter()
            .filter(|_| model.selected() == Some(&Selected::Arrivals))
        {
            beads.sort_by_key(|b| !model::bead_matches_in(b, filter, asked));
        }
        for bead in beads {
            let id = bead.bead.clone();
            let selector = format!("panel bead {id}");
            list = list.child(
                Self::bead_row(selector, model, Some(stage), bead, asked, &now, None, p, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_line_bead(id.clone(), window, cx);
                    })),
            );
        }
        list
    }

    /// What a bead's row says of it, who has it or what it waits for, and
    /// whether that is the person reading.
    pub(super) fn bead_status(
        model: &Model,
        stage: Option<&FlowStage>,
        bead: &FlowBead,
        asked: &HashSet<&str>,
    ) -> (String, bool) {
        let you = chip_you(bead, model.me(), asked, model.waiting_too_old());
        let mut status = if bead.working {
            if bead.worker.is_empty() {
                "Working".into()
            } else {
                model.worked_by(bead)
            }
        } else if you {
            match model.asked_beads().contains(bead.bead.as_str()) {
                true => "Waits for your answer".into(),
                false => "Your turn".into(),
            }
        } else if let Some(still) = stands_still(model, bead, stage) {
            super::words::capital(&still.words)
        } else if !bead.remark.is_empty() {
            super::words::begun(&you_first(&bead.remark, model.me()))
        } else {
            "Waiting".into()
        };
        // A late mark is said after what is not its own words.
        let own = (stands_still(model, bead, stage)).is_none() && !you && !bead.working;
        if !own && model::is_late(&bead.remark) {
            status.push_str(&format!(" · {}", bead.remark));
        }
        (status, you)
    }

    /// One bead in a list of them: its mark and its title with how long it has
    /// stood there, over its id and who has it or what it waits for. In a list
    /// of several yards `yard` is the one it is of, which stands in the row
    /// with the bead's stage, since no head over it says either, and with it
    /// that somebody was asked about the bead.
    #[allow(clippy::too_many_arguments)]
    fn bead_row(
        selector: String,
        model: &Model,
        stage: Option<&FlowStage>,
        bead: &FlowBead,
        asked: &HashSet<&str>,
        now: &chrono::DateTime<chrono::Utc>,
        yard: Option<(&settings::Yard, Option<String>)>,
        p: Palette,
        cx: &App,
    ) -> Stateful<Div> {
        let shown = stage.map(|stage| model.stage_shown(&bead.bead, &stage.stage));
        let tip = bead_tip(
            model,
            bead,
            stage,
            stage.zip(shown.as_deref()).filter(|_| yard.is_some()),
        );
        let age = model::waits(&bead.entered_stage_at, now);
        let (mut status, you) = Self::bead_status(model, stage, bead, asked);
        let (yard, said) = yard.unzip();
        if let Some(said) = said.flatten() {
            status.push_str(&format!(" · {said}"));
        }
        let ink = headcode_color(bead.working, &bead.remark, &bead.tone, p);
        let tint = if you {
            p.text_accent
        } else if ink == p.warn {
            p.warn
        } else {
            p.faint
        };
        let mark = if bead.working || you || tint == p.warn {
            div()
                .size(px(8.))
                .rounded_full()
                .bg(if bead.working { p.ok } else { tint })
        } else {
            super::home::queued_mark(p)
        };
        let title = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().min_w_0().flex_1().child(bead.title.clone()))
            .when(!age.is_empty(), |el| {
                el.child(
                    div()
                        .flex_none()
                        .text_size(rems(TYPE_META))
                        .text_color(p.faint)
                        .child(age),
                )
            });
        let identity = super::home::bead_identity(&bead.bead, p, cx)
            .text_size(rems(TYPE_META))
            .text_color(p.faint)
            .when_some(shown.filter(|_| yard.is_some()), |el, shown| {
                el.child("·").child(div().flex_none().child(shown))
            })
            .child("·")
            .child(
                div()
                    .min_w_0()
                    .text_color(if bead.working { p.text } else { tint })
                    .child(status),
            );
        // The yard's own colour and its name, at the row's end.
        let of_yard = yard.map(|yard| {
            div()
                .flex_none()
                .max_w(relative(0.4))
                .flex()
                .items_center()
                .gap_1p5()
                .child(yard_mark(&yard.name, p))
                .child(div().min_w_0().truncate().child(yard.title()))
        });
        let identity = (div().flex().items_center().gap_3())
            .text_size(rems(TYPE_META))
            .text_color(p.faint)
            .child(identity.flex_1())
            .children(of_yard);
        let content = super::home::bead_lines(title, identity).py_2();
        let row = super::home::compact_bead_row(mark, content, p)
            .id(SharedString::from(selector.clone()))
            .debug_selector({
                let selector = selector.clone();
                move || selector.clone()
            })
            .hover(|el| el.text_color(p.link));
        match tip {
            Some(tip) => tipped_row(row, &selector, tip),
            None => row,
        }
    }

    /// One stage of a track: its dot and its name, and how many beads stand at
    /// it. Each opens the stage's drawer. Under a filter the count says how many
    /// it keeps of how many there are.
    #[allow(clippy::too_many_arguments)]
    fn panel_station(
        &self,
        model: &Model,
        depot: &FlowDepot,
        flow: &Flow,
        stage: &FlowStage,
        count: &(usize, String),
        named: bool,
        asked: &HashSet<&str>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let selector = format!(
            "{} {} {}",
            depot.name,
            Self::flow_label(depot, flow),
            stage.stage
        );
        let key = SharedString::from(format!(
            "{:?}",
            (&depot.name, &flow.name, &flow.flow_type, &stage.stage)
        ));
        let shown = names::stage(&flow.stages, &stage.stage);
        let node = station_node(stage, asked, model.me(), model.waiting_too_old());
        let filter = model
            .overview_filter()
            .filter(|_| model.selected() == Some(&Selected::Arrivals));
        let working = stage.beads.iter().filter(|b| b.working).count();
        let total = stage.beads.len();
        let open = self.context.as_ref().is_some_and(|open| {
            open.stands_on(&depot.name, &flow.name, &flow.flow_type, &stage.stage)
        });
        let dot_id = format!("panel node {selector} {node}");
        let label_id = format!("panel label {selector}");
        let press_id = format!("panel station {selector} open");
        let color = if open {
            p.link
        } else if total > 0 {
            p.text
        } else {
            p.faint
        };
        let active = working > 0 || matches!(node, "you" | "fault");
        let mark = match node {
            "fault" => p.warn,
            "you" => p.accent,
            _ if working > 0 => p.ok,
            _ => p.faint,
        };
        let dot = div()
            .debug_selector(move || dot_id.clone())
            .flex_none()
            .size(px(if active { 10. } else { 7. }))
            .rounded_full()
            .border_1()
            .border_color(mark)
            .when(total > 0, |e| e.bg(mark))
            .when(active, |e| {
                e.relative().child(
                    div()
                        .absolute()
                        .left(px(-5.))
                        .top(px(-5.))
                        .size(px(18.))
                        .rounded_full()
                        .bg(mark)
                        .opacity(0.14),
                )
            });
        let (d, f, t, s) = (
            depot.name.clone(),
            flow.name.clone(),
            flow.flow_type.clone(),
            stage.stage.clone(),
        );
        let tip = match (stage.terminal, stage.group.is_empty()) {
            (true, _) => format!("{shown} · End of flow"),
            (_, true) => format!("{shown} · Stage details"),
            _ => format!("{shown} · {}", stage_group_words(stage)),
        };
        // The mark's colour in words.
        let tip = names_id(tip_words(tip), &shown, &s).help(node_words(node));
        let show = move |this: &mut Footplate,
                         _: &gpui::ClickEvent,
                         _: &mut Window,
                         cx: &mut Context<Self>| {
            this.open_station(d.clone(), f.clone(), t.clone(), s.clone(), cx)
        };
        let press_tip = press_id.clone();
        let label = div()
            .id(SharedString::from(format!("stage-{key}")))
            .debug_selector(move || press_id.clone())
            .flex()
            .items_center()
            .min_w_0()
            .min_h(px(28.))
            .gap_1p5()
            .text_size(rems(TYPE_META))
            .text_color(color)
            .hover(|style| style.text_color(p.link))
            .on_click(cx.listener(show.clone()))
            .child(dot)
            .when(named, |e| {
                e.child(
                    div()
                        .debug_selector(move || label_id.clone())
                        .min_w_0()
                        .truncate()
                        .when(total > 0, |el| el.font_weight(FontWeight::SEMIBOLD))
                        .child(panel_stage_name(&shown, false)),
                )
            });
        let label = tipped_row(label, &press_tip, tip);
        let mut station = div()
            .debug_selector(move || format!("panel station {selector}"))
            .flex()
            .min_w_0()
            .items_center()
            .gap_1()
            .child(label);
        if total > 0 {
            let stage_name = stage.stage.clone();
            let count_id = format!(
                "panel count {} {} {}",
                depot.name,
                Self::flow_label(depot, flow),
                stage_name
            );
            let held = stage
                .beads
                .iter()
                .filter(|b| !b.working && model::is_held(&b.remark))
                .count();
            let mut summary = shown.clone();
            for (n, label) in [
                (working, "working"),
                (total - working - held, "waiting"),
                (held, "held"),
            ] {
                if n > 0 {
                    summary.push_str(&format!(" · {n} {label}"));
                }
            }
            let (matching, count_text) = count;
            let matches = *matching > 0;
            if matches && let Some(f @ (OverviewFilter::Late | OverviewFilter::YourTurn)) = filter {
                summary.push_str(&format!(" · {matching} {}", f.words()));
            }
            let count = div()
                .id(SharedString::from(format!("count-{key}")))
                .debug_selector({
                    let count_id = count_id.clone();
                    move || count_id.clone()
                })
                .flex_none()
                .min_w(px(24.))
                .h(px(24.))
                .px_1p5()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_CONTROL))
                .bg(p.open)
                .border_1()
                .border_color(if matches { p.link } else { rgba(0x00000000) })
                .text_size(rems(TYPE_META))
                .text_color(if matches { p.link } else { p.faint })
                .hover(|style| style.bg(p.under_pointer(true)))
                .active(|style| style.bg(p.open))
                .on_click(cx.listener(show))
                .child(count_text.clone());
            let trigger = tipped_row(
                count,
                &count_id,
                names_id(tip_words(summary), &shown, &stage.stage),
            );
            station = station.child(trigger);
        }
        station
    }

    /// The lines with nothing under way, of every depot, folded under one row:
    /// each its depot and name, its path and its backlog. A press opens it.
    fn panel_quiet_flows(
        &self,
        quiet: Vec<(&FlowDepot, &Flow)>,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut rows = div()
            .debug_selector(|| "panel quiet flows".to_string())
            .items_start()
            .w_full()
            .min_w_0()
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("quiet lines")
                    .debug_selector(|| "quiet lines".to_string())
                    .mx(px(-8.))
                    .px_2()
                    .h(px(CONTROL_ROW_H))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(RADIUS_CONTROL))
                    .text_size(rems(TYPE_LABEL))
                    .text_color(palette.faint)
                    .hover(|style| style.bg(palette.under_pointer(false)))
                    .active(|style| style.bg(palette.open))
                    .child(fold_chevron(open, palette.faint))
                    .child("Quiet Lines")
                    .child(quiet.len().to_string())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.change(cx, |m| {
                            m.toggle_quiet_lines();
                            Vec::new()
                        })
                    })),
            );
        if !open {
            return rows;
        }
        for (at, (depot, flow)) in quiet.into_iter().enumerate() {
            let label = Self::flow_label(depot, flow);
            let path = flow_path(flow);
            let backlog = model::backlog_count(flow);
            let path_selector = format!("panel quiet {} {label} path", depot.name);
            let to = Selected::Flow(
                depot.name.clone(),
                flow.name.clone(),
                flow.flow_type.clone(),
            );
            rows = rows.child(
                div()
                    .id(Self::flow_element_id("panel quiet", depot, flow))
                    .w_full()
                    .debug_selector({
                        let (depot, label) = (depot.name.clone(), label.clone());
                        move || format!("panel quiet {depot} {label}")
                    })
                    .px_1()
                    .py_2()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .gap_3()
                    .hover(|style| style.bg(palette.under_pointer(false)))
                    .when(at > 0, |el| el.border_t_1().border_color(palette.line))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)),
                    )
                    .child(
                        div()
                            .w(relative(0.36))
                            .max_w(rems(20.))
                            .min_w_0()
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_LABEL))
                            .child(format!(
                                "{} / {}",
                                depot.name,
                                Self::flow_shown(depot, flow)
                            )),
                    )
                    .child(
                        div()
                            .debug_selector({
                                let path_selector = path_selector.clone();
                                move || path_selector.clone()
                            })
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(text_measured(&path_selector, path)),
                    )
                    .when(backlog > 0, |el| {
                        el.child(
                            div()
                                .flex_none()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(backlog_words(backlog)),
                        )
                    })
                    .map(|row| self.line_pressed(row, &depot.name, flow, cx)),
            );
        }
        rows
    }

    /// The depot's Elsewhere beads' line: how many stand in no stage of
    /// its flows, opening the depot's board, where the board lists
    /// them. The boards draw no Elsewhere, but without the line beads
    /// the depot counts would stand nowhere on the panel.
    pub(crate) fn panel_elsewhere(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let to = Selected::Line(depot.name.clone());
        div()
            .id(SharedString::from(format!(
                "panel elsewhere {}",
                depot.name
            )))
            .debug_selector({
                let depot = depot.name.clone();
                move || format!("panel elsewhere {depot}")
            })
            .w_full()
            .min_w_0()
            .flex_none()
            .px_3()
            .py_2()
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_row()
            .items_baseline()
            .gap_3()
            .hover(|style| style.bg(palette.under_pointer(false)))
            .on_click(cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)))
            .child(
                grown(QUIET_NAME)
                    .flex_none()
                    .truncate()
                    .text_size(rems(TYPE_META))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Elsewhere"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(Self::outside_stage_words(model, &depot.elsewhere)),
            )
    }

    fn outside_stage_words(model: &Model, beads: &[FlowBead]) -> String {
        let total = beads.len();
        if let Some(filter) = model.overview_filter() {
            let asked = model.on_you_beads();
            let n = beads
                .iter()
                .filter(|b| model::bead_matches_in(b, filter, &asked))
                .count();
            format!("{n} of {total} {}", filter.words())
        } else {
            match total {
                1 => "1 bead outside the stages".to_string(),
                _ => format!("{total} beads outside the stages"),
            }
        }
    }

    /// The beads travelling with no flow: their own section at the
    /// panel's foot, since a bead with no depot travels no flow and has
    /// no stages to stand between. Its line says how many, and opens
    /// their list.
    pub(crate) fn panel_loose(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let travelling = model.unassigned().len();
        let words = Self::outside_stage_words(model, model.unassigned());
        let beads = model.unassigned().iter().map(|bead| bead.bead.clone());
        let assign = self.assign_button("panel loose assign".into(), ASSIGN, beads.collect(), cx);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "panel loose head".to_string())
                            .text_size(rems(TYPE_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(model::NO_FLOW),
                    )
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(format!("{travelling} in transit")),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "panel loose".to_string())
                    .px_3()
                    .py_2p5()
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(palette.strong)
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .child(words),
                    )
                    .child(
                        kit_link("panel loose show".to_string(), "Show Them").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.select(Selected::NoLine, window, cx)
                            }),
                        ),
                    )
                    .children(
                        assign.map(|button| div().flex_1().flex().justify_end().child(button)),
                    ),
            )
    }

    /// The beads that wait for the person reading, above the board:
    /// the calls in the accent with the beads to move after them in
    /// quiet words, or the old yard's one accent line, as one control. A
    /// press opens Decide, as Enter does with the focus on it.
    pub(crate) fn waits_banner(
        &self,
        accent: Option<String>,
        quiet: Option<String>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let both = accent.is_some() && quiet.is_some();
        let banner = div()
            .id("waits banner")
            .debug_selector(|| "waits banner".to_string())
            .mx(px(-8.))
            .px_2()
            .min_h(px(CONTROL_H))
            .rounded(px(RADIUS_CONTROL))
            .text_size(rems(TYPE_LABEL))
            .flex()
            .flex_row()
            .items_center()
            .gap_1p5()
            .hover(|style| style.bg(palette.under_pointer(false)))
            .active(|style| style.bg(palette.open))
            .track_focus(&self.waits_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| window.focus(&this.waits_focus, cx)),
            )
            .on_click(cx.listener(|this, _, window, cx| this.set_mode(Mode::Decisions, window, cx)))
            .children(accent.map(|words| {
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.text_accent)
                    .child(text_measured("waits banner decide", words))
            }))
            .when(both, |el| {
                el.child(div().text_color(palette.faint).child("\u{b7}"))
            })
            .children(quiet.map(|words| div().text_color(palette.faint).child(words)))
            .child(
                Icon::new(IconName::ChevronRight)
                    .size(rems(0.75))
                    .text_color(palette.faint),
            );
        // As wide as its words: what stands beside them takes no press.
        div()
            .flex_none()
            .flex()
            .child(tipped_row(banner, "waits banner", tip_words("Open Decide")))
    }

    /// One depot's page: its head, then its flows as the Overview draws
    /// them, for this depot alone (its moving flows as tracks with their
    /// beads on their stations, its quiet ones a line each, its beads in no
    /// stage of them under Elsewhere), so that a depot, quiet or moving,
    /// reads as the one picture the Overview is. A flow's head opens the
    /// flow; a bead's chip its details. A depot with no flow says so, with
    /// the way to its first line, whose form stands on the page.
    pub(crate) fn talk_flow(
        &self,
        model: &Model,
        line: &str,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rem = f32::from(window.rem_size());
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let Some(depot) = model.depot(line) else {
            return pane.child(gone(
                "The Depot Is Gone",
                "The yard no longer has it.",
                palette,
            ));
        };
        let mut head = pane_head("flow", "", palette).side(LINES_SIDE);
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
        }
        let (icon, summary) = depot_summary(depot);
        let named = format!("flow head {line}");
        let head = head.lead(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .debug_selector(move || named.clone())
                        .min_w_0()
                        .truncate()
                        .text_size(rems(TYPE_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(line.to_string()),
                )
                .child(
                    div()
                        .debug_selector(|| "flow summary".to_string())
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .children(
                            icon.map(|icon| Icon::new(icon).size(rems(TYPE_META)).flex_shrink_0()),
                        )
                        .child(div().min_w_0().truncate().child(summary)),
                ),
        );
        // The depot's settings stand beside its page, or over it where the
        // pane would be left too narrow.
        let beside = pane_width - CONTEXT_WIDTH * (rem / 16.).max(1.) >= DEPOT_BESIDE * rem / 16.;
        let drawer = self.depot_drawer(depot, beside, palette, cx);
        let pane_width = match beside && drawer.is_some() {
            true => pane_width - CONTEXT_WIDTH * (rem / 16.).max(1.),
            false => pane_width,
        };
        let mono = select::mono(cx);
        let mut page = page_scroll("flow", &self.decision);
        // The page takes vertical moves alone: gpui hands a wheel move
        // to every scroller under the pointer and spends a move along
        // one axis on a scroller of the other, so the horizontal moves
        // meant for the flows' columns would scroll the page as well.
        page.style().restrict_scroll_to_axis = Some(true);
        let bare = flowless(depot);
        let first_line = bare
            .then(|| self.first_line_button(&depot.name, cx))
            .flatten();
        // One more line of a depot that has some.
        let more = !bare && depot.error.is_empty() && self.new_line_form().is_none();
        let head = head.trail(
            div()
                .flex()
                .items_center()
                .gap_2()
                .children(
                    more.then(|| self.more_line_button(&depot.name, cx))
                        .flatten(),
                )
                .child(self.depot_button(palette, cx)),
        );
        if let Some(form) = self.new_line_form() {
            page = page.child(self.build_new_line_block(model, form, pane_width, palette, cx));
        } else if bare && depot.elsewhere.is_empty() {
            page = page.child(no_flow_yet("No Line Yet", first_line, palette));
        } else {
            let says = format!("{line} has no flow yet.");
            let row = first_line.map(|button| no_flow_row(says, button, palette));
            page = page.child(lines_page().gap_3().children(row).child(self.panel_depot(
                model, depot, false, None, mono, pane_width, window, palette, cx,
            )));
        }
        let pane = pane
            .child(head)
            .children(self.lead_status(palette, cx))
            .child(page);
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .flex()
            .child(pane)
            .children(drawer)
    }

    /// One line's pane, opened from the list: its head with the choice of
    /// List and Board and with Edit Line, then its track of stages with its
    /// beads grouped by stage under it, or its board, the stages as columns, or
    /// Build.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn talk_flow_list(
        &self,
        model: &Model,
        depot: &str,
        name: &str,
        flow_type: &str,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rem = f32::from(window.rem_size());
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let (Some(data), Some(flow)) = (model.depot(depot), model.flow(depot, name, flow_type))
        else {
            return pane.child(gone(
                "The Flow Is Gone",
                "Its depot no longer has it.",
                palette,
            ));
        };
        let head = self.flow_list_head(model, data, flow, pane_width, rem, palette, cx);
        let mono = select::mono(cx);
        let now = self.dashboard.now().to_utc();
        let list = div()
            .id("flow list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .flex()
            .flex_col();
        let body = match model.flow_view() {
            // Build is its own body: a track that scrolls both ways.
            FlowView::Build => {
                self.flow_build(model, depot, name, flow_type, pane_width, rem, palette, cx)
            }
            FlowView::Board => list
                .child(
                    div()
                        .pb_4()
                        .child(self.flow_section(model, flow, &now, mono, palette, cx)),
                )
                .into_any_element(),
            FlowView::List => {
                let line = flow.name.clone();
                let track = self.stage_track(
                    model,
                    data,
                    flow,
                    (pane_width - 2. * rem).max(1.),
                    window,
                    palette,
                    cx,
                );
                let list = list.child(
                    div()
                        .debug_selector(move || format!("flow strip {line}"))
                        .flex_none()
                        .px_4()
                        .py_3()
                        .border_b_1()
                        .border_color(palette.line)
                        .child(track),
                );
                // A stage with nothing at it stands on the track alone.
                let held: Vec<&FlowStage> = (flow.stages.iter())
                    .filter(|stage| {
                        !stage.beads.is_empty() || Model::flow_has_landings_at(flow, &stage.stage)
                    })
                    .collect();
                if held.is_empty() {
                    list.child(
                        div()
                            .debug_selector(|| "flow list empty".to_string())
                            .p_4()
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .child("No beads on this line."),
                    )
                } else {
                    let meta_most = px(flow_meta(pane_width, rem));
                    let mut groups = div().flex_none().flex().flex_col().pb_4();
                    for stage in held {
                        groups = groups.child(self.flow_group(
                            model,
                            depot,
                            flow,
                            stage,
                            &now,
                            meta_most,
                            mono.clone(),
                            palette,
                            cx,
                        ));
                    }
                    list.child(groups)
                }
                .into_any_element()
            }
        };
        pane.child(head)
            .children(self.lead_status(palette, cx))
            .child(body)
    }

    /// The flow pane's head: the depot with the line under it, and at the
    /// right the choice of List and Board with Edit Line, which is the operator's. The depot opens the depot's
    /// page. Under Build the depot and the flow are each a picker in the
    /// crumbs' place, and a second row says what the flow is and where its
    /// stage files come from. Where one row does not hold them all
    /// (`flow_head_fits`) the flow's own crumb has the second one. While the
    /// form of a new line stands in the track's place they are its depot and
    /// New Line…, and nothing is said of the flow that was open.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flow_list_head(
        &self,
        model: &Model,
        data: &FlowDepot,
        flow: &Flow,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let depot = data.name.as_str();
        let view = model.flow_view();
        let building = view == FlowView::Build;
        let making = self.new_line_form().filter(|_| building);
        let depot = making.map_or(depot, |form| form.depot.as_str());
        let picked = making.map_or(flow.name.as_str(), |_| NEW_LINE);
        let at = format!("{depot} {}", flow.name);
        let mut head = pane_head("flow", "", palette).side(LINES_SIDE);
        let mut crumbs = match building {
            true => (BUILD_PICKER + build_flow_wide(picked.chars().count()) + 1.) * rem,
            false => {
                let chars =
                    depot.chars().count() + Self::flow_shown(data, flow).chars().count() + 3;
                words_wide(chars, rem) + 1.5 * rem
            }
        };
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
            crumbs += words_wide(self.which_yard_short().chars().count(), rem) + 3. * rem;
        }
        // Where the views leave the crumbs too little, the flow's own stands
        // on the second row, whole.
        if making.is_none() && self.makes_lines() {
            crumbs += LINE_DOTS * rem / 16.;
        }
        crumbs += rem / 16.
            * match building {
                true if model.beside() => BUILD_ACTS_CHAT,
                true => BUILD_ACTS,
                false => FLOW_EDIT,
            };
        let crumbs_fit = flow_head_fits(pane_width, rem, crumbs);
        // At a large text in a narrow pane what Build's head offers has the
        // second row too, and leaves the depot's picker its width.
        let flow_picker = build_flow_wide(picked.chars().count()) * rem;
        let acts_fit = !building || flow_head_fits(pane_width, rem, crumbs - flow_picker);
        let here = match building {
            true => self.build_flow_picker(picked).into_any_element(),
            false => tipped_row(
                crumb_here(format!("flow head {at}"), Self::flow_shown(data, flow)),
                &format!("flow head {at}"),
                flow_tip(flow),
            )
            .px_1p5()
            .into_any_element(),
        };
        // The mark between the two goes with the flow's, so that none stands
        // cut off against the views.
        let here = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(match building {
                true => 6.,
                false => 2.,
            }))
            .child(crumb_mark(palette).debug_selector(|| "flow crumb mark".to_string()))
            .child(here)
            .into_any_element();
        let mut tail = Some(here);
        let here = crumbs_fit.then(|| tail.take()).flatten();
        let head = match building {
            true => head.lead(
                div()
                    .min_w_0()
                    // At a large text the pickers are higher than the row at
                    // its least: it grows with them, and they stand clear of
                    // the window's edge and of the row under them.
                    .py_1()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(self.build_depot_picker(depot, Some(rems(13.))).w(rems(7.5)))
                    .children(here),
            ),
            false => {
                let to = Selected::Line(depot.to_string());
                let parent = format!("flow depot {at}");
                head.lead(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .child(
                            tipped(
                                button_plain(parent.clone(), depot.to_string())
                                    .px_1p5()
                                    .ml(px(-6.)),
                                &parent,
                                tip_words("Open Depot"),
                            )
                            .flex_none()
                            .tab_stop(false)
                            .on_click(cx.listener(
                                move |this, _, window, cx| this.select(to.clone(), window, cx),
                            )),
                        )
                        .children(here),
                )
            }
        };
        // Editing has one way in and one way out, and the two views of the
        // beads are not there meanwhile.
        let head = match building {
            true => head,
            false => {
                let tips = [
                    (
                        "flow list",
                        FlowView::List,
                        "Beads under their stages. A bead moves on by its card in Decide.",
                    ),
                    (
                        "flow board",
                        FlowView::Board,
                        "A column for each stage. A bead moves on by its card in Decide.",
                    ),
                ];
                let segments =
                    tips.map(|(code, to, says)| (code, to.label(), Some(tip_words(says))));
                head.trail(segmented(
                    "flow view",
                    &segments,
                    usize::from(view == FlowView::Board),
                    cx.listener(|this, at: &usize, _, cx| {
                        this.set_flow_view(
                            match at {
                                0 => FlowView::List,
                                _ => FlowView::Board,
                            },
                            cx,
                        )
                    }),
                ))
            }
        };
        let chat = (building && model.can_write(model::YARDMASTER))
            .then(|| self.build_chat_button(model, cx));
        let edit = match building {
            true => Some(("exit line edit", "Exit Edit Mode", FlowView::List)),
            false => model
                .is_operator()
                .then_some(("edit line", "Edit Line", FlowView::Build)),
        }
        .map(|(id, label, to)| {
            button_plain(id, label).on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.set_flow_view(to, cx)
            }))
        });
        // Not while the form of a new line stands in the flow's place.
        let dots = (making.is_none())
            .then(|| self.line_dots(depot, flow, cx))
            .flatten();
        let acts = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .children(chat)
            .children(edit)
            .children(dots);
        let (head, acts) = match acts_fit {
            true => (head.trail(acts), None),
            false => (head, Some(acts)),
        };
        let row = tail.is_some().then(|| {
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_3()
                .gap_y_1()
                .children(tail)
                .children(acts)
                .into_any_element()
        });
        match row {
            None => head,
            Some(row) => head.second(row),
        }
    }

    /// At the start of each frame where Build stands: the picker of the
    /// depot's flows beside the depot's own, made where missing and told the
    /// flows and the one shown. Its last row is New Line…, where this window
    /// may give the depot one, and stands chosen while its form does.
    pub(crate) fn sync_flow_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet_open() {
            return;
        }
        let making = self.new_line_form().map(|form| form.depot.as_str());
        let makes = self.offers_new_line();
        let Some((items, chosen)) = self.model.as_ref().and_then(|model| {
            let Some(Selected::Flow(depot, name, flow_type)) =
                model.selected().filter(|_| model.building())
            else {
                return None;
            };
            let depot = model.depot(making.unwrap_or(depot))?;
            let mut items: Vec<Choice> = depot
                .flows
                .iter()
                .map(|flow| {
                    let label = Self::flow_label(depot, flow);
                    let selector = format!("build flow {label}");
                    Choice::new(flow_key(&flow.name, &flow.flow_type), label, selector)
                })
                .collect();
            if makes {
                items.push(Choice::new(NEW_LINE_KEY, NEW_LINE, "build new line"));
            }
            let chosen = match making {
                Some(_) => NEW_LINE_KEY.to_string(),
                None => flow_key(name, flow_type),
            };
            Some((items, chosen))
        }) else {
            return;
        };
        let make = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            Picker::new(
                searchable,
                |this, value, window, cx| {
                    window.focus(&this.focus, cx);
                    this.build_pick_flow(&value, window, cx);
                },
                window,
                cx,
            )
        };
        let mut picker = self
            .build_flow_picker
            .take()
            .unwrap_or_else(|| make(items.len() > SEARCH_AT, window, cx));
        picker.sync(items, &chosen, make, window, cx);
        self.build_flow_picker = Some(picker);
    }

    /// Whether the list of Build's flow picker stands open and in view.
    pub(crate) fn build_flow_open(&self, cx: &App) -> bool {
        !self.sheet_open()
            && self.model.as_ref().is_some_and(Model::building)
            && (self.build_flow_picker.as_ref()).is_some_and(|picker| picker.is_open(cx))
    }

    /// A pick in the flow picker opens that flow of the same depot, which
    /// stands in Build as the one before it did, in place of the form of a
    /// new line where that stood; its last row opens that form.
    pub(crate) fn build_pick_flow(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let making = self.new_line_form().map(|form| form.depot.clone());
        let Some(depot) = making.or_else(|| match self.model.as_ref()?.selected()? {
            Selected::Flow(depot, _, _) => Some(depot.clone()),
            _ => None,
        }) else {
            return cx.notify();
        };
        if key == NEW_LINE_KEY {
            return self.build_open_new_line(&depot, window, cx);
        }
        self.build_new_line = None;
        let Some(to) = self.model.as_ref().and_then(|model| {
            let flow = (model.depot(&depot)?.flows.iter())
                .find(|flow| flow_key(&flow.name, &flow.flow_type) == key)?;
            Some(Selected::Flow(
                depot.clone(),
                flow.name.clone(),
                flow.flow_type.clone(),
            ))
        }) else {
            return cx.notify();
        };
        self.select(to, window, cx);
    }

    /// The picker of the depot's flows in Build's head, after the depot's.
    fn build_flow_picker(&self, flow: &str) -> impl IntoElement + use<> {
        div()
            .debug_selector(|| "build flow".to_string())
            .w(rems(build_flow_wide(flow.chars().count())))
            .max_w_full()
            .flex_none()
            .child(
                div()
                    .debug_selector(|| "build flow pick".to_string())
                    .when_some(self.build_flow_picker.as_ref(), |el, picker| {
                        el.child(kit_select(picker).placeholder(flow.to_string()))
                    }),
            )
    }

    /// One stage's group in the line's list: its head, which folds the rows
    /// and keeps their count and who works the stage in view, then a row for
    /// each bead and for each that landed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flow_group(
        &self,
        model: &Model,
        depot: &str,
        flow: &Flow,
        stage: &FlowStage,
        now: &chrono::DateTime<chrono::Utc>,
        meta_most: Pixels,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let has_landings = Model::flow_has_landings_at(flow, &stage.stage);
        let count = stage.beads.len() + if has_landings { flow.landings.len() } else { 0 };
        let stage_name = names::stage(&flow.stages, &stage.stage);
        let tip = stage_tip(&stage_name, &stage.stage);
        let group_words = if stage.terminal || has_landings {
            String::new()
        } else {
            stage_group_words(stage)
        };
        let folded = model.stage_folded(depot, &flow.name, &flow.flow_type, &stage.stage);
        let (depot_name, flow_name, flow_type, stage_key) = (
            depot.to_string(),
            flow.name.clone(),
            flow.flow_type.clone(),
            stage.stage.clone(),
        );
        let id = format!("flow group {} {}", flow.name, stage.stage);
        let head = div()
            .id(SharedString::from(format!(
                "flow group {} {}",
                flow.name, stage.stage
            )))
            .debug_selector({
                let (flow, stage) = (flow.name.clone(), stage.stage.clone());
                move || format!("flow group {flow} {stage}")
            })
            .px_4()
            .py_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .hover(|style| style.text_color(palette.link))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_stage_fold(&depot_name, &flow_name, &flow_type, &stage_key, cx)
            }))
            .child(
                div()
                    .debug_selector({
                        let (flow, stage) = (flow.name.clone(), stage.stage.clone());
                        move || format!("flow group chevron {flow} {stage}")
                    })
                    .flex_none()
                    .w(px(14.))
                    .child(fold_chevron(!folded, palette.faint)),
            )
            .child(
                div()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .min_w_0()
                    .max_w(relative(0.5))
                    .truncate()
                    .overflow_hidden()
                    .child(text_measured(&format!("{id} name"), stage_name)),
            )
            .child(count_chip(count, palette).flex_none().debug_selector({
                let key = format!("flow group count {} {} {count}", flow.name, stage.stage);
                move || key.clone()
            }))
            .child(
                div()
                    .debug_selector({
                        let (flow, stage, words) =
                            (flow.name.clone(), stage.stage.clone(), group_words.clone());
                        move || format!("flow group words {flow} {stage} {count} · {words}")
                    })
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(group_words),
            );
        let mut group =
            (div().flex_none().flex().flex_col().pt_2()).child(tipped_row(head, &id, tip));
        if folded {
            return group.into_any_element();
        }
        let inset = |row: gpui::Stateful<Div>, i: usize| {
            row.mx_4()
                .when(i > 0, |row| row.border_t_1().border_color(palette.line))
        };
        for (i, bead) in stage.beads.iter().enumerate() {
            let row = self.flow_bead_row(
                model,
                flow,
                stage,
                bead,
                now,
                meta_most,
                mono.clone(),
                palette,
                cx,
            );
            group = group.child(inset(row, i));
        }
        if has_landings {
            for (i, landing) in flow.landings.iter().enumerate() {
                let id = format!("flow landed {}", landing.bead);
                let row = self.flow_line(
                    id,
                    &landing.bead,
                    outcome_glyph(model::Outcome::Approved, 14., palette.faint).into_any_element(),
                    landing.title.clone().into_any_element(),
                    landed_age(&model::waits(&landing.landed_at, now)).into_any_element(),
                    meta_most,
                    mono.clone(),
                    palette,
                    cx,
                );
                group = group.child(inset(row, stage.beads.len() + i));
            }
        }
        group.into_any_element()
    }

    /// One bead's row in its stage's group: its mark, its short id, its
    /// title, and at the right who works it with how long it has stood
    /// — the backlog's with the stage past it instead. A press shows
    /// the bead in the sidebar.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flow_bead_row(
        &self,
        model: &Model,
        flow: &Flow,
        stage: &FlowStage,
        bead: &FlowBead,
        now: &chrono::DateTime<chrono::Utc>,
        meta_most: Pixels,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let name = bead.bead.clone();
        let backlog = stage.stage == "backlog";
        let me = model.me();
        let you = !backlog && chip_you(bead, me, &model.on_you_beads(), model.waiting_too_old());
        let meta = match backlog {
            true => (
                next_stage(flow)
                    .map(|next| format!("→ {}", names::stage(&flow.stages, next)))
                    .unwrap_or_default(),
                None,
            ),
            false => {
                let mut parts = Vec::new();
                if !bead.worker.is_empty() {
                    parts.push(model.worked_by(bead));
                }
                if !bead.entered_stage_at.is_empty() {
                    let span = model::waits(&bead.entered_stage_at, now);
                    if !span.is_empty() {
                        parts.push(span);
                    }
                }
                // The row has one line: a remark that names the reader is
                // said in it, since their dot never stands without words.
                let remark = you_first(&bead.remark, me);
                let still = bead_waits(model, bead, Some(stage), you);
                let still = still.as_ref().map(|(words, you)| (words.as_str(), *you));
                let waits = match still {
                    // What else the yard remarks, such as that it is late, is
                    // said before that it waits for the reader.
                    Some(waits) if you && parts.is_empty() && !remark.is_empty() => {
                        parts.push(remark.clone());
                        Some(waits)
                    }
                    None if you => Some((remark.as_str(), true)),
                    // Why it stands still, in the yard's words. That it is late
                    // is no reason, and is said where nothing else is.
                    None if !remark.is_empty()
                        && (parts.is_empty() || !bead.working && !model::is_late(&remark)) =>
                    {
                        Some((remark.as_str(), false))
                    }
                    waits => waits,
                };
                waits_joined(parts, waits)
            }
        };
        let lamp = match backlog {
            true => "none",
            false if bead.working => "moving",
            false if you => "you",
            false => "none",
        };
        let mark = match backlog {
            true => Some(backlog_mark(palette).into_any_element()),
            false => lamp_dot(lamp, format!("flow mark {name}"), palette)
                .map(|dot| dot.into_any_element()),
        };
        let (title_at, meta_at) = (
            format!("flow row {name} title"),
            format!("flow row {name} meta"),
        );
        let row = self.flow_line(
            format!("flow row {name}"),
            &name,
            mark.unwrap_or_else(|| div().into_any_element()),
            text_measured(&title_at, bead.title.clone()),
            waits_text(&meta_at, meta, palette),
            meta_most,
            mono,
            palette,
            cx,
        );
        // A remark can be cut in the row's one line, and is whole here.
        let remark = you_first(&bead.remark, me);
        let tip = bead_tip(model, bead, Some(stage), None)
            .or_else(|| (!remark.is_empty()).then(|| tip_words(capital(&remark))));
        match tip {
            Some(tip) => tipped_row(row, &format!("flow row {name}"), tip),
            None => row,
        }
    }

    /// The row of one bead in a line's list, whatever brought it there: its
    /// mark, its short id, its title and what is said of it at the right, no
    /// wider than `meta_most` ([`flow_meta`]). A press shows the bead in the
    /// sidebar, and another shuts it.
    #[allow(clippy::too_many_arguments)]
    fn flow_line(
        &self,
        id: String,
        bead: &str,
        mark: AnyElement,
        title: AnyElement,
        meta: AnyElement,
        meta_most: Pixels,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let to = bead.to_string();
        let shown = self.drawer.as_deref() == Some(bead);
        let (title_at, meta_at) = (format!("{id} title"), format!("{id} meta"));
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .h(rems(2.5))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .when(shown, |row| row.text_color(palette.link))
            .hover(|style| style.text_color(palette.link))
            .on_click(
                cx.listener(move |this, _, window, cx| this.toggle_bead_sidebar(&to, window, cx)),
            )
            .child(
                div()
                    .w(px(14.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(mark),
            )
            .child(
                grown(FLOW_ID)
                    .flex_none()
                    .truncate()
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.faint)
                    .when_some(mono, |el, mono| el.font_family(mono))
                    .child(short_bead(bead)),
            )
            .child(
                div()
                    .debug_selector(move || title_at.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_BODY))
                    .child(title),
            )
            .child(
                div()
                    .debug_selector(move || meta_at.clone())
                    .min_w_0()
                    .max_w(meta_most)
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(meta),
            )
    }

    /// The depot's Elsewhere column: its head with its count, then its
    /// beads as cards, under the flows.
    pub(crate) fn elsewhere_column(
        &self,
        depot: &FlowDepot,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let now = self.dashboard.now().to_utc();
        let mut column = grown(LINE_COLUMN).flex_none().flex().flex_col();
        for bead in &depot.elsewhere {
            column = column.child(self.bead_card(bead, None, "", &now, mono.clone(), palette, cx));
        }
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .pt_2()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "elsewhere".to_string())
                            .text_size(rems(TYPE_SECTION))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Elsewhere"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "elsewhere count".to_string())
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .flex_none()
                            .child(bead_words(depot.elsewhere.len())),
                    ),
            )
            .child(column)
    }

    /// One flow's board: its stages in travel order as columns — the
    /// panel's track straightened — scrolling sideways past the pane's
    /// edge. The columns never fold: only the List's groups do
    /// (`flow_group`).
    pub(crate) fn flow_section(
        &self,
        model: &Model,
        flow: &Flow,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let on_you = model.on_you_beads();
        let mut columns = div()
            .id(SharedString::from(format!("columns {}", flow.name)))
            .debug_selector({
                let flow = flow.name.clone();
                move || format!("flow {flow}")
            })
            .overflow_x_scroll()
            .flex()
            .flex_row()
            // The first column's words stand at the pane's side, and the
            // columns run to its edge, so that one more is seen to follow.
            .px(px(PANE_SIDE - 8.));
        // The columns take horizontal moves alone and leave the
        // vertical ones to the list, for the same reason as the list.
        columns.style().restrict_scroll_to_axis = Some(true);
        for stage in &flow.stages {
            let lamp = stage_lamp(stage, &on_you, model.me(), model.waiting_too_old());
            columns = columns.child(match stage.stage.as_str() {
                "backlog" => self
                    .backlog_column(flow, stage, lamp, palette, cx)
                    .into_any_element(),
                _ => self
                    .stage_column(flow, stage, lamp, now, mono.clone(), palette, cx)
                    .into_any_element(),
            });
        }
        columns
    }

    /// One stage's column: its head (`column_head`), then one card per bead.
    /// The end of the flow lists under it what landed there in the trailing
    /// 24 hours; an empty stage's column is its head alone.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stage_column(
        &self,
        flow: &Flow,
        stage: &FlowStage,
        lamp: &'static str,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shown = names::stage(&flow.stages, &stage.stage);
        let mut column = column_head(flow, stage, lamp, palette);
        // What landed stands under the landed station alone — the
        // stage the list stands it under — and any other column
        // draws the stages' beads and nothing else.
        let landings = match Model::flow_has_landings_at(flow, &stage.stage) {
            true => flow.landings.as_slice(),
            false => &[],
        };
        for bead in &stage.beads {
            column = column.child(self.bead_card(
                bead,
                Some(stage),
                &shown,
                now,
                mono.clone(),
                palette,
                cx,
            ));
        }
        for landing in landings {
            column = column.child(self.landing_row(flow, stage, landing, now, palette, cx));
        }
        column
    }

    /// One bead that landed under the flow's landed stage: its title
    /// with its short id and how long ago it landed quiet under it, in
    /// the served order, newest first. A press opens the bead whole, as a
    /// card's does; the Bead call serves closed beads. Scoped to
    /// its column, as the column's own selectors are.
    pub(crate) fn landing_row(
        &self,
        flow: &Flow,
        stage: &FlowStage,
        landing: &FlowLanding,
        now: &chrono::DateTime<chrono::Utc>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bead = landing.bead.clone();
        let to = landing.bead.clone();
        let scope = format!("{} {} {bead}", flow.name, stage.stage);
        let (title_at, meta_at) = (
            format!("landing title {scope}"),
            format!("landing meta {scope}"),
        );
        let meta = [
            short_bead(&landing.bead),
            landed_age(&model::waits(&landing.landed_at, now)),
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        column_press(format!("landing {scope}"), palette)
            .mt_1()
            .on_click(
                cx.listener(move |this, _, window, cx| this.toggle_bead_sidebar(&to, window, cx)),
            )
            .child(
                div()
                    .debug_selector(move || title_at.clone())
                    .truncate()
                    .text_size(rems(TYPE_BODY))
                    .child(landing.title.clone()),
            )
            .child(
                div()
                    .debug_selector(move || meta_at.clone())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(meta),
            )
    }

    /// One flow's backlog column: its head, then its count with the
    /// first titles as plain rows and "+N more" past them. A press on a title
    /// opens its bead.
    pub(crate) fn backlog_column(
        &self,
        flow: &Flow,
        stage: &FlowStage,
        lamp: &'static str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let quiet = |at: String, words: String| {
            div()
                .debug_selector(move || at.clone())
                .pt_2()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        let mut column = column_head(flow, stage, lamp, palette);
        if !stage.beads.is_empty() {
            column = column.child(quiet(
                format!("column {} backlog count", flow.name),
                waiting_words(stage.beads.len()),
            ));
        }
        for bead in stage.beads.iter().take(BACKLOG_TITLES) {
            let to = bead.bead.clone();
            column = column.child(
                column_press(format!("backlog title {}", bead.bead), palette)
                    .truncate()
                    .text_size(rems(TYPE_META))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.toggle_bead_sidebar(&to, window, cx)
                    }))
                    .child(bead.title.clone()),
            );
        }
        let rest = stage.beads.len().saturating_sub(BACKLOG_TITLES);
        if rest > 0 {
            column = column.child(quiet(
                format!("backlog more {}", flow.name),
                format!("+{rest} more"),
            ));
        }
        column
    }

    /// One bead's card in a stage column or the Elsewhere column: the
    /// short id, with the accent's dot where it waits for the reader, and the
    /// title, then who works it, how long it has stood at its stage and that
    /// it waits for the reader or for an agent, each where it holds,
    /// the expected arrival in mono, and the remark in its tone.
    /// `stage` is where it stands, called `shown`; Elsewhere's cards stand in none,
    /// and read `elsewhere card` for the tests where a stage's reads
    /// `card`. A press opens the bead's details, and under the pointer a
    /// worked card says which session works it, with its group, kind and
    /// model.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bead_card(
        &self,
        row: &FlowBead,
        stage: Option<&FlowStage>,
        shown: &str,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let which = match stage {
            Some(_) => "card",
            None => "elsewhere card",
        };
        let bead = row.bead.clone();
        let (to, on_board) = (row.bead.clone(), stage.is_some());
        let model = self.model.as_ref();
        let tip = model.and_then(|model| match who_words(model, row) {
            Some((who, _)) => Some(tip_words(who)),
            None => bead_tip(model, row, stage, None),
        });
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let color = remark_color(&row.remark, &row.tone, &row.held_by, me, palette);
        let you = self
            .model
            .as_ref()
            .is_some_and(|model| chip_you(row, me, &model.on_you_beads(), model.waiting_too_old()));
        let mut meta = Vec::new();
        if !row.worker.is_empty() {
            let away = model.and_then(|model| model.away_words(row));
            meta.push(away.unwrap_or_else(|| format!("worked by {}", row.worker)));
        }
        if stage.is_some()
            && !row.entered_stage_at.is_empty()
            && let Some(age) = stage_age(&row.entered_stage_at, shown, now)
        {
            meta.push(age);
        }
        let waits = model.and_then(|model| bead_waits(model, row, stage, you));
        let waits = waits.as_ref().map(|(words, you)| (words.as_str(), *you));
        let meta = waits_joined(meta, waits);
        // One line of the card, named for the tests by the part it is.
        let line = |part: &str| {
            let at = format!("{which} {part} {bead}");
            div()
                .debug_selector(move || at.clone())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
        };
        let part = |part: &str, words: String| line(part).child(words);
        let id = format!("{which} {bead}");
        let card = div()
            .id(SharedString::from(id.clone()))
            .debug_selector({
                let id = id.clone();
                move || id.clone()
            })
            .mt_2()
            .px_2p5()
            .py_2()
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_col()
            .gap_1()
            .hover(|style| style.bg(veiled(palette.under_pointer(false), palette.raised)))
            .active(|style| style.bg(palette.open))
            .on_click(cx.listener(move |this, _, window, cx| {
                // Beside its own board a bead is shown in the sidebar.
                match on_board {
                    true => this.toggle_bead_sidebar(&to, window, cx),
                    false => this.open_line_bead(to.clone(), window, cx),
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .when(you, |el| {
                        el.children(lamp_dot("you", format!("{which} mark {bead}"), palette))
                    })
                    .child(
                        div()
                            .text_size(rems(TYPE_CODE))
                            .text_color(palette.faint)
                            .when_some(mono.clone(), |el, mono| el.font_family(mono))
                            .child(short_bead(&row.bead)),
                    ),
            )
            .child(
                part("title", row.title.clone())
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.text),
            )
            .when(!meta.0.is_empty(), |el| {
                let at = format!("{which} meta {bead}");
                el.child(line("meta").child(waits_text(&at, meta, palette)))
            })
            .when(row.expected != "—", |el| {
                el.child(
                    part("expected", row.expected.clone())
                        .when_some(mono, |el, mono| el.font_family(mono)),
                )
            })
            .when(!row.remark.is_empty(), |el| {
                el.child(part("remark", you_first(&row.remark, me)).text_color(color))
            });
        match tip {
            Some(tip) => tipped_row(card, &id, tip),
            None => card,
        }
    }

    /// One bead travelling with no flow: the title over its id and how it
    /// stands, and when it is expected at the row's end. A press opens the
    /// details.
    pub(crate) fn no_line_bead_row(
        &self,
        row: &FlowBead,
        first: bool,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bead = row.bead.clone();
        let sel = Selected::Bead(row.bead.clone());
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let color = remark_color(&row.remark, &row.tone, &row.held_by, me, palette);
        let at = |part: &str| {
            let at = format!("no line bead {part} {bead}");
            div().debug_selector(move || at.clone())
        };
        group_row(format!("no line bead {bead}"), first, palette)
            .hover(|style| style.bg(palette.under_pointer(false)))
            .active(|style| style.bg(palette.open))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        at("title")
                            .truncate()
                            .text_size(rems(TYPE_BODY))
                            .child(row.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(rems(TYPE_META))
                            .child(
                                at("sub")
                                    .min_w_0()
                                    .truncate()
                                    .text_color(palette.faint)
                                    .child(bead.clone()),
                            )
                            .when(!row.remark.is_empty(), |el| {
                                el.child(at("remark").flex_none().text_color(color).child(
                                    text_measured(
                                        &format!("no line bead remark {}", row.bead),
                                        format!("· {}", you_first(&row.remark, me)),
                                    ),
                                ))
                            }),
                    ),
            )
            .child(
                at("time")
                    .flex_none()
                    .text_size(rems(TYPE_CODE))
                    .text_color(match row.expected.as_str() {
                        "—" => palette.faint,
                        _ => palette.text,
                    })
                    .when_some(mono, |el, mono| el.font_family(mono))
                    .child(row.expected.clone()),
            )
            .children(self.assign_button(
                format!("no line assign {bead}"),
                ASSIGN,
                vec![bead.clone()],
                cx,
            ))
    }

    /// The beads travelling with no flow: a plain list, newest change
    /// first, each row the title with the expected arrival and remark.
    /// No flows, no stages, no lamps, because a bead with no depot
    /// travels no flow.
    pub(crate) fn talk_no_line(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut head = pane_head("no line", model::NO_FLOW, palette).side(LINES_SIDE);
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
        }
        let beads: Vec<String> = (model.unassigned().iter())
            .map(|bead| bead.bead.clone())
            .collect();
        if beads.len() > 1
            && let Some(all) =
                self.assign_button("no line assign all".into(), ASSIGN_ALL, beads, cx)
        {
            head = head.trail(all);
        }
        let mono = select::mono(cx);
        let page = page_scroll("no line", &self.decision);
        let page = if model.unassigned().is_empty() {
            page.child(nothing_under_way(palette))
        } else {
            let mut rows = group("no line rows", palette);
            for (at, row) in model.unassigned().iter().enumerate() {
                rows = rows.child(self.no_line_bead_row(row, at == 0, mono.clone(), palette, cx));
            }
            page.child(page_rows().child(measure(TABLE_MAX, false, rows)))
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(head)
            .children(self.lead_status(palette, cx))
            .child(page)
    }
}
