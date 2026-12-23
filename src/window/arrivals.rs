//! The timetable's views: the arrivals pane with its panel of
//! tracks and departures board, the lines' flows, and the beads that
//! travel with no line.

use std::collections::HashSet;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, MouseButton, ScrollHandle, SharedString, Stateful,
    Window, div, prelude::*, px, relative, rems, rgba,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, IconName};

use super::Footplate;
use super::ask::{fold_head, section_head};
use super::build::{NEW_LINE, NEW_LINE_KEY, first_line_depot, flowless};
use super::chrome::row_shell;
use super::metrics::{
    BACKLOG_TITLES, BoardColumns, CONTROL_H, CONTROL_ROW_H, FLOW_ID, GROUP_GAP, HEAD_INSET,
    LINE_COLUMN, LINE_DOTS, LINE_HEAD, PANE_SIDE, QUIET_NAME, RADIUS_CONTROL, ROW_LAMP,
    ROW_LAMP_GAP, ROW_MARK, ROW_ONE, ROW_TWO, SUB_ROW_INDENT, TABLE_MAX, TRACK_MARK, TRACK_STATION,
    board_columns, build_room, flow_head_fits, flow_strip_overflows, grown,
    panel_head_backlog_fits, panel_head_chip_fits, segments_overflow, track_overflows, words_wide,
};
use super::panel::{
    buffer_stop, column_rule, fault_line, lines_too_old, panel_card, panel_stage_name, waits_head,
};
use super::screen::screen_control;
use super::ui::{
    Choice, MarkShape, Picker, SEARCH_AT, Tip, button_bezel, button_plain, empty_state,
    fold_chevron, group, group_row, in_row, measure, outcome_glyph, pane_head, segmented,
    select as kit_select, status_mark, text_measured, text_measured_in, tip_of, tip_words, tipped,
    tipped_row, track_glyph_at,
};
use super::words::{
    backlog_words, bead_waits, bead_words, chip_you, decide_move_words, depot_lamp,
    flow_kind_words, flow_origin_words, flow_path, flow_row_words, flow_status, headcode_color,
    lamp_dot, landed_age, line_counts, moving_quiet_words, moving_tip, next_stage, node_words,
    on_you_words, panel_beads, remark_color, stage_group_words, stage_lamp, stage_state,
    station_node, waiting_words, worker_words, your_turn_tip,
};
use crate::api::{Arrival, Flow, FlowBead, FlowDepot, FlowLanding, FlowStage};
use crate::model::{
    self, FlowView, Mode, Model, OverviewFilter, Selected, short_bead, stage_age, you_first,
};
use crate::select;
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
    let tip = tip_words("A flow is the way a bead goes, stage by stage.");
    match flow_origin_words(flow) {
        about if about.is_empty() => tip,
        about => tip.help(about),
    }
}

/// What a stage's head says under the pointer: what a stage is, then
/// `about` it.
fn stage_tip(about: String) -> Tip {
    let tip = tip_words("A stage is one step of a flow, worked by one group.");
    match about.is_empty() {
        true => tip,
        false => tip.help(about),
    }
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

/// What a stage's tip says after what a stage is: what its mark means, then
/// its group with what it waits for.
fn stage_about(model: &Model, stage: &FlowStage) -> String {
    let (on_you, me, old) = (model.on_you_beads(), model.me(), model.waiting_too_old());
    let words = node_words(station_node(stage, &on_you, me, old));
    match stage.terminal {
        true => words.to_string(),
        false => format!("{words} {}", stage_group_words(stage)),
    }
}

/// What stands at the trailing edge of a row that scrolls sideways past it:
/// a ›, and for a track the piece of its line before it (`tie`).
fn overflow_mark(tie: bool, palette: Palette) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .when(tie, |el| {
            el.child(
                div()
                    .w(px(20.))
                    .h(px(2.))
                    .flex_none()
                    .rounded_full()
                    .bg(palette.strong),
            )
        })
        .child(
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child("›"),
        )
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

/// The room a mark has at the start of a row of a flow's list, so that the
/// words after it stand in one line whether there is a mark or none.
fn mark_room(mark: Option<AnyElement>) -> Div {
    div()
        .flex_none()
        .w(px(ROW_MARK))
        .flex()
        .items_center()
        .justify_center()
        .children(mark)
}

/// The mark of what waits in a backlog: a ring.
fn backlog_mark(palette: Palette) -> Div {
    status_mark(MarkShape::Ring, palette.disabled, palette)
}

/// A row of a flow's list: its words at the pane's side, with no line under
/// it, and a press that shows.
fn flow_row_shell(id: String, palette: Palette) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .mx(px(PANE_SIDE - 8.))
        .px_2()
        .min_h(px(ROW_ONE))
        .rounded(px(RADIUS_CONTROL))
        .flex()
        .flex_row()
        .items_center()
        .gap_2p5()
        .hover(|style| style.bg(palette.under_pointer(false)))
        .active(|style| style.bg(palette.pressed))
}

/// The head of a group of those rows, which folds it.
fn flow_head_row(id: String, palette: Palette) -> Stateful<Div> {
    flow_row_shell(id, palette).mt_3()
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
        .active(|style| style.bg(palette.pressed))
}

/// A stage's column on a flow's board with its head: its name with its lamp,
/// its group's words under it, or the buffer stop at the end of the flow, and
/// the track as the head's rule. The heads are as high as each other, their
/// words at the foot, so that the rules stand level across the columns.
fn column_head(flow: &Flow, stage: &FlowStage, lamp: &'static str, palette: Palette) -> Div {
    let at = format!("column {} {}", flow.name, stage.stage);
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
                .child(stage.stage.clone()),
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
                        stage_tip(String::new()),
                    ))
                    .child(words),
            ),
        )
        .child(column_rule(lamp, stage.human, palette).debug_selector(of("rule")))
}

/// The one-line row of the panel's groups: a quiet flow, or Elsewhere.
fn quiet_row(row: Stateful<Div>, palette: Palette) -> Stateful<Div> {
    row.min_h(px(BOARD_ROW))
        .hover(|style| style.bg(palette.under_pointer(false)))
        .active(|style| style.bg(palette.pressed))
}

/// The name such a row starts with, in the width all of them share.
fn quiet_name(name: String) -> Div {
    grown(QUIET_NAME)
        .flex_none()
        .truncate()
        .overflow_hidden()
        .text_size(rems(TYPE_LABEL))
        .child(name)
}

/// A row of the arrivals board on one line, in pixels at the least.
const BOARD_ROW: f32 = 36.;
/// The room Screen takes after a status, its gap with it, in pixels at the
/// usual text size.
const BOARD_SCREEN: f32 = 60.;

/// What one row of Lines' column holds, in the shape every list's row has:
/// the lamp's room at its left (a mark where it has a state), its name at
/// the label size with a count or a few words at its right where it has any,
/// in their colour, and a quiet line under the name where it has one.
fn lines_row(
    lamp: Option<AnyElement>,
    name: String,
    right: Option<(String, gpui::Rgba)>,
    sub: Option<AnyElement>,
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
            .flex_col()
            .child(
                div()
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
                    .children(right.map(|(right, color)| {
                        div()
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(color)
                            .child(right)
                    })),
            )
            .children(sub)
            .into_any_element(),
    ]
}

/// The parts of a flow's row under its name, the reader's own in the accent.
fn flow_row_sub(parts: Vec<(String, bool)>, palette: Palette) -> Option<AnyElement> {
    if parts.is_empty() {
        return None;
    }
    let mut line = div()
        .flex()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint);
    for (at, (words, yours)) in parts.into_iter().enumerate() {
        if at > 0 {
            line = line.child(div().flex_none().child(" \u{b7} "));
        }
        line = line.child(
            div()
                .min_w_0()
                .truncate()
                .when(yours, |el| el.flex_none().text_color(palette.text_accent))
                .child(words),
        );
    }
    Some(line.into_any_element())
}

/// A count at a row's right: the number quiet, or nothing at none.
fn count_right(count: usize, palette: Palette) -> Option<(String, gpui::Rgba)> {
    (count > 0).then(|| (count.to_string(), palette.faint))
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
        self.change(cx, |m| {
            m.set_departures(departures);
            Vec::new()
        });
    }

    /// A head pill on the Overview picks what the panel keeps; `None`
    /// brings every flow back.
    pub(crate) fn set_overview_filter(
        &mut self,
        filter: Option<OverviewFilter>,
        cx: &mut Context<Self>,
    ) {
        self.change(cx, |m| {
            m.set_overview_filter(filter);
            Vec::new()
        });
    }

    /// The flow list's empty fold sets whether its empty stages stand
    /// unfolded under it.
    pub(crate) fn toggle_empty_stages(
        &mut self,
        depot: &str,
        name: &str,
        flow_type: &str,
        cx: &mut Context<Self>,
    ) {
        let (depot, name, flow_type) = (depot.to_string(), name.to_string(), flow_type.to_string());
        self.change(cx, |m| {
            m.toggle_empty_stages(&depot, &name, &flow_type);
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

    /// The timetable's list: the whole yard's two views, then the depots with
    /// beads, the open one with its flows under it, No flow while beads
    /// travel with none, and the quiet depots folded under Quiet depots.
    pub(crate) fn list_timetable(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut body = self.list_body();
        // The whole yard's two views stand first, under no head: Depots heads
        // the rest.
        body = body.child(self.arrivals_tree_row(model, palette, cx));
        body = body.child(self.eta_tree_row(model, palette, cx));
        let active: Vec<&FlowDepot> = model
            .depots()
            .iter()
            .filter(|depot| depot.travelling > 0)
            .collect();
        let plus = self.depots_plus(cx);
        if !active.is_empty() || !model.unassigned().is_empty() || plus.is_some() {
            body = body.child(depots_head(plus, palette));
        }
        // Each depot one row; the open one with its flows under it.
        for depot in active {
            body = body.child(self.depot_tree_row(model, depot, palette, cx));
            body = body.children(self.open_depot_flows(model, depot, palette, cx));
        }
        if !model.unassigned().is_empty() {
            body = body.child(self.no_flow_tree_row(model, palette, cx));
        }
        let quiet = model.quiet_rows();
        if !quiet.is_empty() {
            let open = model.quiet_expanded();
            body = body.child(
                fold_head(
                    "quiet",
                    "Quiet depots",
                    "Quiet Depots",
                    quiet.len().to_string(),
                    open,
                    palette,
                )
                .debug_selector(|| "quiet".to_string())
                .on_click(cx.listener(|this, _, _, cx| this.toggle_quiet(cx))),
            );
            if open {
                for row in quiet {
                    let Some(depot) = model.depot(&row.name) else {
                        continue;
                    };
                    body = body.child(self.quiet_tree_row(model, depot, palette, cx));
                    body = body.children(self.open_depot_flows(model, depot, palette, cx));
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

    /// Whether the depot stands open in the list, its flows under it: its
    /// page, one of its flows, or a bead opened from its page.
    fn depot_open(model: &Model, depot: &str) -> bool {
        Self::depot_chosen(model, depot)
            || matches!(model.selected(), Some(Selected::Flow(name, _, _)) if name == depot)
    }

    /// A flow's name, disambiguated where its depot serves that name
    /// for more than one type. An empty type is the depot's own flow.
    pub(super) fn flow_label(depot: &FlowDepot, flow: &Flow) -> String {
        let same_name = depot
            .flows
            .iter()
            .filter(|other| other.name == flow.name)
            .count()
            > 1;
        if !same_name {
            return flow.name.clone();
        }
        let kind = match flow.flow_type.is_empty() {
            true => "depot flow".to_string(),
            false => format!("type {}", flow.flow_type),
        };
        format!("{} · {kind}", flow.name)
    }

    /// A flow's element id includes its type: a depot can serve two
    /// flows with the same name.
    fn flow_element_id(kind: &str, depot: &FlowDepot, flow: &Flow) -> SharedString {
        SharedString::from(format!(
            "{kind} {:?} {:?} {:?}",
            depot.name, flow.name, flow.flow_type
        ))
    }

    /// The Overview row of the list: every depot's moving flows as tracks,
    /// with the yard-wide travelling total at its right. It stands open for
    /// a travelling bead opened from it too, which has no row of its own.
    /// (Its selector stays `row arrivals`, the selection it opens.)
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
                "Overview".to_string(),
                count_right(model.travelling(), palette),
                None,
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
            .children(lines_row(None, "Arrivals".to_string(), None, None));
        tipped_row(row, "row arrivals board", tip_words(Self::ETA_TIP))
    }

    /// One depot's tree row: its lamp, its name, and at the right how many
    /// wait for the reader in the accent, else how many are under way. What
    /// its flows do stands in its tooltip and in the flows' own rows. It
    /// opens the depot's page.
    pub(crate) fn depot_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let right = match model.depot_on_you(&depot.name) {
            0 => count_right(depot.travelling, palette),
            on_you => Some((on_you_words(on_you), palette.text_accent)),
        };
        let mut about = model
            .line_rows()
            .iter()
            .find(|row| row.name == depot.name)
            .map(|row| row.line.clone())
            .unwrap_or_default();
        if let Some(flows) = moving_quiet_words(
            Model::moving_flows(depot).len(),
            Model::quiet_flows(depot).len(),
        ) {
            if !about.is_empty() {
                about.push_str(" \u{b7} ");
            }
            about.push_str(&flows);
        }
        let on_you_beads = model.on_you_beads();
        let me = model.me();
        let waiting_too_old = model.waiting_too_old();
        let lamp = lamp_dot(
            depot_lamp(depot, &on_you_beads, me, waiting_too_old),
            format!("row lamp {}", depot.name),
            palette,
        );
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
                right,
                None,
            ));
        tipped_row(row, &selector, tip_of(depot.name.clone(), None).help(about))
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
                count_right(model.unassigned().len(), palette),
                None,
            ));
        tipped_row(
            row,
            &selector,
            tip_words("Beads that are under way with no stages to pass."),
        )
    }

    /// The flows of the depot that stands open (its page, one of its
    /// flows or a bead opened from them), each a row
    /// under its own, indented: the moving ones first, then the quiet ones.
    /// A depot not open has none under it, so the list stays one row a
    /// depot while the open one shows its lines.
    pub(super) fn open_depot_flows(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !Self::depot_open(model, &depot.name) {
            return Vec::new();
        }
        Model::moving_flows(depot)
            .into_iter()
            .map(|flow| (flow, false))
            .chain(
                Model::quiet_flows(depot)
                    .into_iter()
                    .map(|flow| (flow, true)),
            )
            .map(|(flow, quiet)| {
                self.flow_tree_row(model, depot, flow, quiet, palette, cx)
                    .into_any_element()
            })
            .collect()
    }

    /// One flow's row under its open depot's: its mark (none on a quiet
    /// flow), its name with how many are under way at its right, and under it
    /// how many wait for the reader and how many are worked, or a quiet
    /// flow's backlog. It opens the flow, and stands open while the flow or a
    /// bead opened from it does.
    fn flow_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        flow: &Flow,
        quiet: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let on_you = model.flow_on_you(&depot.name, &flow.name, &flow.flow_type);
        let on_you_beads = model.on_you_beads();
        let counts = line_counts(flow, &on_you_beads, model.me(), model.waiting_too_old());
        let label = Self::flow_label(depot, flow);
        let lamp = (!quiet)
            .then(|| {
                lamp_dot(
                    counts.lamp,
                    format!("flow lamp {} {label}", depot.name),
                    palette,
                )
            })
            .flatten();
        let sub = flow_row_sub(
            flow_row_words(on_you, counts.working, counts.backlog, quiet),
            palette,
        );
        let back = Selected::Flow(
            depot.name.clone(),
            flow.name.clone(),
            flow.flow_type.clone(),
        );
        let open = model.selected() == Some(&back)
            || matches!(model.selected(), Some(Selected::Bead(_))) && model.bead_back() == back;
        let selector = format!("flow row {} {label}", depot.name);
        let row = self
            .tree_row(selector.clone(), back, open, palette, cx)
            .pl(px(SUB_ROW_INDENT))
            .when(sub.is_some(), |el| el.min_h(px(ROW_TWO)))
            .children(lines_row(
                lamp.map(IntoElement::into_any_element),
                label,
                count_right(Model::flow_travelling(flow), palette),
                sub,
            ));
        tipped_row(row, &selector, flow_tip(flow))
    }

    /// One quiet depot's tree row under the Quiet depots head: its name
    /// with its backlog where any waits. It opens the depot's page.
    pub(crate) fn quiet_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let right = match Model::depot_backlog(depot) {
            0 => None,
            backlog => Some((backlog_words(backlog), palette.faint)),
        };
        self.tree_row(
            format!("row {}", depot.name),
            Selected::Line(depot.name.clone()),
            Self::depot_chosen(model, &depot.name),
            palette,
            cx,
        )
        .children(lines_row(None, depot.name.clone(), right, None))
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
            .and_then(|(found, _)| worker_words(found).map(|(tip, _)| tip));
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
        let stage = cell("platform", row.platform.clone());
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
            .active(|style| style.bg(palette.pressed))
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
    pub(crate) const ARRIVALS_TIP: &str =
        "Every depot's flows, with the beads on their way through them.";

    /// What the Arrivals row says under the pointer.
    pub(crate) const ETA_TIP: &str = "The beads under way, by when each is expected.";

    /// The arrivals pane: the panel of tracks, or the arrivals board where
    /// that row of the list is the open one. The head carries the panel's
    /// filters where the panel stands. The form of the yard's first line stands
    /// in the panel's place.
    pub(crate) fn talk_arrivals(
        &self,
        model: &Model,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let head = self.arrivals_head(model, pane_width, rem, palette, cx);
        let body = match (self.new_line_form(), model.departures()) {
            (Some(form), _) => page_scroll("first line form", &self.decision)
                .child(self.build_new_line_block(model, form, pane_width, palette, cx))
                .into_any_element(),
            (None, true) => self
                .departures_board(model, pane_width, rem, palette, cx)
                .into_any_element(),
            (None, false) => self
                .panel(model, pane_width, rem, palette, cx)
                .into_any_element(),
        };
        pane.child(head)
            .children(self.lead_status(palette, cx))
            .child(body)
    }

    /// The arrivals pane's head: its title, and over the panel a second row
    /// with what narrows it.
    pub(crate) fn arrivals_head(
        &self,
        model: &Model,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // The view names itself: the tracks of every depot, or the board of
        // when each bead is expected.
        let title = match model.departures() {
            false => "Overview",
            true => "Arrivals",
        };
        let mut head = pane_head("arrivals", title, palette);
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
        }
        // The form of a new line has the panel's place, and nothing to filter.
        let filters = (self.new_line_form().is_none())
            .then(|| self.panel_stats(model, pane_width, rem, palette, cx));
        match filters.flatten() {
            Some(filters) => head.second(filters),
            None => head,
        }
    }

    /// What narrows the panel in place to the flows with a matching bead:
    /// every bead under way, those that move, that wait for the reader, that
    /// are held and that are late, each with how many there are. One with
    /// none is not there, unless it is the picked one, so that a filter is
    /// never on unseen; a press on the picked one brings every flow back.
    /// None opens anything: Decide stays the place to act. Never on the
    /// arrivals board, whose banner counts the waits, nor where nothing is
    /// under way. Where the pane cannot hold them all they scroll, and a ›
    /// after them says that more follow.
    pub(crate) fn panel_stats(
        &self,
        model: &Model,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let stats = model.overview_stats();
        let picked = model.overview_filter();
        if model.departures() || (stats.in_transit == 0 && picked.is_none()) {
            return None;
        }
        let split = model.working_split();
        type Pill = (
            &'static str,
            &'static str,
            Option<OverviewFilter>,
            usize,
            Option<String>,
        );
        let all: [Pill; 5] = [
            ("stat transit", "All", None, stats.in_transit, None),
            (
                "stat moving",
                "Moving",
                Some(OverviewFilter::Moving),
                stats.moving,
                moving_tip(stats.moving, &split),
            ),
            (
                "stat turn",
                "Waiting for You",
                Some(OverviewFilter::YourTurn),
                stats.your_turn,
                match stats.your_turn {
                    0 => None,
                    _ => your_turn_tip(model.waiting_too_old(), stats.to_decide, stats.to_move),
                },
            ),
            (
                "stat held",
                "Held",
                Some(OverviewFilter::Held),
                stats.held,
                None,
            ),
            (
                "stat late",
                "Late",
                Some(OverviewFilter::Late),
                stats.late,
                None,
            ),
        ];
        let shown: Vec<_> = all
            .into_iter()
            .filter(|(_, _, filter, count, _)| filter.is_none() || *count > 0 || picked == *filter)
            .collect();
        let labels: Vec<String> = shown
            .iter()
            .map(|(_, title, _, count, _)| match count {
                0 => title.to_string(),
                count => format!("{title} {count}"),
            })
            .collect();
        let segments: Vec<(&str, &str, Option<Tip>)> = shown
            .iter()
            .zip(&labels)
            .map(|((id, _, _, _, tip), label)| (*id, label.as_str(), tip.clone().map(tip_words)))
            .collect();
        let chosen = shown
            .iter()
            .position(|(_, _, filter, _, _)| *filter == picked)
            .unwrap_or(0);
        let filters: Vec<Option<OverviewFilter>> =
            shown.iter().map(|(_, _, filter, _, _)| *filter).collect();
        // The picked one says so to a test as well as to the eye.
        let picked_is = format!("{} picked", shown[chosen].0);
        let on = cx.listener(move |this, at: &usize, _, cx| {
            let to = filters.get(*at).copied().flatten();
            let to = match to == picked {
                true => None,
                false => to,
            };
            this.set_overview_filter(to, cx)
        });
        let chars: Vec<usize> = labels.iter().map(|label| label.chars().count()).collect();
        let more = segments_overflow(pane_width, rem, &chars);
        Some(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .child(
                    // At the window's floor the last of them scroll into view.
                    div()
                        .id("panel stats")
                        .debug_selector(|| "panel stats".to_string())
                        .min_w_0()
                        .overflow_x_scroll()
                        .child(
                            div()
                                .debug_selector(move || picked_is.clone())
                                .child(segmented("panel filters", &segments, chosen, on)),
                        ),
                )
                .when(more, |el| {
                    el.child(
                        overflow_mark(false, palette)
                            .pl_2()
                            .debug_selector(|| "panel stats more".to_string()),
                    )
                }),
        )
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
            longest("Stage", &|row| row.platform.chars().count()),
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
    /// flow a track of stages with its beads' chips on them, each quiet flow
    /// one line of its path — and the beads with no flow in their own
    /// section. What a stage's mark means is said by the stage under the
    /// pointer. The panel scrolls down over the sections; a track scrolls
    /// sideways past the pane's edge.
    pub(crate) fn panel(
        &self,
        model: &Model,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mono = select::mono(cx);
        let page = page_scroll("panel", &self.decision).debug_selector(|| "panel".to_string());
        let mut body = page_rows().gap(px(GROUP_GAP));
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
                rem,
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
        match filter {
            // Nothing the filter keeps is said, so that a filter is never on
            // unseen.
            Some(filter) if !matched => {
                body = body.child(
                    div()
                        .debug_selector(|| "panel filtered empty".to_string())
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(format!("Nothing is {}.", filter.words())),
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
    /// could not be read, one track per moving flow in the served order, its
    /// quiet flows a line each, and its Elsewhere beads' line where beads
    /// stand in no stage of its flows. The head opens the depot's page; on
    /// that page (`headed` false) the section stands with no head, and its
    /// Elsewhere beads stand each as a card. The rows never shrink: squeezed,
    /// their cards would spill over the next row, so the panel scrolls
    /// instead. With the Overview's `filter` on, only the tracks with a
    /// matching bead stand, whole, with no quiet flows, and the Elsewhere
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
        rem: f32,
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
                    div().flex().child(
                        div()
                            .id(SharedString::from(format!("panel depot {}", depot.name)))
                            .debug_selector({
                                let depot = depot.name.clone();
                                move || format!("panel depot {depot}")
                            })
                            // Its words stand over the cards' edge, and its
                            // press has room around them.
                            .mx(px(-6.))
                            .px(px(6.))
                            .py_0p5()
                            .min_w_0()
                            .rounded(px(RADIUS_CONTROL))
                            .hover(|style| style.bg(palette.under_pointer(false)))
                            .active(|style| style.bg(palette.pressed))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select(to.clone(), window, cx)
                            }))
                            .truncate()
                            .text_size(rems(TYPE_SECTION))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(depot.name.clone()),
                    ),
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
        for flow in Model::moving_flows(depot)
            .into_iter()
            .filter(|flow| filter.is_none_or(|filter| model.flow_matches(flow, filter)))
        {
            section = section.child(self.panel_track(
                model,
                depot,
                flow,
                mono.clone(),
                pane_width,
                rem,
                palette,
                cx,
            ));
        }
        let quiet = Model::quiet_flows(depot);
        if !quiet.is_empty() && filter.is_none() {
            section = section.child(self.panel_quiet_flows(depot, quiet, palette, cx));
        }
        // Its beads in no stage of its flows: one line that opens the depot
        // on the Overview, and on the depot's own page each a card.
        if !depot.elsewhere.is_empty()
            && filter.is_none_or(|filter| model.any_matches(&depot.elsewhere, filter))
        {
            section = section.child(match headed {
                true => self.panel_elsewhere(depot, palette, cx).into_any_element(),
                false => self
                    .elsewhere_column(depot, &chrono::Utc::now(), mono.clone(), palette, cx)
                    .into_any_element(),
            });
        }
        section
    }

    /// One moving flow's track, a card of its own: its head above a
    /// station per stage but the backlog's, left to right in travel
    /// order, with the beads' chips on their stations. The head opens
    /// the flow.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn panel_track(
        &self,
        model: &Model,
        depot: &FlowDepot,
        flow: &Flow,
        mono: Option<SharedString>,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let on_you = model.flow_on_you(&depot.name, &flow.name, &flow.flow_type);
        let selector = format!("{} {}", depot.name, Self::flow_label(depot, flow));
        let mut stations = div()
            .id(Self::flow_element_id("panel stations", depot, flow))
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .overflow_x_scroll();
        let stages: Vec<&FlowStage> = flow
            .stages
            .iter()
            .filter(|stage| stage.stage != "backlog")
            .collect();
        let last = stages.len().saturating_sub(1);
        // On the depot's own page: the Overview is for reading.
        let own = matches!(model.selected(), Some(Selected::Line(_)));
        let dots = (own.then(|| self.line_dots(&depot.name, flow, cx))).flatten();
        for (at, stage) in stages.iter().enumerate() {
            stations = stations.child(self.panel_station(
                model,
                depot,
                flow,
                stage,
                at == 0,
                at == last,
                mono.clone(),
                palette,
                cx,
            ));
        }
        panel_card(palette)
            .id(Self::flow_element_id("panel track", depot, flow))
            .debug_selector({
                let selector = selector.clone();
                move || format!("panel track {selector}")
            })
            .map(|card| self.line_pressed(card, &depot.name, flow, cx))
            .child(match dots {
                // The ⋯ has its room beside the head, whose words give way.
                Some(dots) => div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(self.panel_track_head(
                        depot,
                        flow,
                        on_you,
                        pane_width - LINE_DOTS * rem / 16.,
                        rem,
                        palette,
                        cx,
                    )))
                    .child(dots)
                    .into_any_element(),
                None => self
                    .panel_track_head(depot, flow, on_you, pane_width, rem, palette, cx)
                    .into_any_element(),
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_start()
                    .child(stations)
                    .when(track_overflows(pane_width, rem, stages.len()), |el| {
                        el.child(
                            // Level with the track's line through its marks.
                            overflow_mark(true, palette)
                                .h(px(TRACK_MARK))
                                .debug_selector(move || format!("panel track more {selector}")),
                        )
                    }),
            )
    }

    /// One track's head above its stages: the flow's name, its type or its
    /// source where that is not the yard's own, and at the right who the flow
    /// waits for with its backlog where it has one and the name keeps its room
    /// beside it (`panel_head_backlog_fits`). It opens the flow. The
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
        let chip = flow_kind_words(flow);
        let (status, tone) = flow_status(flow, on_you);
        let color = match tone {
            "you" => palette.text_accent,
            _ => palette.faint,
        };
        let name_len = flow.name.chars().count();
        let backlog = match model::backlog_count(flow) {
            0 => String::new(),
            backlog => backlog_words(backlog),
        };
        let backlog = match panel_head_backlog_fits(
            pane_width,
            rem,
            name_len,
            status.chars().count(),
            backlog.chars().count(),
        ) {
            true => backlog,
            false => String::new(),
        };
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
            .mx(px(-8.))
            .px_2()
            .py_1()
            .mb_2()
            .rounded(px(RADIUS_CONTROL))
            .flex()
            .flex_row()
            .items_baseline()
            .gap_2()
            .hover(|style| style.bg(palette.under_pointer(false)))
            .active(|style| style.bg(palette.pressed))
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
                    .text_size(rems(TYPE_LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text_measured(&name_selector, flow.name.clone())),
            )
            .when(show_chip, |el| el.child(part("chip", chip)))
            .child(div().flex_1())
            .child(part("status", status).text_color(color))
            .when(!backlog.is_empty(), |el| el.child(part("backlog", backlog)));
        tipped_row(head, &id, flow_tip(flow))
    }

    /// One stage's station on the track: the mark on the track's line
    /// with its name under it, and the beads' chips under that. The
    /// line runs through the marks, stopping at the track's ends;
    /// the stations share the card's width down to their narrowest,
    /// past which the track scrolls. A press on the mark or the name
    /// opens the stage's context drawer, and under the pointer they say what
    /// the mark means; the chips keep their own taps.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn panel_station(
        &self,
        model: &Model,
        depot: &FlowDepot,
        flow: &Flow,
        stage: &FlowStage,
        first: bool,
        last: bool,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let lit = !stage.beads.is_empty();
        let selector = format!("{} {}", depot.name, Self::flow_label(depot, flow));
        let open = self.context.as_ref().is_some_and(|open| {
            open.stands_on(&depot.name, &flow.name, &flow.flow_type, &stage.stage)
        });
        let (press_depot, press_flow, press_type, press_stage) = (
            depot.name.clone(),
            flow.name.clone(),
            flow.flow_type.clone(),
            stage.stage.clone(),
        );
        let on_you = model.on_you_beads();
        let me = model.me();
        let waiting_too_old = model.waiting_too_old();
        let node = station_node(stage, &on_you, me, waiting_too_old);
        let track = |ends: bool| {
            div().h(px(2.)).flex_1().bg(match ends {
                true => rgba(0x00000000),
                false => palette.strong,
            })
        };
        // The mark and the name stand in the press that opens the
        // stage's context drawer; the chips stand past it, with their
        // own taps.
        let press_id = format!("panel station {selector} {} open", stage.stage);
        let press = div()
            .id(SharedString::from(press_id.clone()))
            .debug_selector({
                let press_id = press_id.clone();
                move || press_id.clone()
            })
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap_1p5()
            .rounded(px(RADIUS_CONTROL))
            .hover(|style| style.bg(palette.under_pointer(false)))
            .active(|style| style.bg(palette.pressed))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_context(
                    press_depot.clone(),
                    press_flow.clone(),
                    press_type.clone(),
                    press_stage.clone(),
                    cx,
                )
            }))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(track(first))
                    .child(Self::panel_node(node, palette).debug_selector({
                        let (selector, stage, node) =
                            (selector.clone(), stage.stage.clone(), node.to_string());
                        move || format!("panel node {selector} {stage} {node}")
                    }))
                    .child(track(last)),
            )
            .child(
                div()
                    .debug_selector({
                        let (selector, stage) = (selector.clone(), stage.stage.clone());
                        move || format!("panel label {selector} {stage}")
                    })
                    .text_size(rems(TYPE_META))
                    .text_color(match lit || open {
                        true => palette.text,
                        false => palette.faint,
                    })
                    .when(open, |el| el.font_weight(FontWeight::SEMIBOLD))
                    .text_center()
                    .child(panel_stage_name(&stage.stage, false)),
            );
        let press = tipped_row(press, &press_id, stage_tip(stage_about(model, stage)));
        // The stations share the card's width down to their narrowest,
        // past which the track scrolls: `grown`'s width, inlined, since
        // a station is no column of its own.
        let station = div()
            .debug_selector({
                let (selector, stage) = (selector.clone(), stage.stage.clone());
                move || format!("panel station {selector} {stage}")
            })
            .flex_1()
            .w(rems(TRACK_STATION / 16.))
            .min_w(px(TRACK_STATION))
            .flex()
            .flex_col()
            .items_center()
            .gap_1p5()
            .child(press);
        // Full width, so the chips wrap where the station ends and
        // nowhere sooner: a row that hugs its content wraps early.
        let mut chips = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .justify_center()
            .gap_1();
        // Two beads stand as chips, and of more the first with how many
        // follow it.
        let beads = panel_beads(&stage.beads, &on_you, me, waiting_too_old);
        let (shown, hidden) = match beads.len() {
            0..=2 => (beads.len(), 0),
            beads => (1, beads - 1),
        };
        for bead in &beads[..shown] {
            chips = chips.child(self.panel_chip(
                bead,
                &on_you,
                me,
                waiting_too_old,
                mono.clone(),
                palette,
                cx,
            ));
        }
        if hidden > 0 {
            let more = format!("panel more {selector} {}", stage.stage);
            chips = chips.child(
                div()
                    .debug_selector(move || more.clone())
                    .h(px(20.))
                    .px_1()
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.faint)
                    .flex()
                    .items_center()
                    .child(format!("+{hidden}")),
            );
        }
        station.child(chips)
    }

    /// A station's mark: the plain dot of a stage agents work, the hollow
    /// ring of one people do, the green ring of one that is being worked, the
    /// accent's dot where a bead waits for the reader, the fault's triangle, or
    /// the square at the end. The rings are one dot inside another, since the kit draws no
    /// border widths of its own.
    fn panel_node(node: &str, palette: Palette) -> gpui::Div {
        let dot = |fill: gpui::Rgba| {
            div()
                .size(px(TRACK_MARK))
                .rounded_full()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .bg(fill)
        };
        let ring = |color: gpui::Rgba, hole: f32| {
            dot(color).child(
                div()
                    .size(px(hole))
                    .rounded_full()
                    .flex_none()
                    .bg(palette.raised),
            )
        };
        match node {
            "people" => ring(palette.faint, 10.),
            "work" => ring(palette.ok, 8.),
            "you" => dot(palette.accent),
            // On the card's ground, so that the track's line does not run
            // through its corners.
            "fault" => status_mark(MarkShape::Triangle, palette.warn, palette)
                .size(px(TRACK_MARK))
                .bg(palette.raised),
            "end" => div()
                .size(px(TRACK_MARK))
                .rounded(px(3.))
                .flex_none()
                .bg(palette.faint),
            _ => dot(palette.strong),
        }
    }

    /// One bead's chip on its station: the short handle in mono,
    /// opening the bead. A bead that waits for the reader has the accent's
    /// dot before it and its words in the accent; a worked bead reads
    /// semibold; a held or stalled bead reads red. Under the pointer a worked
    /// chip says which session works it, with its group, kind and model.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn panel_chip(
        &self,
        bead: &FlowBead,
        asked: &HashSet<&str>,
        me: &str,
        waiting_too_old: bool,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sel = Selected::Bead(bead.bead.clone());
        let name = format!("panel chip {}", bead.bead);
        let tip = worker_words(bead).map(|(tip, _)| tip);
        let you = chip_you(bead, me, asked, waiting_too_old);
        let color = match you {
            true => palette.text_accent,
            false => headcode_color(
                bead.working,
                &bead.remark,
                &bead.tone,
                &bead.held_by,
                me,
                palette,
            ),
        };
        let chip = div()
            .id(SharedString::from(name.clone()))
            .debug_selector({
                let name = name.clone();
                move || name.clone()
            })
            .h(px(20.))
            .px_1p5()
            .rounded_full()
            .border_1()
            .border_color(palette.strong)
            .bg(palette.ground)
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .hover(|style| style.bg(veiled(palette.under_pointer(false), palette.ground)))
            .active(|style| style.bg(veiled(palette.pressed, palette.ground)))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .when(you, |el| {
                el.child(
                    div()
                        .flex_none()
                        .size(px(6.))
                        .rounded_full()
                        .bg(palette.accent),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_CODE))
                    .text_color(color)
                    .when(bead.working, |el| el.font_weight(FontWeight::SEMIBOLD))
                    .when_some(mono, |el, mono| el.font_family(mono))
                    .child(short_bead(&bead.bead)),
            );
        match tip {
            Some(tip) => tipped_row(chip, &name, tip_words(tip)),
            None => tipped_row(chip, &name, tip_words(bead.title.clone())),
        }
    }

    /// The depot's quiet flows as one line each: the name, the path
    /// of its stages, and its backlog where it has one. Each opens the
    /// flow. The path and name end in gpui's `truncate()` ellipsis at their
    /// widths.
    pub(crate) fn panel_quiet_flows(
        &self,
        depot: &FlowDepot,
        quiet: Vec<&Flow>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut rows = group(&format!("panel quiet flows {}", depot.name), palette).flex_none();
        for (at, flow) in quiet.iter().enumerate() {
            let label = Self::flow_label(depot, flow);
            let id = format!("panel quiet {} {label}", depot.name);
            let path_selector = format!("{id} path");
            let backlog = model::backlog_count(flow);
            let to = Selected::Flow(
                depot.name.clone(),
                flow.name.clone(),
                flow.flow_type.clone(),
            );
            let row = quiet_row(group_row(id.clone(), at == 0, palette), palette)
                .on_click(
                    cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)),
                )
                .child(quiet_name(label))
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
                        .child(text_measured(&path_selector, flow_path(flow))),
                )
                .when(backlog > 0, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(backlog_words(backlog)),
                    )
                });
            let row = self.line_pressed(row, &depot.name, flow, cx);
            let own = (self.model.as_ref())
                .is_some_and(|model| matches!(model.selected(), Some(Selected::Line(_))));
            let row = row.children((own.then(|| self.line_dots(&depot.name, flow, cx))).flatten());
            rows = rows.child(tipped_row(row, &id, flow_tip(flow)));
        }
        rows
    }

    /// The depot's Elsewhere beads' line: how many stand in no stage of
    /// its flows, opening the depot's page, which lists them. The boards draw
    /// no Elsewhere, but without the line beads the depot counts would stand
    /// nowhere on the panel.
    pub(crate) fn panel_elsewhere(
        &self,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let to = Selected::Line(depot.name.clone());
        let id = format!("panel elsewhere {}", depot.name);
        let row = quiet_row(group_row(format!("{id} open"), true, palette), palette)
            .on_click(cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)))
            .child(quiet_name("Elsewhere".to_string()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(match depot.elsewhere.len() {
                        1 => "1 bead stands in no stage of these flows".to_string(),
                        elsewhere => {
                            format!("{elsewhere} beads stand in no stage of these flows")
                        }
                    }),
            );
        group(&id, palette).flex_none().child(row)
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
        let words = match model.unassigned().len() {
            1 => "1 bead is moving with no flow, so it has no stage to show.".to_string(),
            travelling => {
                format!(
                    "{travelling} beads are moving with no flow, so they have no stages to show."
                )
            }
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "panel loose head".to_string())
                    .text_size(rems(TYPE_SECTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(model::NO_FLOW),
            )
            .child(
                group("panel loose", palette).child(
                    div()
                        .px_4()
                        .py_2()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_x_3()
                        .gap_y_1()
                        .child(
                            div()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(words),
                        )
                        .child(in_row(button_bezel("panel loose show", "Show")).on_click(
                            cx.listener(|this, _, window, cx| {
                                this.select(Selected::NoLine, window, cx)
                            }),
                        )),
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
            .active(|style| style.bg(palette.pressed))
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
                    .child(words)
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
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let Some(depot) = model.depot(line) else {
            return pane.child(gone(
                "The Depot Is Gone",
                "The yard no longer has it.",
                palette,
            ));
        };
        let mut head = pane_head("flow", "", palette);
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
        }
        let head = head
            .lead(crumb_here(format!("flow head {line}"), line.to_string()))
            .quiet(
                moving_quiet_words(
                    Model::moving_flows(depot).len(),
                    Model::quiet_flows(depot).len(),
                )
                .unwrap_or_default(),
            );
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
        let head = match more
            .then(|| self.more_line_button(&depot.name, cx))
            .flatten()
        {
            Some(button) => head.trail(button),
            None => head,
        };
        if let Some(form) = self.new_line_form() {
            page = page.child(self.build_new_line_block(model, form, pane_width, palette, cx));
        } else if bare && depot.elsewhere.is_empty() {
            page = page.child(no_flow_yet("No Line Yet", first_line, palette));
        } else {
            let says = format!("{line} has no flow yet.");
            let row = first_line.map(|button| no_flow_row(says, button, palette));
            page = page.child(page_rows().gap(px(GROUP_GAP)).children(row).child(
                self.panel_depot(
                    model, depot, false, None, mono, pane_width, rem, palette, cx,
                ),
            ));
        }
        pane.child(head)
            .children(self.lead_status(palette, cx))
            .child(page)
    }

    /// One flow's pane, opened from the list: its head with the choice of
    /// List, Board and Build, then its beads grouped by stage under the strip
    /// of its stages with the empty stages folded, or its board, the stages as
    /// columns, or Build.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn talk_flow_list(
        &self,
        model: &Model,
        depot: &str,
        name: &str,
        flow_type: &str,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let Some(flow) = model.flow(depot, name, flow_type) else {
            return pane.child(gone(
                "The Flow Is Gone",
                "Its depot no longer has it.",
                palette,
            ));
        };
        let head = self.flow_list_head(model, depot, flow, pane_width, rem, palette, cx);
        let mono = select::mono(cx);
        let now = chrono::Utc::now();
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
                let mut groups = div().flex().flex_col().pb_4();
                for stage in &flow.stages {
                    groups = groups.child(self.flow_group(
                        model,
                        depot,
                        flow,
                        stage,
                        &now,
                        mono.clone(),
                        palette,
                        cx,
                    ));
                }
                groups = groups.child(self.flow_empty_fold(model, depot, flow, palette, cx));
                list.child(self.flow_strip(model, depot, flow, pane_width, rem, palette, cx))
                    .child(measure(TABLE_MAX + 2. * PANE_SIDE, false, groups))
                    .into_any_element()
            }
        };
        pane.child(head)
            .children(self.lead_status(palette, cx))
            .child(body)
    }

    /// The flow pane's head: the depot with the flow under it, and at the
    /// right the choice of List, Board and Build. The depot opens the depot's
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
        depot: &str,
        flow: &Flow,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = model.flow_view();
        let building = view == FlowView::Build;
        let making = self.new_line_form().filter(|_| building);
        let depot = making.map_or(depot, |form| form.depot.as_str());
        let picked = making.map_or(flow.name.as_str(), |_| NEW_LINE);
        let at = format!("{depot} {}", flow.name);
        let mut head = pane_head("flow", "", palette);
        let mut crumbs = match building {
            true => (BUILD_PICKER + build_flow_wide(picked.chars().count()) + 1.) * rem,
            false => {
                let chars = depot.chars().count() + flow.name.chars().count() + 3;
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
        let crumbs_fit = flow_head_fits(pane_width, rem, crumbs);
        let here = match building {
            true => self.build_flow_picker(picked).into_any_element(),
            false => tipped_row(
                crumb_here(format!("flow head {at}"), flow.name.clone()),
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
            (
                "flow build",
                FlowView::Build,
                "The flow itself: its stages, and who works each.",
            ),
        ];
        let segments = tips.map(|(code, to, says)| (code, to.label(), Some(tip_words(says))));
        let views = segmented(
            "flow view",
            &segments,
            FlowView::ALL.iter().position(|to| *to == view).unwrap_or(0),
            cx.listener(|this, at: &usize, _, cx| {
                if let Some(to) = FlowView::ALL.get(*at) {
                    this.set_flow_view(*to, cx)
                }
            }),
        );
        let head = head.trail(views);
        // Beside the views, but not while the form of a new line stands in the
        // flow's place.
        let dots = (making.is_none())
            .then(|| self.line_dots(depot, flow, cx))
            .flatten();
        let head = match dots {
            Some(dots) => head.trail(dots),
            None => head,
        };
        let mut line = (building && making.is_none())
            .then(|| self.build_line(model, depot, flow, pane_width, rem, palette, cx))
            .flatten();
        let beside = tail.is_some().then(|| line.take()).flatten();
        let row = tail.is_some().then(|| {
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_3()
                .gap_y_1()
                .children(tail)
                // Beside the flow's own picker there is room for its line.
                .children(beside)
                .into_any_element()
        });
        let second: Vec<AnyElement> = row.into_iter().chain(line).collect();
        match second.is_empty() {
            true => head,
            false => head.second(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(second),
            ),
        }
    }

    /// What the head's second row says of the flow Build draws: what the flow
    /// is made of, and beside it, where the flow is not a plain one of the
    /// yard's, where its stage files come from with Copy Flows into Yard….
    /// None until the depot's line is read.
    #[allow(clippy::too_many_arguments)]
    fn build_line(
        &self,
        model: &Model,
        depot: &str,
        flow: &Flow,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shown = (model.is_operator() && !model.line_unserved())
            .then(|| model.line_read_for(depot))
            .flatten()
            .and_then(|read| {
                (read.flows.iter())
                    .find(|read| read.name == flow.name && read.flow_type == flow.flow_type)
            })?;
        let copied = self.flows_copied.iter().any(|held| {
            held.depot == depot && held.flow == shown.name && held.flow_type == shown.flow_type
        });
        let plain = shown.source == "store"
            && shown.shadows.is_none()
            && !shown.differs_from_repo
            && !copied;
        // A plain flow of the yard's own is said by what it is made of.
        let source = (!plain)
            .then(|| self.flow_source_line(depot, shown, "build source", palette, cx))
            .flatten()
            .map(|source| source.min_w_0());
        let key = model::line_flow_key(shown);
        let open: HashSet<String> = (self.build_open.iter())
            .filter(|(at, which, _)| at == depot && *which == key)
            .map(|(_, _, stage)| stage.clone())
            .collect();
        let folded = model::build_stops(&shown.stages, build_room(pane_width, rem), &open)
            .iter()
            .filter(|stop| matches!(stop, model::BuildStop::Fold(_)))
            .count();
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_3()
                .gap_y_1()
                .child(
                    div()
                        .debug_selector(|| "build meta".to_string())
                        .flex_none()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(model::build_meta(shown, folded)),
                )
                .children(source)
                .into_any_element(),
        )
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
            .debug_selector(|| "build name".to_string())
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

    /// The flow's stages as a strip: each but the backlog's a mark on
    /// the track with its name, those with beads in the text's colour. It
    /// scrolls sideways past the pane's edge, where the track runs on a tie
    /// with a › stands at the edge to say so. A press on a stage opens its
    /// context drawer, as a press on one of the panel's does.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flow_strip(
        &self,
        model: &Model,
        depot: &str,
        flow: &Flow,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let on_you = model.on_you_beads();
        let me = model.me();
        let waiting_too_old = model.waiting_too_old();
        let mut strip = div()
            .id("flow stations")
            .debug_selector({
                let flow = flow.name.clone();
                move || format!("flow strip {flow}")
            })
            .flex_1()
            .min_w_0()
            .flex()
            .flex_row()
            .items_center()
            .overflow_x_scroll()
            .px(px(PANE_SIDE - 6.))
            .py_2();
        let mut labels: Vec<usize> = Vec::new();
        let stages = flow.stages.iter().filter(|stage| stage.stage != "backlog");
        for (at, stage) in stages.enumerate() {
            if at > 0 {
                strip = strip.child(
                    div()
                        .w(px(20.))
                        .h(px(2.))
                        .flex_none()
                        .rounded_full()
                        .bg(palette.strong),
                );
            }
            let on = !stage.beads.is_empty() || Self::flow_has_landings_at(flow, &stage.stage);
            labels.push(stage.stage.chars().count());
            let knot = div().size(px(10.)).flex_none();
            let knot = match station_node(stage, &on_you, me, waiting_too_old) {
                "end" => knot.rounded(px(2.)).bg(palette.faint),
                "you" => knot.rounded_full().bg(palette.accent),
                "fault" => status_mark(MarkShape::Triangle, palette.warn, palette).size(px(10.)),
                "work" => knot.rounded_full().border_2().border_color(palette.ok),
                "people" => knot.rounded_full().border_2().border_color(palette.faint),
                _ => knot.rounded_full().bg(palette.strong),
            };
            let open = self.context.as_ref().is_some_and(|open| {
                open.stands_on(depot, &flow.name, &flow.flow_type, &stage.stage)
            });
            let (knot_depot, knot_flow, knot_type, knot_stage) = (
                depot.to_string(),
                flow.name.clone(),
                flow.flow_type.clone(),
                stage.stage.clone(),
            );
            let id = format!("flow knot {} {}", flow.name, stage.stage);
            let knot = div()
                .id(SharedString::from(id.clone()))
                .debug_selector({
                    let id = id.clone();
                    move || id.clone()
                })
                .px_1p5()
                .py_1()
                .rounded(px(RADIUS_CONTROL))
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap_1p5()
                .when(open, |el| el.bg(palette.open))
                .hover(move |style| style.bg(palette.under_pointer(open)))
                .active(|style| style.bg(palette.pressed))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_context(
                        knot_depot.clone(),
                        knot_flow.clone(),
                        knot_type.clone(),
                        knot_stage.clone(),
                        cx,
                    )
                }))
                .child(knot)
                .child(
                    div()
                        .text_size(rems(TYPE_META))
                        .text_color(match on || open {
                            true => palette.text,
                            false => palette.faint,
                        })
                        .child(stage.stage.clone()),
                );
            strip = strip.child(tipped_row(knot, &id, stage_tip(stage_about(model, stage))));
        }
        let marks = flow_strip_overflows(pane_width, rem, &labels);
        div()
            .flex()
            .flex_row()
            .items_center()
            .border_b_1()
            .border_color(palette.line)
            .child(strip)
            .when(marks, |el| {
                el.child(
                    overflow_mark(true, palette)
                        .debug_selector({
                            let flow = flow.name.clone();
                            move || format!("flow strip more {flow}")
                        })
                        .pl_2()
                        .pr_4(),
                )
            })
    }

    /// Whether the flow's served landings stand under the stage. They
    /// all entered merged, so they stand under the stage of that name
    /// where the flow has one, else under its first terminal stage.
    fn flow_has_landings_at(flow: &Flow, stage: &str) -> bool {
        let under = flow
            .stages
            .iter()
            .find(|candidate| candidate.stage == "merged")
            .or_else(|| flow.stages.iter().find(|candidate| candidate.terminal))
            .map(|candidate| candidate.stage.as_str());
        under == Some(stage) && !flow.landings.is_empty()
    }

    /// One stage's group in the flow's list: its head with its count
    /// and its group words, then one row per bead — the backlog's with
    /// where each stands next, the landed end's with what landed under
    /// it. Nothing where the stage stands empty: the empty fold names
    /// those. A press on the head folds the group to the head alone, with its
    /// mark, name, count and words as they were and its chevron turned to
    /// the right, so that a long backlog does not push the stages after it
    /// out of sight; a second press stands the rows again. The model keeps
    /// the fold (`Model::stage_folded`), not the beads: one that arrives in
    /// a folded stage does not open it, and the head's count and lamp say
    /// it came.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flow_group(
        &self,
        model: &Model,
        depot: &str,
        flow: &Flow,
        stage: &FlowStage,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let has_landings = Self::flow_has_landings_at(flow, &stage.stage);
        if stage.beads.is_empty() && !has_landings {
            return div().into_any_element();
        }
        let words = match stage.terminal && stage.stage != "backlog" {
            true => {
                let mut parts = Vec::new();
                if !stage.beads.is_empty() {
                    parts.push(bead_words(stage.beads.len()));
                }
                parts.push("the end of the flow".to_string());
                parts.join(" · ")
            }
            false => format!("{} · {}", stage.beads.len(), stage_group_words(stage)),
        };
        let mark: Option<AnyElement> = match stage.stage.as_str() {
            "backlog" => Some(backlog_mark(palette).into_any_element()),
            _ if stage.terminal => Some(
                outcome_glyph(model::Outcome::Approved, ROW_MARK, palette.ok).into_any_element(),
            ),
            _ => lamp_dot(
                stage_state(
                    stage,
                    &model.on_you_beads(),
                    model.me(),
                    model.waiting_too_old(),
                ),
                format!("flow lamp {} {}", flow.name, stage.stage),
                palette,
            )
            .map(|dot| dot.into_any_element()),
        };
        let folded = model.stage_folded(depot, &flow.name, &flow.flow_type, &stage.stage);
        let (depot_name, flow_name, flow_type, stage_key) = (
            depot.to_string(),
            flow.name.clone(),
            flow.flow_type.clone(),
            stage.stage.clone(),
        );
        let id = format!("flow group {} {}", flow.name, stage.stage);
        let words_at = format!("flow group words {} {} {words}", flow.name, stage.stage);
        let chevron_at = format!("flow group chevron {} {}", flow.name, stage.stage);
        let head = flow_head_row(id.clone(), palette)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_stage_fold(&depot_name, &flow_name, &flow_type, &stage_key, cx)
            }))
            .child(mark_room(mark))
            .child(
                div()
                    .text_size(rems(TYPE_SECTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .min_w_0()
                    .max_w(relative(0.5))
                    .truncate()
                    .overflow_hidden()
                    .child(stage.stage.clone()),
            )
            .child(
                div()
                    .debug_selector(move || words_at.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(words),
            )
            // The chevron stands at the head's right end, so that the
            // mark, the name and the words stand where they did.
            .child(
                div()
                    .debug_selector(move || chevron_at.clone())
                    .flex_none()
                    .child(fold_chevron(!folded, palette.faint)),
            );
        let mut group =
            div()
                .flex()
                .flex_col()
                .child(tipped_row(head, &id, stage_tip(String::new())));
        if folded {
            return group.into_any_element();
        }
        for bead in &stage.beads {
            group = group.child(self.flow_bead_row(
                model,
                flow,
                stage,
                bead,
                now,
                mono.clone(),
                palette,
                cx,
            ));
        }
        if has_landings {
            for landing in &flow.landings {
                group = group.child(self.flow_landing_row(landing, now, mono.clone(), palette, cx));
            }
        }
        group.into_any_element()
    }

    /// One bead's row in its stage's group: its mark, its short id, its
    /// title, and at the right who works it with how long it has stood
    /// — the backlog's with the stage past it instead. A press opens
    /// the bead whole.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flow_bead_row(
        &self,
        model: &Model,
        flow: &Flow,
        stage: &FlowStage,
        bead: &FlowBead,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let name = bead.bead.clone();
        let backlog = stage.stage == "backlog";
        let me = model.me();
        let you = !backlog && chip_you(bead, me, &model.on_you_beads(), model.waiting_too_old());
        let meta = match backlog {
            true => (
                next_stage(flow)
                    .map(|next| format!("→ {next}"))
                    .unwrap_or_default(),
                None,
            ),
            false => {
                let mut parts = Vec::new();
                if !bead.worker.is_empty() {
                    parts.push(model::worker_session(&bead.worker).to_string());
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
                let waits = match bead_waits(bead, Some(stage), you, me) {
                    // What else the yard remarks, such as that it is late, is
                    // said before that it waits for the reader.
                    Some(waits) if you && parts.is_empty() && !remark.is_empty() => {
                        parts.push(remark.clone());
                        Some(waits)
                    }
                    None if you => Some((remark.as_str(), true)),
                    None if parts.is_empty() && !remark.is_empty() => {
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
        self.flow_line(
            format!("flow row {name}"),
            &name,
            mark,
            text_measured(&title_at, bead.title.clone()),
            waits_text(&meta_at, meta, palette),
            mono,
            palette,
            cx,
        )
    }

    /// The row of one bead in a flow's list, whatever brought it there: its
    /// mark, its short id, its title and what is said of it at the right. A
    /// press opens the bead whole.
    #[allow(clippy::too_many_arguments)]
    fn flow_line(
        &self,
        id: String,
        bead: &str,
        mark: Option<AnyElement>,
        title: AnyElement,
        meta: AnyElement,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sel = Selected::Bead(bead.to_string());
        let (title_at, meta_at) = (format!("{id} title"), format!("{id} meta"));
        flow_row_shell(id, palette)
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .child(mark_room(mark))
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
                    .max_w(relative(0.45))
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(meta),
            )
    }

    /// One bead that landed under the flow's landed end: its mark, its
    /// short id, its title, and how long ago it landed. A press opens
    /// the bead whole, as a card's does; the Bead call serves closed beads.
    pub(crate) fn flow_landing_row(
        &self,
        landing: &FlowLanding,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mark = outcome_glyph(model::Outcome::Approved, ROW_MARK, palette.ok);
        self.flow_line(
            format!("flow landed {}", landing.bead),
            &landing.bead,
            Some(mark.into_any_element()),
            landing.title.clone().into_any_element(),
            landed_age(&model::waits(&landing.landed_at, now)).into_any_element(),
            mono,
            palette,
            cx,
        )
    }

    /// The flow's empty stages folded to one row: their count with
    /// their names, unfolding to a line each. Nothing where every
    /// stage holds a bead or a landing.
    pub(crate) fn flow_empty_fold(
        &self,
        model: &Model,
        depot: &str,
        flow: &Flow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let empty: Vec<&FlowStage> = flow
            .stages
            .iter()
            .filter(|stage| {
                stage.beads.is_empty() && !Self::flow_has_landings_at(flow, &stage.stage)
            })
            .collect();
        if empty.is_empty() {
            return div().into_any_element();
        }
        let open = model.empty_stages_expanded(depot, &flow.name, &flow.flow_type);
        let (depot_name, flow_name, flow_type) =
            (depot.to_string(), flow.name.clone(), flow.flow_type.clone());
        let count = match empty.len() {
            1 => "1 Empty Stage".to_string(),
            empty => format!("{empty} Empty Stages"),
        };
        let names = empty
            .iter()
            .map(|stage| stage.stage.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        let mut fold = div().flex().flex_col().child(
            flow_head_row(format!("flow empty {depot} {}", flow.name), palette)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_empty_stages(&depot_name, &flow_name, &flow_type, cx)
                }))
                .child(mark_room(None))
                .child(
                    div()
                        .flex_none()
                        .text_size(rems(TYPE_SECTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(count),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .overflow_hidden()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .when(!open, |el| el.child(names)),
                )
                .child(div().flex_none().child(fold_chevron(open, palette.faint))),
        );
        if open {
            for stage in empty {
                let id = format!("flow empty stage {} {}", flow.name, stage.stage);
                fold = fold.child(
                    div()
                        .debug_selector(move || id.clone())
                        .px(px(PANE_SIDE))
                        .min_h(px(ROW_ONE))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(mark_room(None))
                        .child(
                            div()
                                .text_size(rems(TYPE_BODY))
                                .text_color(palette.faint)
                                .min_w_0()
                                .truncate()
                                .overflow_hidden()
                                .child(stage.stage.clone()),
                        ),
                );
            }
        }
        fold.into_any_element()
    }

    /// The depot's Elsewhere column: its head with its count, then its
    /// beads as cards, under the flows.
    pub(crate) fn elsewhere_column(
        &self,
        depot: &FlowDepot,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut column = grown(LINE_COLUMN).flex_none().flex().flex_col();
        for bead in &depot.elsewhere {
            column = column.child(self.bead_card(bead, None, now, mono.clone(), palette, cx));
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
        let mut column = column_head(flow, stage, lamp, palette);
        // What landed stands under the landed station alone — the
        // stage the list stands it under — and any other column
        // draws the stages' beads and nothing else.
        let landings = match Self::flow_has_landings_at(flow, &stage.stage) {
            true => flow.landings.as_slice(),
            false => &[],
        };
        for bead in &stage.beads {
            column =
                column.child(self.bead_card(bead, Some(stage), now, mono.clone(), palette, cx));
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
        let sel = Selected::Bead(landing.bead.clone());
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
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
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
            let sel = Selected::Bead(bead.bead.clone());
            column =
                column.child(
                    column_press(format!("backlog title {}", bead.bead), palette)
                        .truncate()
                        .text_size(rems(TYPE_META))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select(sel.clone(), window, cx)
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
    /// `stage` names where it stands; Elsewhere's cards stand in none,
    /// and read `elsewhere card` for the tests where a stage's reads
    /// `card`. A press opens the bead's details, and under the pointer a
    /// worked card says which session works it, with its group, kind and
    /// model.
    pub(crate) fn bead_card(
        &self,
        row: &FlowBead,
        stage: Option<&FlowStage>,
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
        let sel = Selected::Bead(row.bead.clone());
        let tip = worker_words(row).map(|(tip, _)| tip);
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let color = remark_color(&row.remark, &row.tone, &row.held_by, me, palette);
        let you = self
            .model
            .as_ref()
            .is_some_and(|model| chip_you(row, me, &model.on_you_beads(), model.waiting_too_old()));
        let mut meta = Vec::new();
        if !row.worker.is_empty() {
            meta.push(format!("worked by {}", row.worker));
        }
        if let Some(stage) = stage
            && !row.entered_stage_at.is_empty()
            && let Some(age) = stage_age(&row.entered_stage_at, &stage.stage, now)
        {
            meta.push(age);
        }
        let meta = waits_joined(meta, bead_waits(row, stage, you, me));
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
            .active(|style| style.bg(veiled(palette.pressed, palette.raised)))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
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
            Some(tip) => tipped_row(card, &id, tip_words(tip)),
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
            .active(|style| style.bg(palette.pressed))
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
        let mut head = pane_head("no line", model::NO_FLOW, palette);
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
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
