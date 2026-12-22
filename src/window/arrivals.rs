//! The timetable's views: the arrivals pane with its panel of
//! tracks and departures board, the lines' flows, and the beads that
//! travel with no line.

use std::collections::HashSet;

use gpui::{
    AnyElement, Context, Div, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px,
    relative, rems, rgba,
};
use gpui_kit::component::{
    Disableable as _, Selectable as _, Sizable as _,
    button::{Button, ButtonGroup, ButtonRounded},
    tooltip::Tooltip,
};

use super::Footplate;
use super::ask::section_head;
use super::metrics::{
    BACKLOG_TITLES, BOARD_BEAD, BOARD_EXPECTED, BOARD_LINE, BOARD_PLATFORM, BOARD_REMARK, FLOW_ID,
    LINE_COLUMN, LINE_HEAD, QUIET_NAME, ROW_MARK, TRACK_STATION, flow_strip_overflows, grown,
    panel_head_chip_fits,
};
use super::metrics::{ROW_LAMP, ROW_LAMP_GAP, SUB_ROW_INDENT};
use super::panel::{
    buffer_stop, column_rule, lines_too_old, panel_card, panel_stage_name, waits_head,
};
use super::screen::screen_control;
use super::ui::{fold_chevron, kit_link, outcome_glyph, text_measured};
use super::words::{
    bead_words, chip_you, decide_move_words, depot_lamp, flow_path, flow_status, flow_words,
    headcode_color, lamp_dot, landed_age, line_counts, moving_quiet_words, moving_tip, next_stage,
    on_you_words, panel_beads, remark_color, stage_group_words, stage_lamp, stage_state,
    station_node, waiting_words, waits_for_seat, with_beads_words, worker_words, your_turn_tip,
};
use crate::api::{Arrival, Flow, FlowBead, FlowDepot, FlowLanding, FlowStage};
use crate::model::{
    self, FlowView, Mode, Model, OverviewFilter, Selected, short_bead, stage_age, you_first,
};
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

/// One head stat's words: the numeral semibold in `strong`, and the rest
/// of its words after it in `quiet`: the text colour and the quiet one,
/// rust for both where the stat waits on the reader, faint for both where
/// it takes no press.
fn stat_words(words: String, strong: gpui::Rgba, quiet: gpui::Rgba) -> Vec<Div> {
    let (count, rest) = match words.split_once(' ') {
        Some((count, rest)) => (count.to_string(), rest.to_string()),
        None => (words, String::new()),
    };
    let mut shown = vec![
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(strong)
            .child(count),
    ];
    if !rest.is_empty() {
        shown.push(div().text_color(quiet).child(rest));
    }
    shown
}

/// What one row of Lines' column holds, in the shape every list's row has:
/// the lamp's room at its left (a dot where it has a state), its name at
/// the label size with a count or state word at its right, in `right`'s
/// colour, and a quiet line under the name.
fn lines_row(
    lamp: Option<AnyElement>,
    name: String,
    right: (String, gpui::Rgba),
    sub: Option<String>,
    palette: Palette,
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
            .children(sub.map(|sub| {
                div()
                    .truncate()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(sub)
            }))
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

    /// The timetable's list: the arrivals row with the yard-wide
    /// travelling total, then the depots with beads — each active depot
    /// with its flows nested under it, No flow while beads travel with
    /// none — and the quiet depots folded under Quiet depots.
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
        if !active.is_empty() || !model.unassigned().is_empty() {
            let rows = active.len() + usize::from(!model.unassigned().is_empty());
            body = body.child(section_head("Depots", with_beads_words(rows), palette));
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
                div()
                    .id("quiet")
                    .debug_selector(|| "quiet".to_string())
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(rems(TYPE_META))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.faint)
                    .hover(|style| style.text_color(palette.text))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_quiet(cx)))
                    .child("Quiet depots")
                    .child(
                        div()
                            .font_weight(FontWeight::NORMAL)
                            .child(quiet.len().to_string()),
                    )
                    .child(div().flex_1())
                    .child(div().flex_none().child(fold_chevron(open, palette.faint))),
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
        self.column(body, palette, top, window, cx)
    }

    /// One tree row's shell: the list row's shape — the open row filled,
    /// a row under the pointer told by its hairline — opening `to`.
    fn tree_row(
        &self,
        id: String,
        to: Selected,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .mx_1()
            .my_0p5()
            .px_2()
            .py_1p5()
            .rounded_md()
            .flex()
            .items_start()
            .cursor_pointer()
            .border_1()
            .border_color(rgba(0x00000000))
            .when(open, |el| el.bg(palette.open))
            .when(!open, |el| {
                el.hover(|style| style.border_color(palette.line))
            })
            .on_click(cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)))
    }

    /// Whether the depot's tree row stands open: its board, one of its
    /// flows, or a travelling bead opened from its board.
    fn depot_open(model: &Model, depot: &str) -> bool {
        let back = Selected::Line(depot.to_string());
        model.selected() == Some(&back)
            || matches!(model.selected(), Some(Selected::Flow(name, _, _)) if name == depot)
            || matches!(model.selected(), Some(Selected::Bead(_))) && model.bead_back() == back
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
        let travelling = model.travelling();
        let right = match travelling {
            0 => "none".to_string(),
            travelling => travelling.to_string(),
        };
        self.tree_row(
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
            (right, palette.faint),
            Some("every depot's flows".to_string()),
            palette,
        ))
    }

    /// The Arrivals row of the list: the beads in transit by when each is
    /// expected, the board the Overview's selection shows with its flag set.
    pub(crate) fn eta_tree_row(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.tree_row(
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
            (String::new(), palette.faint),
            Some("when each bead is expected".to_string()),
            palette,
        ))
    }

    /// One depot's tree row: its lamp, its name, and at the right how
    /// many wait on the reader in rust, else its travelling total; under
    /// it its transit with its moving and quiet flows. It opens the
    /// depot's board, and stands open for its flows too, which the pane
    /// opens.
    pub(crate) fn depot_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let on_you = model.depot_on_you(&depot.name);
        let right = match on_you {
            0 => (depot.travelling.to_string(), palette.faint),
            _ => (on_you_words(on_you), palette.text_accent),
        };
        let mut sub = format!("{} in transit", depot.travelling);
        if let Some(flows) = moving_quiet_words(
            Model::moving_flows(depot).len(),
            Model::quiet_flows(depot).len(),
        ) {
            sub.push_str(&format!(" · {flows}"));
        }
        let on_you_beads = model.on_you_beads();
        let me = model.me();
        let waiting_too_old = model.waiting_too_old();
        let lamp = lamp_dot(
            depot_lamp(depot, &on_you_beads, me, waiting_too_old),
            format!("row lamp {}", depot.name),
            palette,
        );
        self.tree_row(
            format!("row {}", depot.name),
            Selected::Line(depot.name.clone()),
            Self::depot_open(model, &depot.name),
            palette,
            cx,
        )
        .children(lines_row(
            lamp.map(IntoElement::into_any_element),
            depot.name.clone(),
            right,
            Some(sub),
            palette,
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
            palette,
            cx,
        )
        .children(lines_row(
            None,
            model::NO_FLOW.to_string(),
            (travelling.to_string(), palette.faint),
            Some("beads moving with no stages".to_string()),
            palette,
        ))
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

    /// One flow's row under its open depot's, in the shape of every list
    /// row: its lamp (none on a quiet flow), its name, and at its right how
    /// many wait on the reader in rust where any do, else what is worked,
    /// else its travelling total, a quiet flow's backlog instead. It opens
    /// the flow's list, and stands open while the flow or a bead opened
    /// from it does.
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
        let right = match (quiet, on_you, counts.working) {
            (_, on_you, _) if on_you > 0 => (on_you.to_string(), palette.text_accent),
            (_, _, working) if working > 0 => (format!("{working} working"), palette.faint),
            (true, _, _) => match counts.backlog {
                0 => ("quiet".to_string(), palette.faint),
                backlog => (format!("{backlog} backlog"), palette.faint),
            },
            (false, _, _) => (Model::flow_travelling(flow).to_string(), palette.faint),
        };
        let lamp = (!quiet)
            .then(|| {
                lamp_dot(
                    counts.lamp,
                    format!("flow lamp {} {label}", depot.name),
                    palette,
                )
            })
            .flatten();
        let back = Selected::Flow(
            depot.name.clone(),
            flow.name.clone(),
            flow.flow_type.clone(),
        );
        let open = model.selected() == Some(&back)
            || matches!(model.selected(), Some(Selected::Bead(_))) && model.bead_back() == back;
        let selector = format!("flow row {} {label}", depot.name);
        self.tree_row(selector, back, open, palette, cx)
            .pl(px(SUB_ROW_INDENT))
            .children(lines_row(
                lamp.map(IntoElement::into_any_element),
                label,
                right,
                None,
                palette,
            ))
    }

    /// One quiet depot's tree row under the Quiet depots head: its name
    /// with its backlog where any waits, else that nothing is in transit.
    /// It opens the depot's board.
    pub(crate) fn quiet_tree_row(
        &self,
        model: &Model,
        depot: &FlowDepot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sub = match Model::depot_backlog(depot) {
            0 => "nothing in transit".to_string(),
            backlog => format!("{backlog} backlog"),
        };
        self.tree_row(
            format!("row {}", depot.name),
            Selected::Line(depot.name.clone()),
            Self::depot_open(model, &depot.name),
            palette,
            cx,
        )
        .children(lines_row(
            None,
            depot.name.clone(),
            (String::new(), palette.faint),
            Some(sub),
            palette,
        ))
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
    pub(crate) const ARRIVALS_TIP: &str =
        "overview: every depot's flows, with the beads travelling them";

    /// What the Arrivals board's tooltip says, in one line.
    pub(crate) const ETA_TIP: &str = "arrivals: the beads in transit by when each is expected";

    /// The arrivals pane: the panel of tracks, or the departures
    /// board under the head's toggle. The head carries the travelling
    /// words, the panel's summary where it stands, and the toggle. The
    /// form of the yard's first line stands in the panel's place.
    pub(crate) fn talk_arrivals(
        &self,
        model: &Model,
        pane_width: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = div().flex_1().min_w_0().h_full().flex().flex_col();
        let head = self.arrivals_head(model, palette, cx);
        let body = match (self.new_line_form(), model.departures()) {
            (Some(form), _) => div()
                .id("first line form")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.decision)
                .child(self.build_new_line_block(model, form, pane_width, palette, cx))
                .into_any_element(),
            (None, true) => self.departures_board(model, palette, cx).into_any_element(),
            (None, false) => self
                .panel(model, pane_width, rem, palette, cx)
                .into_any_element(),
        };
        pane.children(self.reconnect_strip(palette))
            .child(head)
            .child(body)
    }

    /// The arrivals pane's head: the title with the Panel/Departures
    /// toggle at its right, the travelling words under it, and the
    /// head's stats where it stands on the panel. The stats stand
    /// full-width under the title's row, wrapping where they cannot
    /// hold one line down to the floor.
    pub(crate) fn arrivals_head(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let travelling = model.travelling();
        // The view names itself: the tracks of every depot, or the board of
        // when each bead is expected.
        let (title, tip, sub) = match model.departures() {
            false => (
                "Overview",
                Self::ARRIVALS_TIP,
                match travelling {
                    0 => "none in transit".to_string(),
                    travelling => format!("{travelling} in transit across all flows"),
                },
            ),
            true => (
                "Arrivals",
                Self::ETA_TIP,
                match travelling {
                    0 => "none in transit".to_string(),
                    travelling => format!("{travelling} in transit, by when each is expected"),
                },
            ),
        };
        div()
            .px_4()
            .py_2p5()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .flex_col()
            .gap_2()
            // The title with the choice of how the arrivals show beside it,
            // and the count under both: the choice reads as the view's own,
            // not as a control of the window's.
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .id("arrivals head")
                                    .debug_selector(|| "arrivals head".to_string())
                                    .text_size(rems(TYPE_TITLE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                                    .child(title),
                            ),
                    )
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(sub),
                    ),
            )
            .children(self.panel_stats(model, palette, cx))
    }

    /// The head's stats over the panel, as the phone's five: in transit,
    /// moving, your turn, held and late, each a pill that narrows the
    /// panel in place to the flows with a matching bead. In transit is
    /// every flow, picked where no filter is on; a press on the picked
    /// pill brings every flow back. A pill at none is faint and takes no
    /// press, unless it is the picked one, so a filter is never on
    /// unseen. No pill opens anything: Decide stays the place to act.
    /// Never on the departures board, whose banner counts the waits.
    pub(crate) fn panel_stats(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if model.departures() {
            return None;
        }
        let stats = model.overview_stats();
        let picked = model.overview_filter();
        let split = model.working_split();
        let pills: [(&'static str, Option<OverviewFilter>, usize, Option<String>); 5] = [
            ("stat transit", None, stats.in_transit, None),
            (
                "stat moving",
                Some(OverviewFilter::Moving),
                stats.moving,
                moving_tip(stats.moving, &split),
            ),
            (
                "stat turn",
                Some(OverviewFilter::YourTurn),
                stats.your_turn,
                match stats.your_turn {
                    0 => None,
                    _ => your_turn_tip(model.waiting_too_old(), stats.to_decide, stats.to_move),
                },
            ),
            ("stat held", Some(OverviewFilter::Held), stats.held, None),
            ("stat late", Some(OverviewFilter::Late), stats.late, None),
        ];
        let mut row = div()
            .debug_selector(|| "panel stats".to_string())
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_1p5();
        for (id, filter, count, tip) in pills {
            let words = match filter {
                None => format!("{count} in transit"),
                Some(filter) => format!("{count} {}", filter.words()),
            };
            let is_picked = picked == filter;
            let live = count > 0 || is_picked;
            let you = filter == Some(OverviewFilter::YourTurn) && count > 0;
            let (strong, quiet) = match (live, you) {
                (false, _) => (palette.faint, palette.faint),
                (true, true) => (palette.text_accent, palette.text_accent),
                (true, false) => (palette.text, palette.faint),
            };
            let mut pill = Button::new(id)
                .outline()
                .small()
                .rounded(ButtonRounded::Large)
                .gap_1p5()
                .debug_selector(move || id.to_string())
                // Unpicked pills stand on the ground in a hairline, so
                // that the picked one's fill and stronger edge read: the
                // kit's outline fill is the hover colour already.
                .map(|el| match is_picked {
                    true => el.bg(palette.hover).border_color(palette.strong),
                    false => el.bg(palette.ground).border_color(palette.line),
                })
                .when(you, |el| el.border_color(palette.accent))
                .children(stat_words(words, strong, quiet))
                .when(filter == Some(OverviewFilter::Moving) && count > 0, |el| {
                    el.children(lamp_dot("moving", "stat moving dot".to_string(), palette))
                })
                .when_some(tip, |el, tip| el.tooltip(tip));
            pill = match live {
                true => pill.on_click(cx.listener(move |this, _, _, cx| {
                    let to = match is_picked {
                        true => None,
                        false => filter,
                    };
                    this.set_overview_filter(to, cx)
                })),
                false => pill.disabled(true),
            };
            // The picked pill says so to a test as well as to the eye.
            row = row.child(
                div()
                    .flex_none()
                    .when(is_picked, |el| {
                        el.debug_selector(move || format!("{id} picked"))
                    })
                    .child(pill),
            );
        }
        Some(row)
    }

    /// The departures board under the toggle: the served rows flat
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

    /// The arrivals panel: the legend, then one section per depot
    /// with beads in transit — each moving flow a track of stations
    /// with its beads' chips on them, each quiet flow one line of its
    /// path — and the beads with no flow in their own section. The
    /// panel scrolls down over the sections; a track scrolls sideways
    /// past the pane's edge.
    pub(crate) fn panel(
        &self,
        model: &Model,
        pane_width: f32,
        rem: f32,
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
        let first_line = self.first_line_block(model, palette, cx);
        let lineless = first_line.is_some();
        body = body.children(first_line);
        // A head pill's filter keeps the depots with a matching flow or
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
            if empty {
                empty = false;
                body = body.child(self.panel_legend(palette));
            }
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
            // Nothing the filter keeps: the phone's words, so that a filter
            // is never on unseen.
            Some(filter) if !matched => {
                body = body.child(
                    div()
                        .debug_selector(|| "panel filtered empty".to_string())
                        .text_color(palette.faint)
                        .child(format!("Nothing {}.", filter.words())),
                );
            }
            _ if empty && !lineless => {
                body = body.child(match model.flows_too_old() {
                    true => lines_too_old(palette),
                    false => div().text_color(palette.faint).child("None in transit."),
                });
            }
            _ => {}
        }
        body
    }

    /// What the tracks' nodes say, each with its word: a crew stage, a
    /// people stage, crew working, waiting on the reader, the end of
    /// the flow.
    pub(crate) fn panel_legend(&self, palette: Palette) -> impl IntoElement + use<> {
        let mut legend = div()
            .debug_selector(|| "panel legend".to_string())
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_x_4()
            .gap_y_1();
        for (node, words) in [
            ("crew", "crew stage"),
            ("people", "people stage"),
            ("work", "crew working"),
            ("you", "waiting on you"),
            ("end", "end of the flow"),
        ] {
            legend = legend.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(Self::panel_node(node, palette))
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(words),
                    ),
            );
        }
        legend
    }

    /// One depot's section on the panel: its head with its transit and
    /// its flows, its error where its flows could not be read, one
    /// track per moving flow in the served order, its quiet flows as
    /// one-liners, and its Elsewhere beads' line where beads stand in
    /// no stage of its flows. The head opens the depot's page; on that page
    /// (`headed` false) the section stands with no head, and its Elsewhere
    /// beads stand each as a card. The rows never shrink: squeezed, their
    /// cards would spill over the next row, so the panel scrolls instead.
    /// With the Overview's `filter` on, only the tracks with a matching
    /// bead stand, whole, with no quiet flows, and the Elsewhere line only
    /// where one of its beads matches; the error line stands whatever.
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
        let mut sub = match depot.travelling {
            0 => "nothing in transit".to_string(),
            travelling => format!("{travelling} in transit"),
        };
        let flows = flow_words(depot.flows.len());
        if !flows.is_empty() {
            sub.push_str(&format!(" · {flows}"));
        }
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
                        .items_baseline()
                        .gap_2()
                        .cursor_pointer()
                        .hover(|style| style.bg(palette.hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select(to.clone(), window, cx)
                        }))
                        .child(
                            div()
                                .text_size(rems(TYPE_SECTION))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(depot.name.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(sub),
                        ),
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
    /// the flow's list; the card reads rust-edged where any of its
    /// beads waits on the reader.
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
            .w_full()
            .min_w_0()
            .overflow_x_scroll();
        let stages: Vec<&FlowStage> = flow
            .stages
            .iter()
            .filter(|stage| stage.stage != "backlog")
            .collect();
        let last = stages.len().saturating_sub(1);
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
            .when(on_you > 0, |el| el.border_color(palette.accent))
            .child(self.panel_track_head(depot, flow, on_you, pane_width, rem, palette, cx))
            .child(stations)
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
        let chip = match flow.flow_type.is_empty() {
            false => format!("type {}", flow.flow_type),
            true => model::source_words(&flow.source),
        };
        let (status, tone) = flow_status(flow, on_you);
        let color = match tone {
            "you" => palette.text_accent,
            "working" => palette.ok,
            _ => palette.text,
        };
        let counts = line_counts(flow, &HashSet::new(), "", false);
        let backlog = format!("· {} backlog", counts.backlog);
        // The name identifies where the chip classifies: where showing the
        // chip leaves the name narrower than both itself and four readable
        // chars with an ellipsis, the chip yields.
        let show_chip = panel_head_chip_fits(
            pane_width,
            rem,
            flow.name.chars().count(),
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
            .items_baseline()
            .gap_2()
            .pb_3()
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(move |this, _, window, cx| this.select(to.clone(), window, cx)))
            .child(
                div()
                    .debug_selector({
                        let name_selector = name_selector.clone();
                        move || name_selector.clone()
                    })
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_LABEL))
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
                        .rounded(px(4.))
                        .border_1()
                        .border_color(palette.line)
                        .px_1()
                        .text_size(rems(TYPE_CODE))
                        .text_color(palette.faint)
                        .child({
                            let mut chip = div().child(chip);
                            if let Some(mono) = select::mono(cx) {
                                chip = chip.font_family(mono);
                            }
                            chip
                        }),
                )
            })
            .child(
                div()
                    .debug_selector({
                        let selector = selector.clone();
                        move || format!("panel head {selector} status")
                    })
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(status),
            )
            .child(
                div()
                    .debug_selector({
                        let selector = selector.clone();
                        move || format!("panel head {selector} backlog")
                    })
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(backlog),
            )
    }

    /// One stage's station on the track: the node on the track's line
    /// with its name under it, and the beads' chips under that. The
    /// line runs through the node row, stopping at the track's ends;
    /// the stations share the card's width down to their narrowest,
    /// past which the track scrolls. A press on the node or the name
    /// opens the stage's context drawer; the chips keep their own taps.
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
        let press_selector = format!("panel station {selector} {}", stage.stage);
        let on_you = model.on_you_beads();
        let me = model.me();
        let waiting_too_old = model.waiting_too_old();
        let node = station_node(stage, &on_you, me, waiting_too_old);
        // The node and the name stand in the press that opens the
        // stage's context drawer; the chips stand past it, with their
        // own taps.
        let press = div()
            .id(SharedString::from(format!("{press_selector} open")))
            .debug_selector({
                let press_selector = press_selector.clone();
                move || format!("{press_selector} open")
            })
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap_1p5()
            .cursor_pointer()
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
                    .child(div().h(px(2.)).flex_1().rounded_full().bg(match first {
                        true => rgba(0x00000000),
                        false => palette.strong,
                    }))
                    .child(Self::panel_node(node, palette).debug_selector({
                        let (selector, stage, node) =
                            (selector.clone(), stage.stage.clone(), node.to_string());
                        move || format!("panel node {selector} {stage} {node}")
                    }))
                    .child(div().h(px(2.)).flex_1().rounded_full().bg(match last {
                        true => rgba(0x00000000),
                        false => palette.strong,
                    })),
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
                    .when(lit || open, |el| el.font_weight(FontWeight::MEDIUM))
                    .text_center()
                    .child(panel_stage_name(&stage.stage, false)),
            );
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
        match panel_beads(&stage.beads, &on_you, me, waiting_too_old).as_slice() {
            [] => {}
            [one] => {
                chips = chips.child(self.panel_chip(
                    one,
                    &on_you,
                    me,
                    waiting_too_old,
                    mono,
                    palette,
                    cx,
                ));
            }
            [one, two] => {
                chips = chips.child(self.panel_chip(
                    one,
                    &on_you,
                    me,
                    waiting_too_old,
                    mono.clone(),
                    palette,
                    cx,
                ));
                chips = chips.child(self.panel_chip(
                    two,
                    &on_you,
                    me,
                    waiting_too_old,
                    mono,
                    palette,
                    cx,
                ));
            }
            [one, hidden @ ..] => {
                chips = chips.child(self.panel_chip(
                    one,
                    &on_you,
                    me,
                    waiting_too_old,
                    mono,
                    palette,
                    cx,
                ));
                chips = chips.child(
                    div()
                        .debug_selector({
                            let (selector, stage) = (selector.clone(), stage.stage.clone());
                            move || format!("panel more {selector} {stage}")
                        })
                        .h(px(20.))
                        .px_1p5()
                        .rounded_full()
                        .border_1()
                        .border_color(palette.strong)
                        .bg(palette.ground)
                        .text_size(rems(TYPE_CODE))
                        .text_color(palette.text)
                        .flex()
                        .flex_row()
                        .items_center()
                        .child(format!("+{}", hidden.len())),
                );
            }
        }
        station.child(chips)
    }

    /// A station's node: the plain crew dot, the hollow people ring,
    /// the working ring, the rust fill waiting on the reader, or the
    /// end square. The rings are one dot inside another, since the kit
    /// draws no border widths of its own.
    fn panel_node(node: &str, palette: Palette) -> gpui::Div {
        let dot = |fill: gpui::Rgba| {
            div()
                .size(px(14.))
                .rounded_full()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .bg(fill)
        };
        match node {
            "people" => dot(palette.faint).child(
                div()
                    .size(px(10.))
                    .rounded_full()
                    .flex_none()
                    .bg(palette.raised),
            ),
            "work" => dot(palette.ok).child(
                div()
                    .size(px(8.))
                    .rounded_full()
                    .flex_none()
                    .bg(palette.raised),
            ),
            "you" => dot(palette.accent),
            "end" => div()
                .size(px(14.))
                .rounded_sm()
                .flex_none()
                .bg(palette.faint),
            _ => dot(palette.strong),
        }
    }

    /// One bead's chip on its station: the short handle in mono,
    /// opening the bead. A bead waiting on the reader reads rust
    /// filled; a worked bead reads semibold; a held or stalled bead
    /// reads red on the plain chip. Hovering a worked chip says which
    /// session works it, with its group, kind and model.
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
        let name = bead.bead.clone();
        let tip = worker_words(bead).map(|(tip, _)| tip);
        let you = chip_you(bead, me, asked, waiting_too_old);
        let color = match you {
            true => palette.on_accent,
            false => headcode_color(
                bead.working,
                &bead.remark,
                &bead.tone,
                &bead.held_by,
                me,
                palette,
            ),
        };
        let mut text = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(rems(TYPE_CODE))
            .text_color(color)
            .when(bead.working, |el| el.font_weight(FontWeight::SEMIBOLD))
            .child(short_bead(&bead.bead));
        if let Some(mono) = mono {
            text = text.font_family(mono);
        }
        div()
            .id(SharedString::from(format!("panel chip {name}")))
            .debug_selector({
                let name = name.clone();
                move || format!("panel chip {name}")
            })
            .h(px(20.))
            .px_1p5()
            .rounded_full()
            .border_1()
            .border_color(match you {
                true => palette.accent,
                false => palette.strong,
            })
            .bg(match you {
                true => palette.accent,
                false => palette.ground,
            })
            .flex()
            .flex_row()
            .items_center()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .when_some(tip, |el, tip| {
                el.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
            .child(text)
    }

    /// The depot's quiet flows as one line each: the name, the path
    /// of its stages, and its backlog. Each opens the flow's list. The
    /// path and name end in gpui's `truncate()` ellipsis at their widths.
    pub(crate) fn panel_quiet_flows(
        &self,
        depot: &FlowDepot,
        quiet: Vec<&Flow>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut rows = div()
            .debug_selector({
                let depot = depot.name.clone();
                move || format!("panel quiet flows {depot}")
            })
            .w_full()
            .min_w_0()
            .flex_none()
            .flex()
            .flex_col()
            .rounded_lg()
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .overflow_hidden();
        for (at, flow) in quiet.iter().enumerate() {
            let label = Self::flow_label(depot, flow);
            let path = flow_path(flow);
            let backlog = format!("{} backlog", model::backlog_count(flow));
            let path_selector = format!("panel quiet {} {label} path", depot.name);
            let to = Selected::Flow(
                depot.name.clone(),
                flow.name.clone(),
                flow.flow_type.clone(),
            );
            rows = rows.child(
                div()
                    .id(Self::flow_element_id("panel quiet", depot, flow))
                    .debug_selector({
                        let (depot, label) = (depot.name.clone(), label.clone());
                        move || format!("panel quiet {depot} {label}")
                    })
                    .px_3()
                    .py_2()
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
                        grown(QUIET_NAME)
                            .flex_none()
                            .min_w_0()
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_META))
                            .font_weight(FontWeight::MEDIUM)
                            .child(label),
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
                    .child(
                        div()
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(backlog),
                    ),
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
                    .child(match depot.elsewhere.len() {
                        1 => "1 bead stands in no stage of these flows".to_string(),
                        elsewhere => {
                            format!("{elsewhere} beads stand in no stage of these flows")
                        }
                    }),
            )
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
        let words = match travelling {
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

    /// One depot's page: its head, then its flows as the Overview draws
    /// them, for this depot alone (its moving flows as tracks with their
    /// beads on their stations, its quiet ones a line each, its beads in no
    /// stage of them under Elsewhere), so that a depot, quiet or moving,
    /// reads as the one picture the Overview is. A flow's head opens its
    /// list; a bead's chip its details.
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
            return pane
                .items_center()
                .justify_center()
                .text_color(palette.faint)
                .child("The depot is gone.");
        };
        let head = div()
            .p_3()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .flex_col()
            .child(
                div()
                    .debug_selector({
                        let line = line.to_string();
                        move || format!("flow head {line}")
                    })
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(line.to_string()),
            )
            .child(div().text_sm().text_color(palette.faint).child(format!(
                        "{} · {}",
                        model
                            .line_rows()
                            .iter()
                            .find(|row| row.name == line)
                            .map(|row| row.line.clone())
                            .unwrap_or_default(),
                        flow_words(depot.flows.len())
                    )));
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
            model, depot, false, None, mono, pane_width, rem, palette, cx,
        ));
        if depot.flows.is_empty() && depot.elsewhere.is_empty() {
            list = list.child(div().text_color(palette.faint).child("None in transit."));
        }
        pane.children(self.reconnect_strip(palette))
            .child(head)
            .child(list)
    }

    /// One flow's pane, opened from the tree: its crumbs with the
    /// List/Board toggle, then its list — the stages' strip, the
    /// grouping line, and its beads grouped by stage with the empty
    /// stages folded — or its board under the toggle, the depot board's
    /// columns for this flow alone.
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
            return pane
                .items_center()
                .justify_center()
                .text_color(palette.faint)
                .child("The flow is gone.");
        };
        let head = self.flow_list_head(model, depot, flow, palette, cx);
        let mono = select::mono(cx);
        let now = chrono::Utc::now();
        let mut list = div()
            .id("flow list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .flex()
            .flex_col();
        match model.flow_view() {
            // Build is its own body: a track that scrolls both ways.
            FlowView::Build => {}
            FlowView::Board => {
                list = list.child(
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .child(self.flow_section(model, flow, &now, mono, palette, cx)),
                );
            }
            FlowView::List => {
                list = list
                    .child(self.flow_strip(model, depot, flow, pane_width, rem, palette, cx))
                    .child(
                        div()
                            .px_4()
                            .py_2()
                            .border_b_1()
                            .border_color(palette.line)
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child("Grouped by stage · moving a bead goes through a Decide card"),
                    );
                for stage in &flow.stages {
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
                list = list.child(self.flow_empty_fold(model, depot, flow, palette, cx));
            }
        }
        let body = match model.flow_view() {
            FlowView::Build => {
                self.flow_build(model, depot, name, flow_type, pane_width, rem, palette, cx)
            }
            FlowView::Board | FlowView::List => list.into_any_element(),
        };
        pane.children(self.reconnect_strip(palette))
            .child(head)
            .child(body)
    }

    /// The flow pane's head: the depot with the flow under it and the
    /// flow's source, with the List/Board/Build segmented at the right. The
    /// depot opens the depot's board. Under Build the depot is a picker in
    /// the crumbs' place, over the depots that have a flow to draw.
    pub(crate) fn flow_list_head(
        &self,
        model: &Model,
        depot: &str,
        flow: &Flow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = model.flow_view();
        let to = Selected::Line(depot.to_string());
        let building = view == FlowView::Build;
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
            // The picker holds its width, so that the segmented stands under
            // it where the pane is too narrow for both.
            .when(building, |el| {
                el.child(self.build_depot_picker(depot))
                    .child(div().flex_1())
                    // What Build holds unsaved, with Undo and Save, stands
                    // beside the views so that they do not move with it.
                    .child(self.build_changes(model, depot, palette, cx))
            })
            .when(!building, |el| {
                el.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_baseline()
                        .gap_1p5()
                        .child(
                            kit_link(
                                format!("flow depot {depot} {}", flow.name),
                                depot.to_string(),
                            )
                            .text_size(rems(TYPE_BODY))
                            .on_click(cx.listener(
                                move |this, _, window, cx| this.select(to.clone(), window, cx),
                            )),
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
                                .text_size(rems(TYPE_BODY))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(flow.name.clone()),
                        )
                        .when(!flow.source.is_empty(), |el| {
                            let mut source = div()
                                .debug_selector({
                                    let (depot, flow) = (depot.to_string(), flow.name.clone());
                                    move || format!("flow source {depot} {flow}")
                                })
                                .text_size(rems(TYPE_CODE))
                                .text_color(palette.faint)
                                .child(model::source_words(&flow.source));
                            if let Some(mono) = select::mono(cx) {
                                source = source.font_family(mono);
                            }
                            el.child(source)
                        }),
                )
            })
            // How far the providers are used, before the views.
            .children(self.usage_chip(model, palette, cx))
            .child(div().flex_none().child(
                ButtonGroup::new("flow view").outline().small().children(
                    FlowView::ALL.into_iter().map(|to| {
                        let word = to.label();
                        Button::new(SharedString::from(format!("flow {}", word.to_lowercase())))
                            .label(word)
                            .selected(to == view)
                            .tab_stop(false)
                            .debug_selector(move || format!("flow {}", word.to_lowercase()))
                            .on_click(cx.listener(move |this, _, _, cx| this.set_flow_view(to, cx)))
                    }),
                ),
            ))
    }

    /// The flow's stages as a strip: each but the backlog's a knot on
    /// the track with its name, the stages with beads named with their
    /// count, the landed end with its served landing rows. It scrolls
    /// sideways past the pane's edge, where the track runs on a tie with
    /// a › stands at the edge to say so. A press on a knot opens the
    /// stage's context drawer, as a press on a panel station does.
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
            .px_4()
            .py_3();
        let mut labels: Vec<usize> = Vec::new();
        let stages: Vec<&FlowStage> = flow
            .stages
            .iter()
            .filter(|stage| stage.stage != "backlog")
            .collect();
        for (at, stage) in stages.iter().enumerate() {
            if at > 0 {
                strip = strip.child(
                    div()
                        .w(px(20.))
                        .h(px(2.))
                        .mx_1p5()
                        .flex_none()
                        .bg(palette.strong),
                );
            }
            let mut label = stage.stage.clone();
            let mut on = false;
            if !stage.beads.is_empty() {
                label.push_str(&format!(" · {}", stage.beads.len()));
                on = true;
            }
            if Self::flow_has_landings_at(flow, &stage.stage) {
                on = true;
            }
            labels.push(label.chars().count());
            let knot = match station_node(stage, &on_you, me, waiting_too_old) {
                "end" => div()
                    .size(px(10.))
                    .rounded_sm()
                    .flex_none()
                    .bg(palette.faint),
                "you" => div()
                    .size(px(10.))
                    .rounded_full()
                    .flex_none()
                    .bg(palette.accent),
                "work" => div()
                    .size(px(10.))
                    .rounded_full()
                    .flex_none()
                    .border_1()
                    .border_color(palette.ok),
                "people" if stage.human => div()
                    .size(px(10.))
                    .rounded_full()
                    .flex_none()
                    .border_1()
                    .border_color(palette.faint),
                _ => div()
                    .size(px(10.))
                    .rounded_full()
                    .flex_none()
                    .bg(palette.strong),
            };
            let knot_open = self.context.as_ref().is_some_and(|open| {
                open.stands_on(depot, &flow.name, &flow.flow_type, &stage.stage)
            });
            let (knot_depot, knot_flow, knot_type, knot_stage) = (
                depot.to_string(),
                flow.name.clone(),
                flow.flow_type.clone(),
                stage.stage.clone(),
            );
            let knot_selector = format!("flow knot {} {}", flow.name, stage.stage);
            strip = strip.child(
                div()
                    .id(SharedString::from(knot_selector.clone()))
                    .debug_selector({
                        let knot_selector = knot_selector.clone();
                        move || knot_selector.clone()
                    })
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap_1p5()
                    .cursor_pointer()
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
                            .text_color(match on || knot_open {
                                true => palette.text,
                                false => palette.faint,
                            })
                            .when(on || knot_open, |el| el.font_weight(FontWeight::MEDIUM))
                            .child(label),
                    ),
            );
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
                    div()
                        .debug_selector({
                            let flow = flow.name.clone();
                            move || format!("flow strip more {flow}")
                        })
                        .flex_none()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .pl_2()
                        .pr_4()
                        .child(div().w(px(20.)).h(px(2.)).flex_none().bg(palette.strong))
                        .child(
                            div()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child("›"),
                        ),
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
        let words = match stage.stage.as_str() {
            "backlog" => format!("{} · {}", stage.beads.len(), stage_group_words(stage)),
            _ if stage.terminal => {
                let mut parts = Vec::new();
                if !stage.beads.is_empty() {
                    parts.push(bead_words(stage.beads.len()));
                }
                parts.push("the end of the flow".to_string());
                parts.join(" · ")
            }
            _ => format!("{} · {}", stage.beads.len(), stage_group_words(stage)),
        };
        let stage_name = stage.stage.clone();
        let group_words = words;
        let mark: AnyElement = match stage.stage.as_str() {
            "backlog" => div()
                .size(px(10.))
                .rounded_full()
                .flex_none()
                .border_1()
                .border_color(palette.faint)
                .into_any_element(),
            _ if stage.terminal => {
                outcome_glyph(model::Outcome::Approved, ROW_MARK, palette.ok).into_any_element()
            }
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
            .map(|dot| dot.into_any_element())
            .unwrap_or_else(|| div().size(px(8.)).flex_none().into_any_element()),
        };
        let folded = model.stage_folded(depot, &flow.name, &flow.flow_type, &stage.stage);
        let (depot_name, flow_name, flow_type, stage_key) = (
            depot.to_string(),
            flow.name.clone(),
            flow.flow_type.clone(),
            stage.stage.clone(),
        );
        let mut group = div().flex().flex_col().child(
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
                .bg(palette.side)
                .border_b_1()
                .border_color(palette.line)
                .flex()
                .flex_row()
                .items_center()
                .gap_2p5()
                .cursor_pointer()
                .hover(|style| style.bg(palette.hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_stage_fold(&depot_name, &flow_name, &flow_type, &stage_key, cx)
                }))
                .child(mark)
                .child(
                    div()
                        .text_size(rems(TYPE_SECTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .min_w_0()
                        .max_w(relative(0.5))
                        .truncate()
                        .overflow_hidden()
                        .child(stage_name),
                )
                .child(
                    div()
                        .debug_selector({
                            let (flow, stage, words) =
                                (flow.name.clone(), stage.stage.clone(), group_words.clone());
                            move || format!("flow group words {flow} {stage} {words}")
                        })
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .overflow_hidden()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(group_words),
                )
                // The chevron stands at the head's right end, so that the
                // mark, the name and the words stand where they did.
                .child(
                    div()
                        .debug_selector({
                            let (flow, stage) = (flow.name.clone(), stage.stage.clone());
                            move || format!("flow group chevron {flow} {stage}")
                        })
                        .flex_none()
                        .child(fold_chevron(!folded, palette.faint)),
                ),
        );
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
    /// — the backlog's with the stage past it instead. A click opens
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
        let sel = Selected::Bead(bead.bead.clone());
        let name = bead.bead.clone();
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
        let title_selector = format!("flow row {name} title");
        let meta_selector = format!("flow row {name} meta");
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
        let mut id = grown(FLOW_ID)
            .flex_none()
            .truncate()
            .text_size(rems(TYPE_CODE))
            .text_color(palette.faint)
            .child(short_bead(&bead.bead));
        if let Some(mono) = mono {
            id = id.font_family(mono);
        }
        div()
            .id(SharedString::from(format!("flow row {name}")))
            .debug_selector({
                let name = name.clone();
                move || format!("flow row {name}")
            })
            .h(px(40.))
            .px_4()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .child(mark)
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
                    .child(text_measured(&title_selector, bead.title.clone())),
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

    /// One bead that landed under the flow's landed end: its mark, its
    /// short id, its title, and how long ago it landed. A click opens
    /// the bead whole, as a card's click does; the Bead call serves
    /// closed beads.
    pub(crate) fn flow_landing_row(
        &self,
        landing: &FlowLanding,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let name = landing.bead.clone();
        let sel = Selected::Bead(landing.bead.clone());
        let meta = landed_age(&model::waits(&landing.landed_at, now));
        let mut id = grown(FLOW_ID)
            .flex_none()
            .truncate()
            .text_size(rems(TYPE_CODE))
            .text_color(palette.faint)
            .child(short_bead(&landing.bead));
        if let Some(mono) = mono {
            id = id.font_family(mono);
        }
        div()
            .id(SharedString::from(format!("flow landed {name}")))
            .debug_selector({
                let name = name.clone();
                move || format!("flow landed {name}")
            })
            .h(px(40.))
            .px_4()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .child(outcome_glyph(
                model::Outcome::Approved,
                ROW_MARK,
                palette.ok,
            ))
            .child(id)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_BODY))
                    .child(landing.title.clone()),
            )
            .child(
                div()
                    .min_w_0()
                    .max_w(relative(0.45))
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(meta),
            )
    }

    /// The flow's empty stages folded to one row: their count with
    /// their names, unfolding to a head each. Nothing where every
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
            1 => "1 empty stage".to_string(),
            empty => format!("{empty} empty stages"),
        };
        let names = empty
            .iter()
            .map(|stage| stage.stage.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        let mut fold = div().flex().flex_col().child(
            div()
                .id(SharedString::from(format!(
                    "flow empty {depot} {}",
                    flow.name
                )))
                .debug_selector({
                    let (depot, flow) = (depot.to_string(), flow.name.clone());
                    move || format!("flow empty {depot} {flow}")
                })
                .w_full()
                .px_4()
                .py_2()
                .bg(palette.side)
                .border_b_1()
                .border_color(palette.line)
                .flex()
                .flex_row()
                .items_center()
                .gap_2p5()
                .cursor_pointer()
                .hover(|style| style.bg(palette.hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_empty_stages(&depot_name, &flow_name, &flow_type, cx)
                }))
                .child(fold_chevron(open, palette.faint))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .overflow_hidden()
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
                        .child(names),
                ),
        );
        if open {
            for stage in empty {
                fold = fold.child(
                    div()
                        .debug_selector({
                            let (flow, stage) = (flow.name.clone(), stage.stage.clone());
                            move || format!("flow empty stage {flow} {stage}")
                        })
                        .px_4()
                        .py_2()
                        .border_b_1()
                        .border_color(palette.line)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(div().size(px(10.)).flex_none())
                        .child(
                            div()
                                .text_size(rems(TYPE_SECTION))
                                .font_weight(FontWeight::SEMIBOLD)
                                .min_w_0()
                                .truncate()
                                .overflow_hidden()
                                .child(stage.stage.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child("empty"),
                        ),
                );
            }
        }
        fold.into_any_element()
    }

    /// The line's Elsewhere column: its head with its count, then its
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

    /// One flow's section: the flow name with its type where typed and
    /// its source, then its stages in travel order as columns — the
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
            .overflow_x_scroll()
            .flex()
            .flex_row();
        // The columns take horizontal moves alone and leave the
        // vertical ones to the list, for the same reason as the list.
        columns.style().restrict_scroll_to_axis = Some(true);
        for stage in &flow.stages {
            columns = columns.child(match stage.stage.as_str() {
                "backlog" => self
                    .backlog_column(
                        flow,
                        stage,
                        &on_you,
                        model.me(),
                        model.waiting_too_old(),
                        palette,
                        cx,
                    )
                    .into_any_element(),
                _ => self
                    .stage_column(
                        flow,
                        stage,
                        &on_you,
                        model.me(),
                        model.waiting_too_old(),
                        now,
                        mono.clone(),
                        palette,
                        cx,
                    )
                    .into_any_element(),
            });
        }
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .debug_selector({
                                let flow = flow.name.clone();
                                move || format!("flow {flow}")
                            })
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(flow.name.clone()),
                    )
                    .child(div().text_xs().text_color(palette.faint).child(
                        match flow.flow_type.is_empty() {
                            true => model::source_words(&flow.source),
                            false => {
                                format!(
                                    "{} · {}",
                                    flow.flow_type,
                                    model::source_words(&flow.source)
                                )
                            }
                        },
                    )),
            )
            .child(columns)
    }

    /// One stage's column: its name with the group words under it and
    /// the track as the head's rule, then one card per bead. The
    /// terminal stage reads terminal with the buffer stop, and lists
    /// under it what landed there in the trailing 24 hours; an empty
    /// stage says nothing stands here.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stage_column(
        &self,
        flow: &Flow,
        stage: &FlowStage,
        on_you: &HashSet<&str>,
        me: &str,
        waiting_too_old: bool,
        now: &chrono::DateTime<chrono::Utc>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let lamp = stage_lamp(stage, on_you, me, waiting_too_old);
        let mut column = grown(LINE_COLUMN)
            .debug_selector({
                let (flow, stage) = (flow.name.clone(), stage.stage.clone());
                move || format!("column {flow} {stage}")
            })
            .flex_none()
            .border_l_1()
            .border_color(palette.line)
            .px_2()
            .flex()
            .flex_col()
            .child(
                div().flex().flex_col().pb_1().child(
                    // The name over two group lines, bottom-aligned:
                    // the rules stand level across columns.
                    div()
                        .min_h(rems(LINE_HEAD))
                        .flex()
                        .flex_col()
                        .justify_end()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .children(lamp_dot(
                                    lamp,
                                    format!("column {} {} lamp", flow.name, stage.stage),
                                    palette,
                                ))
                                .child(
                                    div()
                                        .debug_selector({
                                            let (flow, stage) =
                                                (flow.name.clone(), stage.stage.clone());
                                            move || format!("column {flow} {stage} head")
                                        })
                                        .truncate()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(stage.stage.clone()),
                                ),
                        )
                        .child(match stage.terminal {
                            true => div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .text_color(palette.faint)
                                .child("terminal")
                                .child(buffer_stop(
                                    format!("column {} {} stop", flow.name, stage.stage),
                                    palette,
                                ))
                                .into_any_element(),
                            false => div()
                                .debug_selector({
                                    let (flow, stage) = (flow.name.clone(), stage.stage.clone());
                                    move || format!("column {flow} {stage} group")
                                })
                                .text_xs()
                                .text_color(palette.faint)
                                .child(stage_group_words(stage))
                                .into_any_element(),
                        }),
                ),
            )
            .child(column_rule(lamp, stage.human, palette).debug_selector({
                let (flow, stage) = (flow.name.clone(), stage.stage.clone());
                move || format!("column {flow} {stage} rule")
            }));
        // What landed stands under the landed station alone — the
        // stage the list stands it under — and any other column
        // draws the stages' beads and nothing else.
        let landings = match Self::flow_has_landings_at(flow, &stage.stage) {
            true => flow.landings.as_slice(),
            false => &[],
        };
        if stage.beads.is_empty() && landings.is_empty() {
            column = column.child(
                div()
                    .debug_selector({
                        let (flow, stage) = (flow.name.clone(), stage.stage.clone());
                        move || format!("column {flow} {stage} empty")
                    })
                    .pt_2()
                    .text_xs()
                    .text_color(palette.faint)
                    .child("nothing here"),
            );
        }
        for bead in &stage.beads {
            column =
                column.child(self.bead_card(bead, Some(stage), now, mono.clone(), palette, cx));
        }
        for landing in landings {
            column = column.child(self.landing_row(flow, stage, landing, now, palette, cx));
        }
        column
    }

    /// One bead that landed under the flow's landed station: its title
    /// with its headcode and how long ago it landed faint under it, in
    /// the served order, newest first. A tap opens the bead whole, as a
    /// card's tap does; the Bead call serves closed beads. Scoped to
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
        let meta = [
            short_bead(&landing.bead),
            landed_age(&model::waits(&landing.landed_at, now)),
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        div()
            .id(SharedString::from(format!("landing {scope}")))
            .debug_selector({
                let scope = scope.clone();
                move || format!("landing {scope}")
            })
            .pt_2()
            .flex()
            .flex_col()
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
            .child(
                div()
                    .debug_selector({
                        let scope = scope.clone();
                        move || format!("landing title {scope}")
                    })
                    .truncate()
                    .text_sm()
                    .child(landing.title.clone()),
            )
            .child(
                div()
                    .debug_selector({
                        let scope = scope.clone();
                        move || format!("landing meta {scope}")
                    })
                    .text_xs()
                    .text_color(palette.faint)
                    .child(meta),
            )
    }

    /// One flow's backlog column: its name with the group words under
    /// it and the track as the head's rule, then its count with the
    /// first titles as plain rows and "+N more" past them. A title's
    /// click opens its bead.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn backlog_column(
        &self,
        flow: &Flow,
        stage: &FlowStage,
        on_you: &HashSet<&str>,
        me: &str,
        waiting_too_old: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let lamp = stage_lamp(stage, on_you, me, waiting_too_old);
        let mut column = grown(LINE_COLUMN)
            .debug_selector({
                let flow = flow.name.clone();
                move || format!("column {flow} backlog")
            })
            .flex_none()
            .border_l_1()
            .border_color(palette.line)
            .px_2()
            .flex()
            .flex_col()
            .child(
                div().flex().flex_col().pb_1().child(
                    // The name over two group lines, bottom-aligned:
                    // the rules stand level across columns.
                    div()
                        .min_h(rems(LINE_HEAD))
                        .flex()
                        .flex_col()
                        .justify_end()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .children(lamp_dot(
                                    lamp,
                                    format!("column {} backlog lamp", flow.name),
                                    palette,
                                ))
                                .child(
                                    div()
                                        .debug_selector({
                                            let flow = flow.name.clone();
                                            move || format!("column {flow} backlog head")
                                        })
                                        .truncate()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(stage.stage.clone()),
                                ),
                        )
                        .child(
                            div()
                                .debug_selector({
                                    let flow = flow.name.clone();
                                    move || format!("column {flow} backlog group")
                                })
                                .text_xs()
                                .text_color(palette.faint)
                                .child(stage_group_words(stage)),
                        ),
                ),
            )
            .child(column_rule(lamp, stage.human, palette).debug_selector({
                let flow = flow.name.clone();
                move || format!("column {flow} backlog rule")
            }))
            .child(
                div()
                    .debug_selector({
                        let flow = flow.name.clone();
                        move || format!("column {flow} backlog count")
                    })
                    .pt_2()
                    .text_xs()
                    .text_color(palette.faint)
                    .child(waiting_words(stage.beads.len())),
            );
        for bead in stage.beads.iter().take(BACKLOG_TITLES) {
            let sel = Selected::Bead(bead.bead.clone());
            let title = bead.bead.clone();
            column =
                column.child(
                    div()
                        .id(SharedString::from(format!("backlog title {title}")))
                        .debug_selector({
                            let title = title.clone();
                            move || format!("backlog title {title}")
                        })
                        .truncate()
                        .text_xs()
                        .py_0p5()
                        .cursor_pointer()
                        .hover(|style| style.bg(palette.hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select(sel.clone(), window, cx)
                        }))
                        .child(bead.title.clone()),
                );
        }
        let rest = stage.beads.len().saturating_sub(BACKLOG_TITLES);
        if rest > 0 {
            column = column.child(
                div()
                    .debug_selector({
                        let flow = flow.name.clone();
                        move || format!("backlog more {flow}")
                    })
                    .pt_1()
                    .text_xs()
                    .text_color(palette.faint)
                    .child(format!("+{rest} more")),
            );
        }
        column
    }

    /// One bead's card in a stage column or the Elsewhere column: the
    /// headcode and the title, then who works it, how long it has stood
    /// at its stage and that it waits for a seat, each where it holds,
    /// the expected arrival in mono, and the remark in its tone.
    /// `stage` names where it stands; Elsewhere's cards stand in none,
    /// and read `elsewhere card` for the tests where a stage's reads
    /// `card`. A click opens the bead's details, and hovering a worked
    /// card says which session works it, with its group, kind and model.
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
        if stage.is_some_and(|stage| waits_for_seat(row, stage)) {
            meta.push("waits for a seat".to_string());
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
            .on_click(cx.listener(move |this, _, window, cx| this.select(sel.clone(), window, cx)))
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
