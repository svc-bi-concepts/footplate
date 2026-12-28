//! The timetable's views: the arrivals pane with its panel of
//! tracks and departures board, the lines' flows, and the beads that
//! travel with no line.

use std::collections::HashSet;

use gpui::{
    AnyElement, Context, Div, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px,
    relative, rems, rgba,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    tooltip::Tooltip,
};

use super::Footplate;
use super::metrics::{
    BOARD_BEAD, BOARD_EXPECTED, BOARD_LINE, BOARD_PLATFORM, BOARD_REMARK, FLOW_ID, LINE_COLUMN,
    QUIET_NAME, grown, panel_head_chip_fits,
};
use super::metrics::{ROW_LAMP, ROW_LAMP_GAP, SUB_ROW_INDENT};
use super::panel::{lines_too_old, panel_card, panel_stage_name, waits_head};
use super::screen::screen_control;
use super::ui::{
    Choice, Picker, fold_chevron, kit_link, outcome_glyph, select as kit_select, text_measured,
};
use super::words::{
    bead_words, chip_you, decide_move_words, depot_lamp, flow_path, flow_status, headcode_color,
    lamp_dot, landed_age, line_counts, moving_tip, next_stage, on_you_words, panel_beads, plural,
    remark_color, stage_group_words, station_node, waits_for_seat, worker_words, your_turn_tip,
};
use crate::api::{Arrival, Flow, FlowBead, FlowDepot, FlowStage};
use crate::model::{self, FlowView, Mode, Model, OverviewFilter, Selected, short_bead, you_first};
use crate::select;
use crate::theme::{
    Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_SECTION, TYPE_TITLE,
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

const ALL_STATUSES: &str = "All statuses";

const FILTERS: [OverviewFilter; 4] = [
    OverviewFilter::Moving,
    OverviewFilter::YourTurn,
    OverviewFilter::Held,
    OverviewFilter::Late,
];

pub(super) fn depot_kind(depot: &FlowDepot) -> Option<(IconName, &'static str)> {
    match depot.kind.as_str() {
        "git" => Some((IconName::GitBranch, "Git repository")),
        "dir" => Some((IconName::Folder, "Directory")),
        _ => None,
    }
}

/// The selected depot and its sidebar tooltip share the same counts.
/// A flow's source is independent of the kind of depot it serves.
pub(super) fn depot_summary(depot: &FlowDepot) -> (Option<IconName>, String) {
    let lines = plural(depot.flows.len(), "", "line", "lines");
    let counts = format!("{lines} · {} in transit", depot.travelling);
    match depot_kind(depot) {
        Some((icon, kind)) => (Some(icon), format!("{kind} · {counts}")),
        None => (None, counts),
    }
}

/// What one row of Lines' column holds, in the shape every list's row has:
/// the lamp's room at its left (a dot where it has a state), its name at
/// the label size with a count or state word at its right, in `right`'s
/// colour.
fn lines_row(
    lamp: Option<AnyElement>,
    name: String,
    right: (String, gpui::Rgba),
) -> [AnyElement; 2] {
    let (right, color) = right;
    [
        div()
            .flex_none()
            .w(px(ROW_LAMP + ROW_LAMP_GAP))
            .h(rems(TYPE_LABEL * 1.5))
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
                    .child(
                        div()
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(color)
                            .child(right),
                    ),
            )
            .into_any_element(),
    ]
}

/// The fill of a tree row under the pointer. In light `hover` is the
/// recess's own colour, so a row on the recess takes the column's ground.
pub(super) fn row_hover(palette: Palette, recessed: bool) -> gpui::Rgba {
    match recessed {
        true => palette.ground,
        false => palette.hover,
    }
}

impl Footplate {
    pub(crate) fn toggle_quiet(&mut self, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.toggle_quiet();
            Vec::new()
        });
    }

    /// Leave the legacy board when navigating back from a screenshot state.
    pub(crate) fn set_departures(&mut self, departures: bool, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.set_departures(departures);
            Vec::new()
        });
    }

    /// A new filter starts at the first matching line.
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

    /// Only the active depot shows its lines. Idle depots share a disclosure.
    pub(crate) fn list_timetable(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active: Vec<&FlowDepot> = model
            .depots()
            .iter()
            .filter(|depot| depot.travelling > 0)
            .collect();
        let heading = || {
            div()
                .px_3()
                .pt_3()
                .pb_1()
                .flex()
                .items_center()
                .gap_2()
                .text_size(rems(TYPE_META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.faint)
        };
        let mut body = self
            .list_body()
            .child(
                heading()
                    .debug_selector(|| "section Depots".to_string())
                    .child("Depots"),
            )
            .child(self.arrivals_tree_row(model, palette, cx));
        for depot in active {
            body = body.child(self.depot_group(model, depot, false, palette, cx));
        }
        if !model.unassigned().is_empty() {
            body = body.child(self.no_flow_tree_row(model, palette, cx));
        }
        let quiet = model.quiet_rows();
        if !quiet.is_empty() {
            let open = model.quiet_expanded();
            body = body.child(
                heading()
                    .id("quiet")
                    .debug_selector(|| "quiet".to_string())
                    .cursor_pointer()
                    .hover(|style| style.text_color(palette.text))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_quiet(cx)))
                    .child(div().flex_none().child(fold_chevron(open, palette.faint)))
                    .child(div().flex_1().child("Quiet depots"))
                    .child(
                        div()
                            .font_weight(FontWeight::NORMAL)
                            .child(quiet.len().to_string()),
                    ),
            );
            if open {
                for row in quiet {
                    let Some(depot) = model.depot(&row.name) else {
                        continue;
                    };
                    body = body.child(self.depot_group(model, depot, true, palette, cx));
                }
            }
        }
        self.column(body, palette, top, window, cx)
    }

    /// A depot's row, and where the depot is open its flows under it, the
    /// two on one recessed ground, whose end is where the flows end. The
    /// recess is inset as a row is and starts at the row's top, so that
    /// the row stands where it stood shut.
    pub(super) fn depot_group(
        &self,
        model: &Model,
        depot: &FlowDepot,
        quiet: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let recessed = model.depot_expanded(&depot.name) && !depot.flows.is_empty();
        let row = match quiet {
            true => self.quiet_tree_row(model, depot, recessed, palette, cx),
            false => self.depot_tree_row(model, depot, recessed, palette, cx),
        };
        if !recessed {
            return row;
        }
        let id = format!("recess {}", depot.name);
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .mx_1()
            .my_0p5()
            // With the last row's own margin, 4 px of ground under it.
            .pb_0p5()
            .rounded_md()
            .bg(palette.side)
            .flex()
            .flex_col()
            .child(row.mx_0().mt_0())
            .child(self.open_depot_flows(model, depot, palette, cx))
    }

    /// One tree row's shell: the list row's shape — the open row filled,
    /// a row under the pointer told by a fill of its own — opening `to`.
    fn tree_row(
        &self,
        id: String,
        to: Selected,
        open: bool,
        recessed: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .mx_1()
            .my_0p5()
            .px_2()
            .py_1()
            .rounded_md()
            .flex()
            .items_start()
            .cursor_pointer()
            .border_1()
            .border_color(rgba(0x00000000))
            .when(open, |el| el.bg(palette.open))
            .when(!open, |el| {
                el.hover(|style| style.bg(row_hover(palette, recessed)))
            })
            .on_click(cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)))
    }

    /// Highlight the parent only when viewing the depot itself.
    fn depot_selected(model: &Model, depot: &str) -> bool {
        let row = Selected::Line(depot.to_owned());
        model.selected() == Some(&row)
            || matches!(model.selected(), Some(Selected::Bead(_))) && model.bead_back() == row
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

    /// The All depots row stays selected for
    /// a travelling bead opened from it too, which has no row of its own.
    /// (Its selector stays `row arrivals`, the selection it opens.)
    pub(crate) fn arrivals_tree_row(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.tree_row(
            "row arrivals".to_string(),
            Selected::Arrivals,
            model.arrivals_row().selected && !model.departures(),
            false,
            palette,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| this.set_departures(false, cx)))
        .children(lines_row(
            None,
            "All depots".to_string(),
            (model.travelling().to_string(), palette.faint),
        ))
    }

    /// The count always means in transit. The dot and tooltip convey status.
    fn depot_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        recessed: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let on_you = model.depot_on_you(&depot.name);
        let total = depot.travelling;
        let on_you_beads = model.on_you_beads();
        let me = model.me();
        let waiting_too_old = model.waiting_too_old();
        let state = depot_lamp(depot, &on_you_beads, me, waiting_too_old);
        let (_, mut tip) = depot_summary(depot);
        if state == "fault" {
            tip.push_str(" · Failed or stalled work");
        }
        if on_you > 0 {
            tip.push_str(&format!(" · {}", on_you_words(on_you)));
        }
        let lamp = lamp_dot(state, format!("row lamp {}", depot.name), palette);
        self.tree_row(
            format!("row {}", depot.name),
            Selected::Line(depot.name.clone()),
            Self::depot_selected(model, &depot.name),
            recessed,
            palette,
            cx,
        )
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .children(lines_row(
            lamp.map(IntoElement::into_any_element),
            depot.name.clone(),
            (total.to_string(), palette.faint),
        ))
    }
    /// The No flow row: the beads that travel with no flow, with how
    /// many at its right.
    pub(crate) fn no_flow_tree_row(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let travelling = model.unassigned().len();
        self.tree_row(
            format!("row {}", model::NO_FLOW),
            Selected::NoLine,
            model.no_line_row().is_some_and(|row| row.selected),
            false,
            palette,
            cx,
        )
        .children(lines_row(
            None,
            model::NO_FLOW.to_string(),
            (travelling.to_string(), palette.faint),
        ))
    }

    /// The selected depot lists its active lines first and quiet lines last,
    /// beside the guide, which ends with them. The lines with no bead fold
    /// under a row of their own, the group's last.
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
            .ml_3()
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

    /// The fold of a depot's empty lines: a flow row's columns, its chevron
    /// in the indent. A press selects nothing.
    fn quiet_flows_row(
        &self,
        depot: &str,
        count: usize,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = format!("quiet lines {depot}");
        let depot = depot.to_string();
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .ml_1()
            .my_0p5()
            .pl(px(SUB_ROW_INDENT - ROW_LAMP - ROW_LAMP_GAP))
            .pr_2()
            .py_1()
            .border_1()
            .border_color(rgba(0x00000000))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .hover(|style| style.text_color(palette.text))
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
            .child(div().flex_1().child("Quiet lines"))
            .child(div().ml_2().flex_none().child(count.to_string()))
    }

    /// Child counts use the same units as their depot. Idle lines show
    /// backlog separately. The dot is the flow's own, by its depot's rule.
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
        let right = if quiet {
            match model::backlog_count(flow) {
                0 => String::new(),
                n => format!("{n} backlog"),
            }
        } else {
            travelling.to_string()
        };
        let state = line_counts(
            flow,
            &model.on_you_beads(),
            model.me(),
            model.waiting_too_old(),
        )
        .lamp;
        let lamp = lamp_dot(state, format!("flow lamp {} {label}", depot.name), palette);
        let back = Model::flow_row(depot, flow);
        let open = model.shown_row().as_ref() == Some(&back);
        let selector = format!("flow row {} {label}", depot.name);
        self.tree_row(selector, back, open, true, palette, cx)
            .mr_0()
            .pl(px(SUB_ROW_INDENT - ROW_LAMP - ROW_LAMP_GAP))
            .when(quiet && !open, |el| el.text_color(palette.faint))
            .children(lines_row(
                lamp.map(IntoElement::into_any_element),
                label,
                (right, palette.faint),
            ))
    }

    /// A quiet depot's row shows a backlog count only when nonzero.
    /// It opens the depot's board.
    fn quiet_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        recessed: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let (_, tip) = depot_summary(depot);
        let sub = match Model::depot_backlog(depot) {
            0 => String::new(),
            backlog => format!("{backlog} backlog"),
        };
        self.tree_row(
            format!("row {}", depot.name),
            Selected::Line(depot.name.clone()),
            Self::depot_selected(model, &depot.name),
            recessed,
            palette,
            cx,
        )
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .children(lines_row(None, depot.name.clone(), (sub, palette.faint)))
    }
    /// One row of the departures board: the expected arrival in
    /// mono, the bead's title with its headcode faint after it, the
    /// platform as a plain word, the line, and the remark last in its
    /// tone. The rows stand flat in the served arrival order, a late
    /// mark as words among the remarks. A click opens the details.
    /// Hovering a worked row says which session works it, from the
    /// bead's flows row, which is where the yard says so. Where the
    /// window is the operator's a worked row carries Screen, which opens
    /// that session's screen over the window instead of the details.
    pub(crate) fn arrival_row(
        &self,
        model: &Model,
        row: &Arrival,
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
        let mut expected = grown(BOARD_EXPECTED)
            .debug_selector({
                let bead = bead.clone();
                move || format!("arrival expected {bead}")
            })
            .flex_none()
            .truncate()
            .text_xs()
            .text_color(match row.expected.as_str() {
                "—" => palette.faint,
                _ => palette.text,
            })
            .child(row.expected.clone());
        if let Some(mono) = mono.clone() {
            expected = expected.font_family(mono);
        }
        let mut headcode = div()
            .flex_none()
            .text_xs()
            .text_color(palette.faint)
            .child(short_bead(&row.bead));
        if let Some(mono) = mono {
            headcode = headcode.font_family(mono);
        }
        div()
            .id(SharedString::from(format!("arrival {bead}")))
            .debug_selector({
                let bead = bead.clone();
                move || format!("arrival {bead}")
            })
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .py_1p5()
            .border_b_1()
            .border_color(palette.line)
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .when_some(tip, |el, tip| {
                el.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
            .child(expected)
            .child(
                grown(BOARD_BEAD)
                    .debug_selector({
                        let bead = bead.clone();
                        move || format!("arrival bead {bead}")
                    })
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .gap_1()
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
                    .child(headcode),
            )
            .child(
                grown(BOARD_PLATFORM)
                    .flex_none()
                    .truncate()
                    .debug_selector({
                        let bead = bead.clone();
                        move || format!("arrival platform {bead}")
                    })
                    .child(row.platform.clone()),
            )
            .child(
                grown(BOARD_LINE)
                    .flex_none()
                    .truncate()
                    .debug_selector({
                        let bead = bead.clone();
                        move || format!("arrival line {bead}")
                    })
                    .child(match row.line.is_empty() {
                        true => "no flow".to_string(),
                        false => row.line.clone(),
                    }),
            )
            .child(
                grown(BOARD_REMARK)
                    .flex_none()
                    .truncate()
                    .text_color(color)
                    .when(!remark.is_empty(), |el| {
                        el.debug_selector({
                            let bead = bead.clone();
                            move || format!("arrival remark {bead}")
                        })
                    })
                    .child(remark),
            )
            .children(model.screen_for_bead(&row.bead).map(|session| {
                screen_control(session, format!("arrival screen {bead}"), palette, cx)
            }))
    }

    /// What the arrivals pane's tooltip says, in one line.
    pub(crate) const ARRIVALS_TIP: &str = "Lines across all depots";

    /// What the Arrivals board's tooltip says, in one line.
    pub(crate) const ETA_TIP: &str = "arrivals: the beads in transit by when each is expected";

    /// Render Overview or the dedicated ETA screenshot.
    pub(crate) fn talk_arrivals(
        &self,
        model: &Model,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let head = self.arrivals_head(model, palette);
        let body = match model.departures() {
            true => self.departures_board(model, palette, cx).into_any_element(),
            false => self
                .panel(model, pane_width, window, palette, cx)
                .into_any_element(),
        };
        pane.children(self.reconnect_strip(palette))
            .child(head)
            .child(body)
    }

    /// Keep the picker and totals on the same row when they fit.
    pub(crate) fn arrivals_head(
        &self,
        model: &Model,
        palette: Palette,
    ) -> impl IntoElement + use<> {
        let (title, tip) = if model.departures() {
            ("Arrivals", Self::ETA_TIP)
        } else {
            ("Lines", Self::ARRIVALS_TIP)
        };
        div()
            .px_4()
            .py_2()
            .min_h(px(52.))
            .flex_none()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .items_center()
            .flex_wrap()
            .gap_3()
            .child(
                div()
                    .id("arrivals head")
                    .debug_selector(|| "arrivals head".to_string())
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                    .child(title),
            )
            .when_some(
                self.lines_picker.as_ref().filter(|_| !model.departures()),
                |el, picker| {
                    el.child(
                        div()
                            .debug_selector(|| "lines filter".to_string())
                            .flex_none()
                            .w(rems(12.))
                            .child(kit_select(picker).placeholder(ALL_STATUSES)),
                    )
                },
            )
            .child(div().flex_1())
            .when(!model.departures(), |el| {
                el.child(self.panel_stats(model, palette))
            })
    }

    /// The same Select as Work. Menu counts are beads, even when several
    /// sit on one line. Keep the current option available after a refresh.
    pub(super) fn sync_lines_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref().filter(|model| {
            !self.home_open
                && !self.sheet_open()
                && !model.departures()
                && model.selected() == Some(&Selected::Arrivals)
        }) else {
            self.lines_picker = None;
            return;
        };
        let stats = model.overview_stats();
        let picked = model.overview_filter();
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
                    this.set_overview_filter(FILTERS.into_iter().find(|f| f.label() == value), cx);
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

    fn panel_stats(&self, model: &Model, palette: Palette) -> impl IntoElement + use<> {
        let stats = model.overview_stats();
        let mut row = div()
            .debug_selector(|| "panel stats".to_string())
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .min_w_0()
            .max_w_full()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint);
        for (id, count, words, tip) in [
            ("stat transit", stats.in_transit, "in transit", None),
            (
                "stat moving",
                stats.moving,
                "working",
                moving_tip(stats.moving, &model.working_split()),
            ),
            (
                "stat turn",
                stats.your_turn,
                "waiting on you",
                your_turn_tip(model.waiting_too_old(), stats.to_decide, stats.to_move),
            ),
            ("stat held", stats.held, "held", None),
            ("stat late", stats.late, "late", None),
        ] {
            if count == 0 && id != "stat transit" {
                continue;
            }
            row = row.child(
                div()
                    .id(id)
                    .debug_selector(move || id.to_string())
                    .flex_none()
                    .flex()
                    .gap_2()
                    .items_center()
                    .when(id != "stat transit", |el| el.child("·"))
                    .child(
                        div()
                            .when(id == "stat turn", |el| el.text_color(palette.text_accent))
                            .child(format!("{count} {words}")),
                    )
                    .when_some(tip, |el, tip| {
                        el.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                    }),
            );
        }
        row
    }

    /// The legacy departures board shows the served rows flat
    /// in the served arrival order under their column head, with the
    /// waits banner and the cap's honest line.
    pub(crate) fn departures_board(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mono = select::mono(cx);
        let mut list = div()
            .id("arrivals")
            .flex_1()
            .min_h_0()
            .overflow_x_scroll()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .p_4()
            .flex()
            .flex_col()
            .gap_3();
        let (accent, quiet) = lines_waits_words(model, waits_head);
        if accent.is_some() || quiet.is_some() {
            list = list.child(self.waits_banner(accent, quiet, palette, cx));
        }
        let rows = model.arrival_rows();
        if rows.is_empty() {
            list = list.child(match model.arrivals_too_old() {
                true => lines_too_old(palette),
                false => div().text_color(palette.faint).child("None in transit."),
            });
        } else {
            list = list.child(self.departures_head(palette));
            for row in rows {
                list = list.child(self.arrival_row(model, row, mono.clone(), palette, cx));
            }
        }
        // The board caps at 15 rows; the total is complete.
        let travelling = model.travelling();
        let shown = model.arrival_rows().len();
        if travelling > shown {
            list = list.child(
                div()
                    .debug_selector(|| "arrivals capped".to_string())
                    .text_sm()
                    .text_color(palette.faint)
                    .child(format!("{shown} of {travelling} shown")),
            );
        }
        list
    }

    /// The departures board's column head: Expected, Bead, Platform,
    /// Line and Remark over the rows' columns.
    pub(crate) fn departures_head(&self, palette: Palette) -> impl IntoElement + use<> {
        let cell = |words: &'static str, width: f32| {
            grown(width)
                .flex_none()
                .truncate()
                .text_xs()
                .text_color(palette.faint)
                .child(words)
        };
        div()
            .debug_selector(|| "departures head".to_string())
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .pb_1p5()
            .border_b_1()
            .border_color(palette.line)
            .child(cell("Expected", BOARD_EXPECTED))
            .child(cell("Bead", BOARD_BEAD))
            .child(cell("Platform", BOARD_PLATFORM))
            .child(cell("Line", BOARD_LINE))
            .child(cell("Remark", BOARD_REMARK))
    }

    /// Overview keeps active tracks first, followed by the paths of all
    /// idle flows, including those in depots with nothing in transit.
    pub(crate) fn panel(
        &self,
        model: &Model,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mono = select::mono(cx);
        let mut body = div()
            .id("panel")
            .debug_selector(|| "panel".to_string())
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_4();
        // The Overview filter keeps the depots with a matching flow or
        // Elsewhere bead, and any depot whose flows could not be read, so
        // that an unreadable depot is never hidden by it.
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
        if filter.is_none() {
            let quiet: Vec<_> = model
                .depots()
                .iter()
                .flat_map(|depot| {
                    Model::quiet_flows(depot)
                        .into_iter()
                        .map(move |flow| (depot, flow))
                })
                .collect();
            if !quiet.is_empty() {
                empty = false;
                body = body.child(self.panel_quiet_flows(
                    quiet,
                    model.quiet_lines_open(),
                    palette,
                    cx,
                ));
            }
        }
        match filter {
            // Nothing the filter keeps: the phone's words, so that a filter
            // is never on unseen.
            Some(filter) if !matched => {
                body = body.child(
                    div()
                        .debug_selector(|| "panel filtered empty".to_string())
                        .text_color(palette.faint)
                        .child(format!("No beads {}.", filter.words())),
                );
            }
            _ if empty => {
                body = body.child(match model.flows_too_old() {
                    true => lines_too_old(palette),
                    false => div().text_color(palette.faint).child("None in transit."),
                });
            }
            _ => {}
        }
        body
    }

    /// A depot's own page also shows full tracks for its idle flows.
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
                        .flex_row()
                        .items_center()
                        .h(px(36.))
                        .gap_2()
                        .cursor_pointer()
                        .hover(|style| style.text_color(palette.link))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select(to.clone(), window, cx)
                        }))
                        .child(
                            div()
                                .text_size(rems(super::home::SECTION_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(depot.name.clone()),
                        )
                        .child(super::ui::count_chip(depot.travelling, palette)),
                )
            });
        if !depot.error.is_empty() {
            section = section.child(
                div()
                    .text_sm()
                    .text_color(palette.faint)
                    .child(depot.error.clone()),
            );
        }
        for flow in Model::moving_flows(depot)
            .into_iter()
            .filter(|flow| filter.is_none_or(|filter| model.flow_matches(flow, filter)))
        {
            section = section
                .child(self.panel_track(model, depot, flow, pane_width, window, palette, cx));
        }
        if !headed {
            for flow in Model::quiet_flows(depot) {
                section = section
                    .child(self.panel_track(model, depot, flow, pane_width, window, palette, cx));
            }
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

    /// Several stages can be working at once.
    /// Size all labels first. On a long track keep the occupied stations named,
    /// then their neighbours, and keep every count within reach on narrow panes.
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
        panel_card(p)
            .px_4()
            .gap_2()
            .id(Self::flow_element_id("panel track", depot, flow))
            .debug_selector(move || format!("panel track {selector}"))
            .child(self.panel_track_head(depot, flow, on_you, pane_width, rem, p, cx))
            .child(self.stage_track(model, depot, flow, available, window, p, cx))
    }

    /// The same stations and wrapping rules on the overview, depot and line.
    /// Only a single line includes its backlog, outside the transit count.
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
            super::home::text_width(window, text, TYPE_META, FontWeight::MEDIUM).ceil()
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
                (priority, count, measure(&stage.stage) + rem * 0.375 + 2.)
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
        let tip = if stage.terminal {
            format!("{s} · End of flow")
        } else if stage.group.is_empty() {
            format!("{s} · Stage details")
        } else {
            format!("{s} · {}", stage_group_words(stage))
        };
        let show = move |this: &mut Footplate,
                         _: &gpui::ClickEvent,
                         _: &mut Window,
                         cx: &mut Context<Self>| {
            this.open_station(d.clone(), f.clone(), t.clone(), s.clone(), cx)
        };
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
            .cursor_pointer()
            .hover(|style| style.text_color(p.link))
            .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
            .on_click(cx.listener(show.clone()))
            .child(dot)
            .when(named, |e| {
                e.child(
                    div()
                        .debug_selector(move || label_id.clone())
                        .min_w_0()
                        .truncate()
                        .when(total > 0, |el| el.font_weight(FontWeight::MEDIUM))
                        .child(panel_stage_name(&stage.stage, false)),
                )
            });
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
            let mut summary = stage_name;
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
            let trigger = Button::new(SharedString::from(format!("count-{key}")))
                .debug_selector(move || count_id.clone())
                .ghost()
                .small()
                .min_w(px(24.))
                .px_1p5()
                .bg(p.open)
                .text_color(if matches { p.link } else { p.faint })
                .when(matches, |el| el.border_1().border_color(p.link))
                .accessibility_label(summary.clone())
                .tooltip(summary)
                .on_click(cx.listener(show))
                .child(div().text_size(rems(TYPE_META)).child(count_text.clone()));
            station = station.child(trigger);
        }
        station
    }

    /// The drawer scrolls the whole list, including on narrow windows.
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
        let now = self.dashboard.now();
        let mut beads = panel_beads(&stage.beads, asked, model.me(), model.waiting_too_old());
        if let Some(filter) = model
            .overview_filter()
            .filter(|_| model.selected() == Some(&Selected::Arrivals))
        {
            beads.sort_by_key(|b| !model::bead_matches_in(b, filter, asked));
        }
        for bead in beads {
            let id = bead.bead.clone();
            let age = model::waits(&bead.entered_stage_at, &now);
            let selector = format!("panel bead {id}");
            let you = chip_you(bead, model.me(), asked, model.waiting_too_old());
            let mut status = if bead.working {
                if bead.worker.is_empty() {
                    "Working".into()
                } else {
                    model::worker_session(&bead.worker).to_string()
                }
            } else if you {
                "Your turn".into()
            } else if !bead.remark.is_empty() {
                bead.remark.clone()
            } else if waits_for_seat(bead, stage) {
                "Waiting for a seat".into()
            } else {
                "Waiting".into()
            };
            if (you || bead.working) && model::is_late(&bead.remark) {
                status.push_str(&format!(" · {}", bead.remark));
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
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .font_weight(FontWeight::MEDIUM)
                        .child(bead.title.clone()),
                )
                .when(!age.is_empty(), |el| {
                    el.child(
                        div()
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(p.faint)
                            .child(age),
                    )
                });
            let identity = super::home::bead_identity(&id, p, cx)
                .text_size(rems(TYPE_META))
                .text_color(p.faint)
                .child("·")
                .child(
                    div()
                        .min_w_0()
                        .text_color(if bead.working { p.text } else { tint })
                        .child(status),
                );
            let content = super::home::bead_lines(title, identity).py_2();
            list = list.child(
                super::home::compact_bead_row(mark, content, p)
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .cursor_pointer()
                    .hover(|el| el.text_color(p.link))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_line_bead(id.clone(), window, cx);
                    })),
            );
        }
        list
    }

    /// One track's head above its stations: the flow's name with its
    /// type where typed, else its source, and at the right who the flow
    /// waits on with its backlog counted apart. It opens the flow's
    /// list. The head holds one line: the name ends in gpui's `truncate()`
    /// ellipsis at its width, and the chip with the meta stands whole at the right.
    /// Where the chip would leave too little width to read the flow name,
    /// it yields, as `panel_head_chip_fits` decides.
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
        let chip = if flow.flow_type.is_empty() {
            model::source_words(&flow.source)
        } else {
            flow.flow_type.clone()
        };
        let (mut status, tone) = flow_status(flow, on_you);
        let color = if tone == "you" {
            palette.text_accent
        } else {
            palette.faint
        };
        let counts = line_counts(flow, &HashSet::new(), "", false);
        if counts.waiting == 0 && counts.working == 0 && counts.held == 0 && tone != "you" {
            status = "Quiet".to_string();
        } else if counts.waiting > 0
            && (counts.working > 0 || counts.held > 0)
            && tone != "you"
            && pane_width > 32. * rem
        {
            status.push_str(&format!(" · {} waiting", counts.waiting));
        }
        // Keep held and backlog counts muted even beside a personal wait.
        let mut secondary = String::new();
        if counts.held > 0 && tone != "held" && pane_width > 32. * rem {
            secondary.push_str(&format!("· {} held", counts.held));
        }
        if counts.backlog > 0 {
            if !secondary.is_empty() {
                secondary.push(' ');
            }
            secondary.push_str(&format!("· {} backlog", counts.backlog));
        }
        let show_chip = panel_head_chip_fits(
            pane_width,
            rem,
            flow.name.chars().count(),
            chip.chars().count(),
            status.chars().count(),
            secondary.chars().count(),
        );
        let selector = format!("{} {}", depot.name, Self::flow_label(depot, flow));
        let to = Selected::Flow(
            depot.name.clone(),
            flow.name.clone(),
            flow.flow_type.clone(),
        );
        let name_selector = format!("panel head {selector} name");
        div()
            .id(Self::flow_element_id("panel head", depot, flow))
            .debug_selector({
                let selector = selector.clone();
                move || format!("panel head {selector}")
            })
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .min_h(px(24.))
            .cursor_pointer()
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
                    .font_weight(FontWeight::MEDIUM)
                    .child(text_measured(&name_selector, flow.name.clone())),
            )
            .when(show_chip, |el| {
                el.child(
                    div()
                        .debug_selector({
                            let selector = selector.clone();
                            move || format!("panel head {selector} chip")
                        })
                        .flex_none()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(format!("·  {chip}")),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .debug_selector({
                        let selector = selector.clone();
                        move || format!("panel head {selector} status")
                    })
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_META))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(status),
            )
            .when(!secondary.is_empty(), |el| {
                el.child(
                    div()
                        .debug_selector({
                            let selector = selector.clone();
                            move || format!("panel head {selector} backlog")
                        })
                        .flex_none()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(secondary),
                )
            })
    }

    /// One compact row per idle flow. A depot can serve several flows
    /// of the same name, so the target includes the flow type.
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
                Button::new("quiet lines")
                    .debug_selector(|| "quiet lines".to_string())
                    .ghost()
                    .small()
                    .gap_2()
                    .text_color(palette.faint)
                    .child(fold_chevron(open, palette.faint))
                    .child(
                        div()
                            .text_size(rems(TYPE_LABEL))
                            .child(format!("Quiet lines  {}", quiet.len())),
                    )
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
                    .cursor_pointer()
                    .hover(|style| style.bg(palette.hover))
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
                            .child(format!("{}  /  {label}", depot.name)),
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
                                .child(format!("{backlog} backlog")),
                        )
                    }),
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
            .rounded_lg()
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_row()
            .items_baseline()
            .gap_3()
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)))
            .child(
                grown(QUIET_NAME)
                    .flex_none()
                    .truncate()
                    .text_size(rems(TYPE_META))
                    .font_weight(FontWeight::MEDIUM)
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
                            .text_size(rems(TYPE_SECTION))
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
                    .rounded_lg()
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
                        kit_link("panel loose show".to_string(), "Show them").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.select(Selected::NoLine, window, cx)
                            }),
                        ),
                    ),
            )
    }

    /// The beads that wait on the person reading, above the table:
    /// the calls in the accent with the beads to move after them in
    /// quiet words, or the old yard's one accent line, as one link. A
    /// click opens the decisions mode, as Enter does with the focus on
    /// it.
    pub(crate) fn waits_banner(
        &self,
        accent: Option<String>,
        quiet: Option<String>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut banner = div()
            .id("waits banner")
            .debug_selector(|| "waits banner".to_string())
            .text_sm()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .track_focus(&self.waits_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| window.focus(&this.waits_focus, cx)),
            )
            .on_click(
                cx.listener(|this, _, window, cx| this.set_mode(Mode::Decisions, window, cx)),
            );
        let both = accent.is_some() && quiet.is_some();
        if let Some(words) = accent {
            banner = banner.child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.text_accent)
                    .child(words),
            );
        }
        if both {
            banner = banner.child(div().text_color(palette.faint).child("·"));
        }
        if let Some(words) = quiet {
            banner = banner.child(div().text_color(palette.faint).child(words));
        }
        banner
    }

    /// A depot opens every configured track, even when idle. Elsewhere
    /// contains the beads that don't belong to any of its stages.
    pub(crate) fn talk_flow(
        &self,
        model: &Model,
        line: &str,
        pane_width: f32,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let Some(depot) = model.depot(line) else {
            return pane
                .items_center()
                .justify_center()
                .text_color(palette.faint)
                .child("The depot is gone.");
        };
        let (icon, summary) = depot_summary(depot);
        let identity = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .debug_selector({
                        let line = line.to_string();
                        move || format!("flow head {line}")
                    })
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .min_w_0()
                    .truncate()
                    .child(line.to_string()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .when_some(icon, |row, icon| {
                        row.child(Icon::new(icon).xsmall().flex_shrink_0())
                    })
                    .child(div().min_w_0().child(summary)),
            );
        let head = div()
            .px_4()
            .py_2()
            .flex_none()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .items_center()
            .gap_2()
            .child(identity)
            .child(self.depot_button(palette, cx));
        let rem = f32::from(window.rem_size());
        let beside = super::metrics::context_beside(window.viewport_size().width, rem);
        let drawer = self.depot_drawer(depot, beside, palette, cx);
        let pane_width = if beside && drawer.is_some() {
            pane_width - super::metrics::CONTEXT_WIDTH * (rem / 16.).max(1.)
        } else {
            pane_width
        };
        let mono = select::mono(cx);
        let mut list = div()
            .id("flow")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .p_4()
            .flex()
            .flex_col()
            .gap_3();
        // The list takes vertical moves alone: gpui hands a wheel move
        // to every scroller under the pointer and spends a move along
        // one axis on a scroller of the other, so the horizontal moves
        // meant for the flows' columns would scroll the list as well.
        list.style().restrict_scroll_to_axis = Some(true);
        list = list.child(self.panel_depot(
            model, depot, false, None, mono, pane_width, window, palette, cx,
        ));
        if depot.flows.is_empty() && depot.elsewhere.is_empty() {
            list = list.child(div().text_color(palette.faint).child("None in transit."));
        }
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .flex()
            .child(
                pane.children(self.reconnect_strip(palette))
                    .child(head)
                    .child(list),
            )
            .children(drawer)
    }

    /// A single line opens on its stage track and grouped bead list.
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
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let rem = f32::from(window.rem_size());
        let (Some(data), Some(flow)) = (model.depot(depot), model.flow(depot, name, flow_type))
        else {
            return pane
                .items_center()
                .justify_center()
                .text_color(palette.faint)
                .child("The flow is gone.");
        };
        let pane = pane
            .children(self.reconnect_strip(palette))
            .child(self.flow_list_head(model, data, flow, palette, cx));
        if model.building() {
            return pane.child(
                self.flow_build(model, depot, name, flow_type, pane_width, rem, palette, cx),
            );
        }
        let mono = select::mono(cx);
        let now = self.dashboard.now().to_utc();
        let mut list = div()
            .id("flow list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .flex()
            .flex_col();
        let line = flow.name.clone();
        list = list.child(
            div()
                .debug_selector(move || format!("flow strip {line}"))
                .flex_none()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(palette.line)
                .child(self.stage_track(
                    model,
                    data,
                    flow,
                    (pane_width - 2. * rem).max(1.),
                    window,
                    palette,
                    cx,
                )),
        );
        let mut empty = true;
        for stage in &flow.stages {
            if stage.beads.is_empty() && !Model::flow_has_landings_at(flow, &stage.stage) {
                continue;
            }
            empty = false;
            list = list.child(self.flow_group(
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
        if empty {
            list = list.child(
                div()
                    .p_4()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child("No beads on this line."),
            );
        }
        pane.child(list)
    }

    /// Build keeps its depot picker and pending edits in the same header.
    pub(crate) fn flow_list_head(
        &self,
        model: &Model,
        data: &FlowDepot,
        flow: &Flow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let depot = data.name.as_str();
        let to = Selected::Line(depot.to_string());
        let building = model.building();
        let working = flow
            .stages
            .iter()
            .find(|s| s.beads.iter().any(|b| b.working))
            .map(|stage| super::build::BuildPick {
                depot: depot.into(),
                flow: flow.name.clone(),
                flow_type: flow.flow_type.clone(),
                stage: stage.stage.clone(),
            });
        let (key, label, next) = if building {
            ("exit line edit", "Exit edit mode", FlowView::List)
        } else {
            ("edit line", "Edit line", FlowView::Build)
        };
        div()
            .px_4()
            .py_2p5()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .when(building, |el| {
                el.child(self.build_depot_picker(depot))
                    .child(div().flex_1())
                    .when(model.changes_count(depot) != (0, 0), |el| {
                        el.child(self.build_changes(model, depot, palette, cx))
                    })
                    .when(model.can_write(model::YARDMASTER), |el| {
                        let label = if model.beside() {
                            "Hide chat"
                        } else {
                            "Ask Yardmaster"
                        };
                        el.child(
                            Button::new("build chat")
                                .debug_selector(|| "build chat".into())
                                .ghost()
                                .small()
                                .icon(IconName::MessageCircle)
                                .text_color(palette.faint)
                                .label(label)
                                .tooltip(format!("{label}  ·  Alt+Y"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_build_chat(window, cx)
                                })),
                        )
                    })
            })
            .when(!building, |el| {
                el.child(
                    div()
                        .flex_1()
                        .min_w(rems(10.))
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .gap_1p5()
                        .child(
                            div()
                                .id("line depot")
                                .debug_selector({
                                    let key = format!("flow depot {depot} {}", flow.name);
                                    move || key.clone()
                                })
                                .min_w_0()
                                .truncate()
                                .text_color(palette.faint)
                                .text_size(rems(TYPE_TITLE))
                                .cursor_pointer()
                                .hover(|s| s.text_color(palette.text))
                                .child(depot.to_owned())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.select(to.clone(), window, cx)
                                })),
                        )
                        .child(
                            div()
                                .text_size(rems(TYPE_BODY))
                                .text_color(palette.faint)
                                .child("›"),
                        )
                        .child(
                            div()
                                .debug_selector({
                                    let (depot, flow) = (depot.to_string(), flow.name.clone());
                                    move || format!("flow head {depot} {flow}")
                                })
                                .min_w_0()
                                .truncate()
                                .text_size(rems(TYPE_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(Self::flow_label(data, flow)),
                        ),
                )
            })
            .when(building || model.is_operator(), |el| {
                el.child(
                    Button::new(key)
                        .label(label)
                        .small()
                        .ghost()
                        .text_color(palette.faint)
                        .debug_selector(move || key.to_owned())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            window.focus(&this.focus, cx);
                            // Start with the active stage when both panes fit. A stage
                            // already inspected or a pending edit takes precedence.
                            if next == FlowView::Build
                                && this.build_pick.is_none()
                                && this.build_plus.is_none()
                                && super::metrics::build_rail(
                                    f32::from(window.viewport_size().width) - super::metrics::RAIL,
                                    f32::from(window.rem_size()),
                                )
                                .is_some()
                            {
                                this.build_pick = working.clone();
                            }
                            this.set_flow_view(next, cx)
                        })),
                )
            })
    }

    /// Fold the rows together, leaving the stage count and capacity visible.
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
        let has_landings = Model::flow_has_landings_at(flow, &stage.stage);
        let count = stage.beads.len() + if has_landings { flow.landings.len() } else { 0 };
        let stage_name = stage.stage.clone();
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
        let mut group = div().flex_none().flex().flex_col().pt_2().child(
            div()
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
                .cursor_pointer()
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
                        .child(stage_name),
                )
                .child(
                    super::ui::count_chip(count, palette)
                        .flex_none()
                        .debug_selector({
                            let key =
                                format!("flow group count {} {} {count}", flow.name, stage.stage);
                            move || key.clone()
                        }),
                )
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
                ),
        );
        if folded {
            return group.into_any_element();
        }
        let inset = |row: gpui::Stateful<Div>, i: usize| {
            row.mx_4()
                .when(i > 0, |row| row.border_t_1().border_color(palette.line))
        };
        for (i, bead) in stage.beads.iter().enumerate() {
            let row = self.flow_bead_row(model, flow, stage, bead, now, mono.clone(), palette, cx);
            group = group.child(inset(row, i));
        }
        if has_landings {
            for (i, landing) in flow.landings.iter().enumerate() {
                let row = self.line_item(
                    &landing.bead,
                    &landing.title,
                    landed_age(&model::waits(&landing.landed_at, now)),
                    outcome_glyph(model::Outcome::Approved, 14., palette.faint).into_any_element(),
                    true,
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
    /// — the backlog's with the stage past it instead. A click previews
    /// the bead in the sidebar.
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
    ) -> gpui::Stateful<Div> {
        let name = &bead.bead;
        let meta = match stage.stage.as_str() {
            "backlog" => next_stage(flow)
                .map(|next| format!("→ {next}"))
                .unwrap_or_default(),
            _ => {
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
                if waits_for_seat(bead, stage) {
                    parts.push("waits for a seat".to_string());
                }
                if parts.is_empty() && !bead.remark.is_empty() {
                    parts.push(bead.remark.clone());
                }
                parts.join(" · ")
            }
        };
        let mark: AnyElement = match stage.stage.as_str() {
            "backlog" => div()
                .size(px(10.))
                .rounded_full()
                .flex_none()
                .border_1()
                .border_color(palette.faint)
                .into_any_element(),
            _ if bead.working => lamp_dot("moving", format!("flow mark {name}"), palette)
                .map(|dot| dot.into_any_element())
                .unwrap_or_else(|| div().size(px(8.)).flex_none().into_any_element()),
            _ if chip_you(
                bead,
                model.me(),
                &model.on_you_beads(),
                model.waiting_too_old(),
            ) =>
            {
                lamp_dot("you", format!("flow mark {name}"), palette)
                    .map(|dot| dot.into_any_element())
                    .unwrap_or_else(|| div().size(px(8.)).flex_none().into_any_element())
            }
            _ => div().size(px(8.)).flex_none().into_any_element(),
        };
        self.line_item(name, &bead.title, meta, mark, false, mono, palette, cx)
    }

    /// Keep the mark, short ID, title and status aligned across all stages.
    #[allow(clippy::too_many_arguments)]
    fn line_item(
        &self,
        name: &str,
        title: &str,
        meta: String,
        mark: AnyElement,
        landed: bool,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let id_to_open = name.to_owned();
        let selector = if landed {
            format!("flow landed {name}")
        } else {
            format!("flow row {name}")
        };
        let title_selector = format!("{selector} title");
        let meta_selector = format!("{selector} meta");
        let mut id = grown(FLOW_ID)
            .flex_none()
            .truncate()
            .text_size(rems(TYPE_CODE))
            .text_color(palette.faint)
            .child(short_bead(name));
        if let Some(mono) = mono {
            id = id.font_family(mono);
        }
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .h(px(40.))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .when(self.drawer.as_deref() == Some(name), |row| {
                row.text_color(palette.link)
            })
            .hover(|style| style.text_color(palette.link))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_bead_sidebar(&id_to_open, window, cx)
            }))
            .child(
                div()
                    .w(px(14.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(mark),
            )
            .child(id)
            .child(
                div()
                    .debug_selector({
                        let title_selector = title_selector.clone();
                        move || title_selector.clone()
                    })
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_BODY))
                    .child(text_measured(&title_selector, title.to_owned())),
            )
            .child(
                div()
                    .debug_selector({
                        let meta_selector = meta_selector.clone();
                        move || meta_selector.clone()
                    })
                    .min_w_0()
                    .max_w(relative(0.45))
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(text_measured(&meta_selector, meta)),
            )
    }

    /// The line's Elsewhere column: its head with its count, then its
    /// beads as cards, under the flows.
    pub(crate) fn elsewhere_column(
        &self,
        depot: &FlowDepot,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut column = grown(LINE_COLUMN).flex_none().flex().flex_col();
        for bead in &depot.elsewhere {
            column = column.child(self.elsewhere_card(bead, mono.clone(), palette, cx));
        }
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "elsewhere".to_string())
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Elsewhere"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "elsewhere count".to_string())
                            .text_sm()
                            .text_color(palette.faint)
                            .flex_none()
                            .child(bead_words(depot.elsewhere.len())),
                    ),
            )
            .child(column)
    }

    /// A bead outside the stages of this depot's flows.
    fn elsewhere_card(
        &self,
        row: &FlowBead,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let which = "elsewhere card";
        let bead = row.bead.clone();
        let id_to_open = row.bead.clone();
        let tip = worker_words(row).map(|(tip, _)| tip);
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let color = remark_color(&row.remark, &row.tone, &row.held_by, me, palette);
        let mut meta = Vec::new();
        if !row.worker.is_empty() {
            meta.push(format!("worked by {}", row.worker));
        }
        let mut card = div()
            .id(SharedString::from(format!("{which} {bead}")))
            .debug_selector({
                let bead = bead.clone();
                move || format!("{which} {bead}")
            })
            .mt_2()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(palette.line)
            .bg(palette.side)
            .flex()
            .flex_col()
            .gap_1()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_line_bead(id_to_open.clone(), window, cx)
            }))
            .when_some(tip, |el, tip| {
                el.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            });
        let mut code = div()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(palette.text)
            .child(short_bead(&row.bead));
        if let Some(mono) = mono.clone() {
            code = code.font_family(mono);
        }
        card = card.child(code).child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .debug_selector({
                    let bead = bead.clone();
                    move || format!("{which} title {bead}")
                })
                .child(row.title.clone()),
        );
        if !meta.is_empty() {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(palette.faint)
                    .debug_selector({
                        let bead = bead.clone();
                        move || format!("{which} meta {bead}")
                    })
                    .child(meta.join(" · ")),
            );
        }
        let mut expected = div()
            .text_xs()
            .text_color(palette.faint)
            .debug_selector({
                let bead = bead.clone();
                move || format!("{which} expected {bead}")
            })
            .child(row.expected.clone());
        if let Some(mono) = mono {
            expected = expected.font_family(mono);
        }
        card = card.child(expected);
        if !row.remark.is_empty() {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(color)
                    .debug_selector({
                        let bead = bead.clone();
                        move || format!("{which} remark {bead}")
                    })
                    .child(you_first(&row.remark, me)),
            );
        }
        card
    }

    /// One bead travelling with no line: the title, the expected
    /// arrival in mono at the row's end, and faint the id and remark on
    /// the second line, in the plain list newest change first. A click
    /// opens the details.
    pub(crate) fn no_line_bead_row(
        &self,
        row: &FlowBead,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bead = row.bead.clone();
        let sel = Selected::Bead(row.bead.clone());
        let el = div()
            .id(SharedString::from(format!("no line bead {bead}")))
            .debug_selector({
                let bead = bead.clone();
                move || format!("no line bead {bead}")
            })
            .mx_1()
            .px_2()
            .py_1p5()
            .rounded_md()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .cursor_pointer()
            .border_1()
            .border_color(rgba(0x00000000))
            .hover(|style| style.border_color(palette.line))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)));
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let remark = remark_color(&row.remark, &row.tone, &row.held_by, me, palette);
        let mut time = div()
            .flex_none()
            .debug_selector({
                let bead = bead.clone();
                move || format!("no line bead time {bead}")
            })
            .text_color(match row.expected.as_str() {
                "—" => palette.faint,
                _ => palette.text,
            })
            .child(row.expected.clone());
        if let Some(mono) = mono {
            time = time.font_family(mono);
        }
        el.child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .debug_selector({
                            let bead = bead.clone();
                            move || format!("no line bead title {bead}")
                        })
                        .child(row.title.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(palette.faint)
                                .debug_selector({
                                    let bead = bead.clone();
                                    move || format!("no line bead sub {bead}")
                                })
                                .child(bead.clone()),
                        )
                        .children((!row.remark.is_empty()).then(|| {
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(remark)
                                .debug_selector({
                                    let bead = bead.clone();
                                    move || format!("no line bead remark {bead}")
                                })
                                .child(format!("· {}", row.remark))
                        })),
                ),
        )
        .child(time)
    }

    /// The beads travelling with no line: a plain list, newest change
    /// first, each row the title with the expected arrival and remark.
    /// No flows, no stages, no lamps, because a bead with no depot
    /// travels no flow.
    pub(crate) fn talk_no_line(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let head = div()
            .p_3()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .flex_col()
            .child(
                div()
                    .debug_selector(|| "no line head".to_string())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(model::NO_FLOW),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette.faint)
                    .child(model.no_line_row().map(|row| row.line).unwrap_or_default()),
            );
        let mono = select::mono(cx);
        let mut list = div()
            .id("no line")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .p_4()
            .flex()
            .flex_col()
            .gap_3();
        for row in model.unassigned() {
            list = list.child(self.no_line_bead_row(row, mono.clone(), palette, cx));
        }
        if model.unassigned().is_empty() {
            list = list.child(div().text_color(palette.faint).child("None in transit."));
        }
        pane.children(self.reconnect_strip(palette))
            .child(head)
            .child(list)
    }
}
