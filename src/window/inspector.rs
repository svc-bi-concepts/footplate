//! The bead sidebar and the bead over the whole pane: a toolbar, the title and
//! where the bead is, which stay in view, and three tabs (Description,
//! Activity, Details), each with a scroll of its own.
use super::ui::{
    button_plain, button_symbol, in_row, kit_link, outcome_glyph, text_measured, tip_of, tip_words,
    tipped,
};
use super::{Footplate, MAC, expanded_text_key, keys::spell, metrics};
use crate::{
    api,
    model::{self, ArrivalDetail, Model},
    names, select,
    theme::{Palette, TYPE_BODY, TYPE_META, TYPE_TITLE},
};
use gpui::{
    ClipboardItem, Context, Div, Focusable as _, FontWeight, MouseButton, ScrollHandle,
    SharedString, Window, div, prelude::*, px, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Sizable as _, button::Button, tab::TabBar};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

/// The bead sidebar's width before it is dragged, and its widest.
const WIDTH: f32 = 420.;
const WIDEST: f32 = 600.;
/// What Work's page keeps beside the sidebar; with less the sidebar stands
/// over it.
const WORK_BESIDE: f32 = 580.;

#[derive(Default)]
pub(super) struct Inspector {
    pub(super) width: f32,
    drag: Option<(f32, f32)>,
    pub(super) line_return: Option<LineReturn>,
    pub(super) side: Tabs,
    full: Tabs,
    full_scroll: ScrollHandle,
    stage: Option<StageRead>,
    expanded: HashSet<u64>,
    long: HashSet<u64>,
    measured_at: (u32, u32),
    copied: Option<Instant>,
}

/// The Lines pane and its stage drawer keep independent scroll positions.
pub(super) struct LineReturn {
    pane: ScrollHandle,
    stage: Option<super::context::ContextOpen>,
    sidebar: Option<String>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum BeadTab {
    #[default]
    Description,
    Activity,
    Details,
}

#[derive(Default)]
pub(super) struct Tabs {
    pub(super) tab: BeadTab,
    timeline: ScrollHandle,
    details: ScrollHandle,
}

impl Tabs {
    pub(super) fn scroll<'a>(&'a self, description: &'a ScrollHandle) -> &'a ScrollHandle {
        match self.tab {
            BeadTab::Description => description,
            BeadTab::Activity => &self.timeline,
            BeadTab::Details => &self.details,
        }
    }
}

impl Inspector {
    fn tabs(&self, full: bool) -> &Tabs {
        if full { &self.full } else { &self.side }
    }
    fn tabs_mut(&mut self, full: bool) -> &mut Tabs {
        if full { &mut self.full } else { &mut self.side }
    }
    /// Whether the open bead's page draws its asks' cards and its moves: one
    /// opened from Lines has them under its Description alone.
    pub(super) fn page_has_cards(&self) -> bool {
        self.line_return.is_none() || self.full.tab == BeadTab::Description
    }
    pub(super) fn scroll<'a>(&'a self, full: bool, drawer: &'a ScrollHandle) -> &'a ScrollHandle {
        if full {
            self.full.scroll(&self.full_scroll)
        } else {
            self.side.scroll(drawer)
        }
    }
}

/// The button that copies the bead's id.
const COPY_ID: &str = "copy bead identifier";

// A Line contains the operator's other routes and prompts. Keep only the
// matching stage's public-facing instructions and destinations in the view.
#[derive(Clone, PartialEq)]
struct StageKey {
    depot: String,
    flow: String,
    flow_type: String,
    source: String,
    stage: String,
}

struct Instructions {
    file: Option<(String, String)>,
    outcomes: Vec<api::LineOutcome>,
}

impl StageKey {
    fn read(&self, line: api::Line) -> Option<Instructions> {
        if line.depot != self.depot {
            return None;
        }
        let flow = line.flows.into_iter().find(|f| {
            f.name == self.flow
                && f.flow_type == self.flow_type
                && (self.source.is_empty() || f.comes_from(&self.source))
        })?;
        let stage = flow.stages.into_iter().find(|s| s.stage == self.stage)?;
        Some(Instructions {
            file: stage.stage_file.map(|f| (f.path, model::plain(&f.text))),
            outcomes: stage.outcomes,
        })
    }
}

struct StageRead {
    key: StageKey,
    request: std::rc::Rc<()>,
    result: Option<Result<Option<Instructions>, String>>,
}

/// The stage a bead's head names (`shown`), with its id under the pointer.
fn stage_told(el: Div, bead: &str, shown: &str, real: &str) -> gpui::AnyElement {
    if shown == real {
        return el.into_any_element();
    }
    let key = format!("bead status {bead}");
    let el = el.id(SharedString::from(key.clone()));
    super::ui::tipped_row(el, &key, tip_words(real.to_string())).into_any_element()
}

/// Why the bead stands still, under its head, and what the yard says is not
/// met: both whole, where a row has them under the pointer.
pub(super) fn still_line(still: &super::words::Still, bead: &str, p: Palette) -> Div {
    let at = format!("bead still {bead}");
    div()
        .flex()
        .flex_col()
        .debug_selector({
            let at = at.clone();
            move || at.clone()
        })
        .child(
            div()
                .text_size(rems(TYPE_META))
                .text_color(p.text)
                .child(text_measured(&at, super::words::capital(&still.words))),
        )
        .when(!still.why.is_empty(), |el| {
            el.child(quiet(p, super::words::begun(&still.why)))
        })
}

pub(super) fn bead_location<'a>(
    m: &'a Model,
    id: &str,
) -> Option<(&'a str, &'a api::Flow, &'a str)> {
    for depot in m.depots() {
        for flow in &depot.flows {
            if let Some(stage) = flow
                .stages
                .iter()
                .find(|s| s.beads.iter().any(|b| b.bead == id))
            {
                return Some((&depot.name, flow, &stage.stage));
            }
            if flow.landings.iter().any(|b| b.bead == id) {
                return Some((&depot.name, flow, ""));
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Entry {
    Note(usize),
    Move(usize),
}

// Keep original indices for selection, attachments and per-note expansion.
// RFC 3339 strings with different offsets must be sorted as instants.
fn timeline(notes: &[model::CardNote], moves: &[api::StageMove]) -> Vec<Entry> {
    let mut items: Vec<_> = (0..notes.len()).rev().map(Entry::Note).collect();
    if !moves.is_empty() {
        items.extend((0..moves.len()).rev().map(Entry::Move));
        items.sort_by_cached_key(|item| {
            let at = match *item {
                Entry::Note(i) => &notes[i].at,
                Entry::Move(i) => &moves[i].at,
            };
            std::cmp::Reverse(chrono::DateTime::parse_from_rfc3339(at).ok())
        });
    }
    items
}

fn timeline_item(
    block: Div,
    first: bool,
    last: bool,
    transition: bool,
    full: bool,
    p: Palette,
) -> Div {
    let size = if full {
        metrics::ROW_LAMP
    } else {
        metrics::ROW_LAMP * 0.75
    };
    let rail = div()
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .w(px(size))
        .child(
            div()
                .w_px()
                .h(px(metrics::LAMP_LINE_OFFSET))
                .when(!first, |el| el.bg(p.line)),
        )
        .child(
            div()
                .size(px(size))
                .rounded_full()
                .when(transition, |el| el.border_1().border_color(p.disabled))
                .when(!transition, |el| el.bg(p.strong)),
        )
        .child(div().w_px().flex_1().when(!last, |el| el.bg(p.line)));
    div()
        .flex()
        .gap_2()
        .when(full, |el| el.gap_3())
        .flex_none()
        .child(rail)
        .child(block)
}

fn row() -> Div {
    div().flex().items_center().gap_2().min_w_0()
}
fn quiet(p: Palette, text: impl Into<String>) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(p.faint)
        .child(text.into())
}
fn elapsed(at: &str, now: &chrono::DateTime<chrono::Local>) -> Option<(String, String)> {
    let stamp = chrono::DateTime::parse_from_rfc3339(at)
        .ok()?
        .with_timezone(&chrono::Local);
    let elapsed = model::waits(at, now);
    Some((elapsed, stamp.format("%d %b %Y, %H:%M %Z").to_string()))
}

impl Footplate {
    /// Whether a line's beads stand in the pane, as its list or its board.
    pub(super) fn line_list_open(&self) -> bool {
        !self.home_open
            && self.model.as_ref().is_some_and(|m| {
                matches!(m.selected(), Some(model::Selected::Flow(..)))
                    && m.flow_view() != model::FlowView::Build
            })
    }

    pub(super) fn line_sidebar_overlays(&self, window: &Window) -> bool {
        self.line_list_open()
            && !metrics::drawer_fits(window.viewport_size().width, f32::from(window.rem_size()))
    }

    /// Use the same expanded inspector as Work. Selecting the bead also
    /// keeps the model's move actions and their keyboard handling available.
    pub(super) fn open_line_bead(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        let origin = LineReturn {
            pane: std::mem::take(&mut self.decision),
            stage: self.context.take(),
            sidebar: self.drawer.take().filter(|open| open == &id),
        };
        if origin.sidebar.is_some() {
            self.inspector.full.tab = self.inspector.side.tab;
        } else {
            self.reset_inspector();
        }
        self.change(cx, |m| {
            m.shut_context();
            Vec::new()
        });
        self.select(model::Selected::Bead(id), w, cx);
        self.inspector.line_return = Some(origin);
        self.bead_full = true;
        cx.notify();
    }

    pub(super) fn inspected_bead(&self) -> Option<&str> {
        if self.inspector.line_return.is_some()
            && !self.home_open
            && let Some(model::Selected::Bead(id)) = self.model.as_ref()?.selected()
        {
            return Some(id);
        }
        self.drawer.as_deref()
    }

    pub(super) fn return_to_line(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(origin) = self.inspector.line_return.take() else {
            return;
        };
        self.bead_full = false;
        let Some(back) = self.model.as_ref().map(Model::bead_back) else {
            return;
        };
        self.select(back, w, cx);
        self.decision = origin.pane;
        if self.line_list_open() {
            self.drawer = origin.sidebar;
        }
        if let Some(open) = origin.stage
            && let model::ContextSubject::Stage {
                depot,
                flow,
                flow_type,
                stage,
            } = &open.subject
            && self.model.as_ref().is_some_and(|m| {
                m.flow(depot, flow, flow_type)
                    .is_some_and(|f| f.stages.iter().any(|s| s.stage == *stage))
            })
        {
            self.change(cx, |m| m.open_context(depot, flow, flow_type, stage));
            self.context = Some(open);
        }
        cx.notify();
    }

    /// Read stage instructions separately from the editable Lines context.
    /// Only the current Details tab can request a read or accept its answer.
    pub(super) fn sync_inspector_stage(&mut self, cx: &mut Context<Self>) {
        let location = self
            .inspected_bead()
            .filter(|_| self.inspector.tabs(self.bead_full).tab == BeadTab::Details)
            .and_then(|id| bead_location(self.model.as_ref().filter(|m| m.line_offered())?, id))
            .filter(|(_, _, stage)| !stage.is_empty());
        let Some((depot, flow, stage)) = location else {
            self.inspector.stage = None;
            return;
        };
        if self.inspector.stage.as_ref().is_some_and(|read| {
            read.key.depot == depot
                && read.key.flow == flow.name
                && read.key.flow_type == flow.flow_type
                && read.key.source == flow.source
                && read.key.stage == stage
        }) {
            return;
        }
        let key = StageKey {
            depot: depot.into(),
            flow: flow.name.clone(),
            flow_type: flow.flow_type.clone(),
            source: flow.source.clone(),
            stage: stage.into(),
        };
        let request = std::rc::Rc::new(());
        self.inspector.stage = Some(StageRead {
            key: key.clone(),
            request: request.clone(),
            result: None,
        });
        self.ask(
            cx,
            move |client, _| match client.line(&key.depot) {
                Ok(line) => Ok(key.read(line)),
                Err(err) if model::line_too_old(&err) => Ok(None),
                Err(err) => Err(err.to_string()),
            },
            move |this, result, cx| {
                if let Some(read) = this
                    .inspector
                    .stage
                    .as_mut()
                    .filter(|read| std::rc::Rc::ptr_eq(&read.request, &request))
                {
                    read.result = Some(result);
                    cx.notify();
                }
            },
        );
    }

    fn ask_yardmaster(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self
            .model
            .as_ref()
            .is_some_and(|m| m.can_write(model::YARDMASTER))
        {
            return;
        }
        let Some(id) = self.inspected_bead().map(str::to_owned) else {
            return;
        };
        self.drawer = None;
        self.bead_full = false;
        self.home_open = false;
        self.set_mode(model::Mode::Chat, w, cx);
        self.select(
            model::Selected::Conversation(model::YARDMASTER.to_owned()),
            w,
            cx,
        );
        // Selecting a conversation first restores its draft, including when
        // Work was opened over an already focused Yardmaster conversation.
        if self.model.as_ref().and_then(Model::selected_conversation) == Some(model::YARDMASTER) {
            let draft = self.line.read(cx).value().to_string();
            if !draft.split_whitespace().any(|word| word == id) {
                let separator = if draft.is_empty() || draft.ends_with('\n') {
                    ""
                } else {
                    "\n"
                };
                self.set_line_in_window(format!("{draft}{separator}{id} "), Some(w), cx);
            }
        }
        cx.notify();
    }

    pub(super) fn reset_inspector(&mut self) {
        self.inspector = Inspector {
            width: self.inspector.width,
            ..Inspector::default()
        };
        self.drawer_scroll = ScrollHandle::new();
        self.bead_full = false;
    }
    pub(super) fn size_inspector(&mut self, window: &Window) {
        let viewport = f32::from(window.viewport_size().width);
        // Leave room for the three tabs and the toolbar at larger text sizes.
        let minimum = (metrics::DRAWER_WIDTH * f32::from(window.rem_size()) / 16.)
            .clamp(metrics::DRAWER_WIDTH, WIDEST)
            .min((viewport - metrics::RAIL).max(0.));
        let pane = metrics::pane_width(
            window.viewport_size().width,
            f32::from(window.rem_size()),
            self.list_stands(),
        );
        let overlays = self.home_open || self.line_sidebar_overlays(window);
        // Beside a pane it is never wider than the pane, so that its Close
        // stays in a window made narrow under it.
        let minimum = match overlays {
            true => minimum,
            false => minimum.min(pane.max(0.)),
        };
        let available = if self.line_sidebar_overlays(window) {
            viewport - metrics::RAIL
        } else if self.home_open {
            if viewport >= WORK_BESIDE + minimum {
                viewport - WORK_BESIDE
            } else {
                viewport - metrics::RAIL
            }
        } else {
            pane - metrics::DRAWER_WIDTH
        };
        let target = if self.inspector.drag.is_some() {
            self.inspector.width
        } else {
            self.settings.bead_width.map_or(WIDTH, f32::from)
        };
        self.inspector.width = target.clamp(minimum, available.clamp(minimum, WIDEST));
        let measure = (
            self.inspector.width.to_bits(),
            f32::from(window.rem_size()).to_bits(),
        );
        if self.inspector.measured_at != measure {
            self.inspector.measured_at = measure;
            self.inspector.long.clear();
        }
    }
    fn save_inspector_width(&mut self, cx: &mut Context<Self>) {
        if self.inspector.drag.take().is_some() {
            let mut settings = self.settings.clone();
            settings.bead_width = Some(self.inspector.width.round() as u16);
            self.set(settings, cx);
            cx.notify();
        }
    }
    pub(super) fn resize_bead(
        &mut self,
        e: &gpui::MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((x, width)) = self.inspector.drag else {
            return;
        };
        if !e.dragging() {
            self.save_inspector_width(cx);
            return;
        }
        self.inspector.width = width + x - f32::from(e.position.x);
        self.size_inspector(window);
        cx.notify();
    }
    pub(super) fn inspector_grip(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id("bead width")
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(-4.))
            .w(px(9.))
            .cursor(gpui::CursorStyle::ResizeLeftRight)
            .hover(|s| s.bg(gpui::Rgba { a: 0.12, ..p.link }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &gpui::MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    w.prevent_default();
                    if e.click_count == 2 {
                        this.inspector.drag = None;
                        let mut settings = this.settings.clone();
                        settings.bead_width = None;
                        this.set(settings, cx);
                        cx.notify();
                    } else {
                        this.inspector.drag = Some((f32::from(e.position.x), this.inspector.width));
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.save_inspector_width(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.save_inspector_width(cx)),
            )
    }
    fn copy_bead_id(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.inspected_bead().map(str::to_owned) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(id));
        let now = Instant::now();
        self.inspector.copied = Some(now);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1500))
                .await;
            this.update(cx, |this, cx| {
                if this.inspector.copied == Some(now) {
                    this.inspector.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
    fn toggle_bead_size(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.inspector.line_return.is_some() {
            self.return_to_line(w, cx);
        } else if self.home_open {
            self.bead_full = !self.bead_full;
            if self.bead_full {
                self.inspector.full.tab = self.inspector.side.tab;
            }
            w.focus(&self.focus, cx);
            cx.notify();
        } else if let Some(id) = self.drawer.clone() {
            if self.line_list_open() {
                self.open_line_bead(id, w, cx);
            } else {
                self.select(model::Selected::Bead(id), w, cx);
            }
        }
    }
    /// Shows another tab of the bead. A field that goes out of view with the
    /// last one keeps its words and gives the keys back.
    pub(super) fn turn_bead_tab(&mut self, tab: BeadTab, w: &mut Window, cx: &mut Context<Self>) {
        self.inspector.tabs_mut(self.bead_full).tab = tab;
        let noting =
            self.inspector.line_return.is_some() && self.line.focus_handle(cx).is_focused(w);
        if tab != BeadTab::Description && (noting || self.inline_focused(w, cx).is_some()) {
            w.focus(&self.focus, cx);
        }
        cx.notify();
    }
    pub(super) fn inspector_keys(
        &mut self,
        e: &gpui::KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The way to the yard that has it stands on a bead's own page as well.
        let there = e.keystroke.key == "t" && self.away_to().is_some();
        if (self.inspected_bead().is_none() && !there)
            || !matches!(self.layer_over(), None | Some(super::layer::Layer::Work))
            || !e.keystroke.modifiers.alt
            // On a Mac these type a letter of their own in a field.
            || MAC && !self.focus.is_focused(w)
        {
            return;
        }
        match e.keystroke.key.as_str() {
            "1" => self.turn_bead_tab(BeadTab::Description, w, cx),
            "2" => self.turn_bead_tab(BeadTab::Activity, w, cx),
            "3" => self.turn_bead_tab(BeadTab::Details, w, cx),
            "y" => self.ask_yardmaster(w, cx),
            "enter" => self.toggle_bead_size(w, cx),
            "c" => self.copy_bead_id(cx),
            "t" => self.open_there(w, cx),
            "w" => {
                let Some(session) = self
                    .inspected_bead()
                    .and_then(|id| self.model.as_ref()?.screen_for_bead(id))
                else {
                    return;
                };
                self.open_screen(session, w, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        w.prevent_default();
        cx.notify();
    }
    pub(super) fn inspector_toolbar(&self, id: &str, p: Palette, cx: &mut Context<Self>) -> Div {
        let copied = self.inspector.copied.is_some();
        let key = |keys: &str| Some(spell(keys, MAC));
        let alone =
            (self.inspector.line_return.as_ref()).is_some_and(|origin| origin.sidebar.is_none());
        let (size_id, icon, tip) = match (self.bead_full, alone) {
            (true, true) => ("drawer collapse", IconName::Minimize, "Return to Lines"),
            (true, false) => ("drawer collapse", IconName::Minimize, "Return to Sidebar"),
            _ => ("drawer open", IconName::Maximize, "Expand Bead"),
        };
        let asks = (self.model.as_ref()).is_some_and(|m| m.can_write(model::YARDMASTER));
        let copy = match copied {
            true => button_symbol(COPY_ID, IconName::Check, tip_words("Copied")).text_color(p.ok),
            false => button_symbol(
                COPY_ID,
                IconName::Copy,
                tip_of("Copy Bead ID", key("alt-c")),
            )
            .text_color(p.faint),
        };
        // Over the whole pane the bead stands with no list, so the yard is
        // named here.
        let yard = self.bead_full.then(|| self.yard_lead(p, cx)).flatten();
        row()
            .h(px(metrics::PANE_HEAD))
            .px_4()
            .flex_none()
            .gap_1()
            .border_b_1()
            .border_color(p.line)
            .children(yard)
            .child(
                quiet(p, id)
                    .min_w_0()
                    .truncate()
                    .when_some(select::mono(cx), |el, f| el.font_family(f)),
            )
            .child(copy.on_click(cx.listener(|this, _, _, cx| this.copy_bead_id(cx))))
            .when(asks, |el| {
                el.child(
                    button_symbol(
                        "ask yardmaster",
                        IconName::MessageCircle,
                        tip_of("Ask Yardmaster", key("alt-y")),
                    )
                    .text_color(p.faint)
                    .on_click(cx.listener(|this, _, w, cx| this.ask_yardmaster(w, cx))),
                )
            })
            .child(div().flex_1())
            .child(
                button_symbol(size_id, icon, tip_of(tip, key("alt-enter")))
                    .on_click(cx.listener(|this, _, w, cx| this.toggle_bead_size(w, cx))),
            )
            .child(
                button_symbol(
                    "drawer close",
                    IconName::Close,
                    tip_of("Close", (!self.bead_full).then(|| "Esc".to_string())),
                )
                .on_click(cx.listener(|this, _, w, cx| {
                    if this.inspector.line_return.is_some() {
                        this.return_to_line(w, cx);
                    }
                    this.bead_full = false;
                    this.drawer = None;
                    cx.notify();
                })),
            )
    }
    /// Opens the screen of the session that works the bead, from its head.
    fn watch_button(session: String, id: &str, cx: &mut Context<Self>) -> Button {
        let id = format!("bead screen {id}");
        let tip = tip_of("Watch", Some(spell("alt-w", MAC))).help(super::screen::SCREEN_TIP);
        tipped(in_row(button_plain(id.clone(), "Watch")), &id, tip).on_click(cx.listener(
            move |this, _, window, cx| {
                cx.stop_propagation();
                this.open_screen(session.clone(), window, cx);
            },
        ))
    }
    pub(super) fn inspector_head(
        &self,
        m: &Model,
        d: &ArrivalDetail,
        p: Palette,
        page: Option<(&Window, f32)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = &d.bead;
        let mut track = None;
        let mut location = Vec::new();
        let (mut stage, mut stage_id) = (names::alone(&d.stage).to_string(), d.stage.clone());
        let mut flow_id = "";
        let mut still = None;
        let mut working = false;
        let mut queued = false;
        let mut done = false;
        let mut at = "";
        let mut who = String::new();
        let mut group = String::new();
        'found: for depot in m.depots() {
            for flow in &depot.flows {
                for (index, step) in flow.stages.iter().enumerate() {
                    if let Some(b) = step.beads.iter().find(|b| b.bead == *id) {
                        location = vec![depot.name.clone(), names::flow(&flow.name).to_string()];
                        flow_id = &flow.name;
                        stage = names::stage(&flow.stages, &step.stage);
                        stage_id = step.stage.clone();
                        still = super::words::stands_still(m, b, Some(step));
                        working = b.working;
                        queued =
                            !step.human && !step.terminal && super::words::waits_for_seat(b, step);
                        if working {
                            if let Some((window, width)) = page {
                                track = Some((&flow.stages, index, window, width));
                            }
                            at = &b.entered_stage_at;
                            if !b.is_away() {
                                who = model::worker_session(&b.worker).to_string();
                                group = b.group.clone();
                            }
                        } else if queued {
                            group = step.group.clone();
                        }
                        break 'found;
                    }
                }
                if let Some(b) = flow.landings.iter().find(|b| b.bead == *id) {
                    location = vec![depot.name.clone(), names::flow(&flow.name).to_string()];
                    flow_id = &flow.name;
                    done = true;
                    at = &b.landed_at;
                    stage = "Done".to_owned();
                    break 'found;
                }
            }
        }
        if location.is_empty() {
            location.push(d.line.clone());
        }
        location.retain(|s| !s.is_empty());
        let flowed = m.flow_bead(id).map(|(row, _)| row);
        if let Some(b) = flowed
            && !b.bead_type.is_empty()
        {
            location.push(b.bead_type.clone());
        }
        if !done {
            let eta = [
                d.expected.as_str(),
                flowed.map_or("", |b| b.expected.as_str()),
            ]
            .into_iter()
            .map(str::trim)
            .find(|v| !v.is_empty() && *v != "—");
            if let Some(eta) = eta {
                location.push(format!("ETA {eta}"));
            }
        }
        let screen = m.screen_for_bead(id);
        let away = self.away_block(m, id, p, cx);
        let real = match queued || done {
            true => None,
            false => names::real(&stage, &stage_id),
        };
        let status = if queued { "Queued".to_owned() } else { stage };
        let real = real.unwrap_or_else(|| status.clone());
        let place = |el: Div| {
            let key = format!("bead place {id}");
            let shown = names::flow(flow_id);
            super::ui::named(el.child(location.join(" · ")), key, shown, flow_id)
        };
        let mut time = elapsed(at, &self.dashboard.now());
        let track = track.map(|(stages, index, window, width)| {
            self.work_track(id, stages, index, time.take(), width, p, window, cx)
        });
        let clock = time.map(|(span, tip)| {
            let words = match (done, span.as_str()) {
                (true, "now") => "Just now".into(),
                (true, _) => format!("{span} ago"),
                (false, "now") => "<1m in stage".into(),
                _ => format!("{span} in stage"),
            };
            quiet(p, words)
                .id("inspector clock")
                .tooltip(tip_words(tip.clone()).build())
        });
        let mut head = if page.is_some() {
            let has_worker = !group.is_empty() || !who.is_empty();
            let mut meta = row()
                .flex_wrap()
                .gap_2()
                .when(!location.is_empty(), |el| el.child(place(quiet(p, ""))))
                .when(has_worker && !location.is_empty(), |el| {
                    el.child(quiet(p, "·"))
                })
                .when(!group.is_empty(), |el| el.child(quiet(p, group.clone())))
                .when(!who.is_empty(), |el| {
                    el.when(!group.is_empty(), |el| el.child(quiet(p, "/")))
                        .child(
                            quiet(p, who)
                                .text_color(p.text)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                })
                .children(screen.map(|session| Self::watch_button(session, id, cx)));
            if let (Some(base), Some(crate::api::Reach::Up)) =
                (self.view_base(), self.view_up_now())
                && let Some(url) = crate::api::Address::parse_view(&base)
                    .ok()
                    .and_then(|a| a.bead_url(id))
            {
                let open = self.means.open.clone();
                meta = meta.child(
                    kit_link(format!("bead open {id}"), "Open in Browser")
                        .on_click(move |_, _, cx| (open)(&url, cx)),
                );
            }
            if track.is_none() && !status.is_empty() {
                meta = meta.child(div().flex_1()).child(
                    row()
                        .gap_1p5()
                        .when(done, |el| {
                            el.child(outcome_glyph(model::Outcome::Approved, 16., p.ok))
                        })
                        .child(stage_told(
                            quiet(p, status.clone()).text_color(p.text),
                            id,
                            &status,
                            &real,
                        )),
                );
            } else {
                meta = meta.child(div().flex_1());
            }
            div()
                .flex()
                .flex_col()
                .pt_5()
                .pb_4()
                .gap_2()
                .child(
                    div()
                        .debug_selector({
                            let id = id.clone();
                            move || format!("bead title {id}")
                        })
                        .text_size(rems(crate::theme::TYPE_QUESTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(select::verbatim(
                            select::key(("bead title", &d.bead)),
                            d.title.clone(),
                            &self.selection,
                        )),
                )
                .child(meta.children(clock))
                .when_some(track, |el, track| el.child(div().mt_2().child(track)))
                .children(away.map(|away| div().mt_2().child(away)))
        } else {
            div()
                .px_4()
                .pt_4()
                .pb_3()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(rems(TYPE_TITLE))
                        .debug_selector({
                            let id = id.clone();
                            move || format!("bead title {id}")
                        })
                        .child(select::verbatim(
                            select::key(("bead title", &d.bead)),
                            d.title.clone(),
                            &self.selection,
                        )),
                )
                .when(!location.is_empty(), |el| el.child(place(quiet(p, ""))))
                .when(!status.is_empty(), |el| {
                    el.child(
                        row()
                            .mt_2()
                            .when(working, |el| {
                                el.child(div().rounded_full().size(px(9.)).bg(if d.tone == "red" {
                                    p.warn
                                } else {
                                    p.ok
                                }))
                            })
                            .when(queued, |el| {
                                el.child(
                                    div()
                                        .size(px(8.))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(p.faint),
                                )
                            })
                            .when(done, |el| {
                                el.child(outcome_glyph(model::Outcome::Approved, 16., p.ok))
                            })
                            .child(stage_told(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(status.clone()),
                                id,
                                &status,
                                &real,
                            ))
                            .children(clock),
                    )
                })
                .when(
                    !group.is_empty() || !who.is_empty() || screen.is_some(),
                    |el| {
                        el.child(
                            row()
                                .debug_selector({
                                    let id = id.clone();
                                    move || format!("bead worker {id}")
                                })
                                .gap_1p5()
                                .when(!group.is_empty(), |el| {
                                    el.child(
                                        quiet(p, group.clone())
                                            .min_w_0()
                                            .whitespace_normal()
                                            .line_clamp(2)
                                            .text_ellipsis(),
                                    )
                                })
                                .when(!who.is_empty(), |el| {
                                    el.when(!group.is_empty(), |el| el.child(quiet(p, "/")))
                                        .child(quiet(p, who).text_color(p.text).truncate())
                                })
                                .child(div().flex_1())
                                .children(
                                    screen.map(|session| Self::watch_button(session, id, cx)),
                                ),
                        )
                    },
                )
                .children(away.map(|away| div().mt_2().child(away)))
        };
        if !d.remark.is_empty() {
            head = head.child(quiet(p, &d.remark).text_color(super::words::remark_color(
                &d.remark,
                &d.tone,
                &d.held_by,
                m.me(),
                p,
            )));
        }
        if let Some(still) = &still {
            head = head.child(still_line(still, id, p));
        }
        let full = page.is_some();
        let active = self.inspector.tabs(full).tab;
        let tab = |which: BeadTab, label, count| {
            super::ui::counted_tab(label, count, p)
                .text_size(rems(TYPE_BODY))
                .when(full, |tab| tab.text_size(rems(TYPE_TITLE)).mr_2())
                .when(active != which, |el| el.text_color(p.faint))
        };
        let count = d.notes.len() + d.moves.len();
        let tabs = TabBar::new("bead tabs")
            .underline()
            .when(!full, |el| el.small().px_4())
            .flex_none()
            .border_b_1()
            .border_color(p.line)
            .selected_index(active as usize)
            .on_click(cx.listener(move |this, index: &usize, window, cx| {
                let tab = match index {
                    1 => BeadTab::Activity,
                    2 => BeadTab::Details,
                    _ => BeadTab::Description,
                };
                this.turn_bead_tab(tab, window, cx);
            }))
            .child(tab(BeadTab::Description, "Description", None))
            .child(tab(BeadTab::Activity, "Activity", Some(count)))
            .child(tab(BeadTab::Details, "Details", None));
        div().flex_none().flex().flex_col().child(head).child(tabs)
    }
    pub(super) fn expanded_bead(
        &self,
        model: &Model,
        id: &str,
        p: Palette,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let page = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            // Over its cards, F6 walks on from the one that has the keys.
            .key_context(super::keys::THREAD_CONTEXT)
            .debug_selector(|| "expanded bead".into());
        let Some(detail) = model.arrival_detail(id) else {
            return page.justify_center().child(quiet(p, "Reading the bead…"));
        };
        let width = metrics::content_width(
            f32::from(w.viewport_size().width) - metrics::RAIL,
            f32::from(w.rem_size()),
            metrics::READING_WIDTH,
        );
        // Opened from Lines it is the open row, whose cards and moves are
        // followed in the pane's own scroll.
        let page_row = self.inspector.line_return.is_some();
        let scroll = match page_row {
            true => self.inspector.full.scroll(&self.decision),
            false => self.inspector.full.scroll(&self.inspector.full_scroll),
        };
        let list = div()
            .id(match self.inspector.full.tab {
                BeadTab::Description => "detail description",
                BeadTab::Activity => "detail activity",
                BeadTab::Details => "detail facts",
            })
            .track_scroll(scroll)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .overflow_y_scroll()
            .pt_5()
            .pb_6();
        let document = if let Some(content) = self.inspector_tab_content(model, &detail, p, cx) {
            list.child(content)
        } else {
            let document = list.child(self.bead_document(model, &detail, page_row, p, cx));
            match page_row {
                true => document.children(self.bead_moves(model, &detail.bead, p, cx)),
                false => document,
            }
        };
        page.children(self.lead_status(p, cx)).child(
            div()
                .w(px(width))
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.inspector_head(model, &detail, p, Some((w, width)), cx))
                .child(document),
        )
    }
    pub(super) fn inspector_tab_content(
        &self,
        m: &Model,
        d: &ArrivalDetail,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        match self.inspector.tabs(self.bead_full).tab {
            BeadTab::Description => None,
            BeadTab::Activity => Some(self.inspector_activity(m, d, p, cx)),
            BeadTab::Details => Some(self.inspector_details(m, d, p, cx)),
        }
    }

    fn inspector_details(
        &self,
        m: &Model,
        d: &ArrivalDetail,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let full = self.bead_full;
        let column = || div().flex().flex_col().min_w_0().flex_none();
        // One label gutter across the whole page. Only the longer prose
        // needs the full width of a narrow sidebar.
        let field = |name: &str, content: Div| {
            div()
                .flex()
                .items_start()
                .gap_3()
                .child(
                    quiet(p, name)
                        .flex_none()
                        .w(rems(if full { 8. } else { 5. })),
                )
                .child(content.min_w_0().flex_1())
        };
        let value = |words: &str| div().child(model::plain(words));
        let code = |words: &str| {
            value(words)
                .text_size(rems(TYPE_META))
                .when_some(select::mono(cx), |el, f| el.font_family(f))
        };
        let mut sections = Vec::new();
        let mut guide = Vec::new();
        let mut facts = Vec::new();
        let location = bead_location(m, &d.bead);
        let flow_row = m.flow_bead(&d.bead).map(|(b, _)| b);
        let stage = location.map_or(d.stage.as_str(), |(_, _, s)| s);
        if !stage.is_empty() && flow_row.is_some_and(|b| !b.working) {
            let shown = m.stage_shown(&d.bead, stage);
            let key = format!("bead stage {}", d.bead);
            guide.push(field(
                "Stage",
                div().child(super::ui::named(value(&shown), key, &shown, stage)),
            ));
        }
        if let Some(read) = &self.inspector.stage {
            match &read.result {
                None => guide.push(quiet(p, "Reading stage instructions…")),
                Some(Err(err)) => guide.push(quiet(p, err).text_color(p.warn)),
                Some(Ok(None)) => {}
                Some(Ok(Some(info))) => {
                    if let Some((path, text)) = &info.file {
                        if !text.trim().is_empty() {
                            let words =
                                div().min_w_0().line_height(rems(1.375)).child(select::text(
                                    expanded_text_key(
                                        select::key(("stage", &d.bead)),
                                        "instructions",
                                        0,
                                        text,
                                    ),
                                    text.clone(),
                                    &self.selection,
                                ));
                            guide.push(if full {
                                field("Instructions", words)
                            } else {
                                column()
                                    .gap_1()
                                    .child(quiet(p, "Instructions"))
                                    .child(words)
                            });
                        }
                        if !path.is_empty() {
                            facts.push(field("Stage file", code(path)));
                        }
                    }
                    if !info.outcomes.is_empty() {
                        let transitions =
                            column().gap_1p5().children(info.outcomes.iter().map(|out| {
                                let to = m.stage_shown(&d.bead, &out.to);
                                let key = format!("bead outcome {} {}", d.bead, out.name);
                                let mut route = row()
                                    .flex_wrap()
                                    .gap_1p5()
                                    .child(value(&out.name))
                                    .child(quiet(p, "→"))
                                    .child(super::ui::named(value(&to), key, &to, &out.to));
                                if let Some(max) = out.max
                                    && !out.then_stage.is_empty()
                                {
                                    route = route.child(quiet(
                                        p,
                                        format!(
                                            "After {max} rounds → {}",
                                            m.stage_shown(&d.bead, &out.then_stage)
                                        ),
                                    ));
                                }
                                route
                            }));
                        guide.push(field("Outcomes", transitions));
                    }
                }
            }
        }
        if !guide.is_empty() {
            sections.push(guide);
        }

        let worker = flow_row.filter(|b| b.working);
        let live = d.session.as_ref().filter(|_| {
            flow_row.is_none_or(|b| b.working)
                && location.is_none_or(|(_, _, s)| !s.is_empty() && s == d.stage)
        });
        if worker.is_some() || live.is_some() {
            let fallback = api::BeadSession::default();
            let live = live.unwrap_or(&fallback);
            let take = |f: fn(&api::FlowBead) -> &str, fallback: &str| {
                worker
                    .map(f)
                    .filter(|v| !v.is_empty())
                    .unwrap_or(fallback)
                    .to_owned()
            };
            let mut session = Vec::new();
            let who = worker.map(|b| m.worked_by(b)).unwrap_or_default();
            let group = match worker.is_some_and(api::FlowBead::is_away) {
                true => String::new(),
                false => take(|b| &b.group, &live.group),
            };
            let agent = [who.as_str(), group.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" / ");
            if !agent.is_empty() || !live.state.is_empty() {
                let status = row()
                    .flex_wrap()
                    .gap_1p5()
                    .when(live.state == "running", |el| {
                        el.child(div().rounded_full().size(px(metrics::ROW_LAMP)).bg(p.ok))
                    })
                    .when(!live.state.is_empty(), |el| el.child(value(&live.state)))
                    .when(!live.state.is_empty() && !agent.is_empty(), |el| {
                        el.child(quiet(p, "·"))
                    })
                    .when(!agent.is_empty(), |el| el.child(value(&agent)));
                session.push(field("Session", status));
            }
            for (label, content) in [
                ("Harness", take(|b| &b.kind, &live.kind)),
                ("Model", take(|b| &b.model, &live.model)),
            ] {
                if !content.is_empty() {
                    session.push(field(label, value(&content)));
                }
            }
            if let Ok(t) = chrono::DateTime::parse_from_rfc3339(&live.started_at) {
                let started = t
                    .with_timezone(&chrono::Local)
                    .format("%d %b %Y, %H:%M")
                    .to_string();
                session.push(field("Started", value(&started)));
            }
            if !session.is_empty() {
                sections.push(session);
            }
        }
        if let Some((_, flow, _)) = location
            && !flow.source.is_empty()
        {
            facts.push(field("Flow source", code(&flow.source)));
        }
        if !d.labels.is_empty() {
            facts.push(field("Labels", value(&d.labels.join(" · "))));
        }
        if !facts.is_empty() {
            sections.push(facts);
        }

        column()
            .gap_4()
            .text_size(rems(TYPE_BODY))
            .when(sections.is_empty(), |el| {
                el.child(quiet(p, "No additional details."))
            })
            .children(sections.into_iter().enumerate().map(|(i, fields)| {
                column()
                    .gap_2()
                    .when(i > 0, |el| el.pt_4().border_t_1().border_color(p.line))
                    .children(fields)
            }))
    }

    fn inspector_activity(
        &self,
        m: &Model,
        d: &ArrivalDetail,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let full = self.bead_full;
        let entries = timeline(&d.notes, &d.moves);
        let mut body = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_w_0()
            .when(!full, |el| el.text_size(rems(TYPE_BODY)))
            .when(entries.is_empty(), |el| {
                el.child(quiet(p, "No activity yet."))
            });
        let now = self.dashboard.now();
        let count = entries.len();
        for (position, entry) in entries.into_iter().enumerate() {
            let first = position == 0;
            let last = position + 1 == count;
            let stamp = match entry {
                Entry::Note(ix) => &d.notes[ix].at,
                Entry::Move(ix) => &d.moves[ix].at,
            };
            let at = elapsed(stamp, &now).map(|(span, tip)| {
                let label = if span == "now" {
                    "Just now".into()
                } else {
                    format!("{span} ago")
                };
                quiet(p, label)
                    .flex_none()
                    .id(("activity age", position))
                    .tooltip(tip_words(tip.clone()).build())
            });
            let ix = match entry {
                Entry::Note(ix) => ix,
                Entry::Move(ix) => {
                    let movement = &d.moves[ix];
                    let words = |called: &dyn Fn(&str) -> String| {
                        let (from, to) = (called(&movement.from), called(&movement.to));
                        let mut words = format!("{from} → {to}");
                        if !movement.outcome.is_empty() {
                            words.push_str(&format!(" · {}", movement.outcome));
                        }
                        if !movement.instead_of.is_empty() {
                            let kept = called(&movement.instead_of);
                            words.push_str(&format!(" · instead of {kept}"));
                        }
                        model::plain(&words)
                    };
                    let ids = words(&str::to_string);
                    let words = words(&|stage| m.stage_shown(&d.bead, stage));
                    let key = format!("bead moved {} {ix}", d.bead);
                    let block = row()
                        .flex_1()
                        .items_start()
                        .pb_4()
                        .when(full, |el| el.pb_6())
                        .child(super::ui::named(
                            quiet(p, words.clone())
                                .min_w_0()
                                .when(!full, |el| el.flex_1()),
                            key,
                            &words,
                            &ids,
                        ))
                        .children(at);
                    body = body.child(timeline_item(block, first, last, true, full, p));
                    continue;
                }
            };
            let note = &d.notes[ix];
            let key = expanded_text_key(select::key(("bead", &d.bead)), "note", ix, &note.text);
            let expanded = self.inspector.expanded.contains(&key);
            let long = !full && self.inspector.long.contains(&key);
            let weak = cx.entity().downgrade();
            // A folded preview ends at a whole line. Measuring the rendered
            // Markdown first also accounts for the height of headings and fences.
            let words = if self.bead_full {
                div()
                    .min_w_0()
                    .w_full()
                    .line_height(rems(1.375))
                    .child(select::text(key, note.text.clone(), &self.selection))
            } else if long && !expanded {
                let blocks = crate::markdown::blocks(&note.text);
                let first = blocks
                    .iter()
                    .find(|b| !b.text.trim().is_empty())
                    .map(|b| b.text.trim())
                    .unwrap_or(&note.text);
                let preview = first.split_whitespace().collect::<Vec<_>>().join(" ");
                div()
                    .w_full()
                    .line_height(rems(1.25))
                    .text_ellipsis()
                    .line_clamp(4)
                    .child(preview)
            } else {
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w_full()
                    .min_w_0()
                    .line_height(rems(1.25))
                    .when(!expanded, |el| el.max_h(rems(5.)).overflow_hidden())
                    .child(div().flex_none().min_w_0().child(select::text(
                        key,
                        note.text.clone(),
                        &self.selection,
                    )))
                    .on_children_prepainted(move |bounds, w, _| {
                        let tall = bounds
                            .first()
                            .is_some_and(|b| b.size.height > w.rem_size() * 5. + px(1.));
                        if tall != long {
                            let view = weak.clone();
                            w.on_next_frame(move |_, cx| {
                                view.update(cx, |this, cx| {
                                    if tall {
                                        this.inspector.long.insert(key);
                                    } else {
                                        this.inspector.long.remove(&key);
                                    }
                                    cx.notify();
                                })
                                .ok();
                            });
                        }
                    })
            };
            let mut block = div()
                .flex()
                .flex_col()
                .min_w_0()
                .flex_none()
                .flex_1()
                .gap_1()
                .pb_4()
                .when(full, |el| el.pb_6())
                .child(
                    row()
                        .child(
                            div()
                                .when(!full, |el| el.flex_1())
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .when(full, |el| el.text_size(rems(TYPE_TITLE)))
                                .child(note.author.clone()),
                        )
                        .children(at),
                )
                .child(words)
                .when(long, |el| {
                    el.child(
                        row().child(
                            row()
                                .id(("note more", ix))
                                .gap_1()
                                .h_6()
                                .text_size(rems(TYPE_META))
                                .text_color(p.faint)
                                .hover(|s| s.text_color(p.text))
                                .active(|s| s.top(px(1.)))
                                .child(super::ui::note_chevron(expanded, p.faint))
                                .child(if expanded { "Show Less" } else { "Show More" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.inspector.expanded.insert(key) {
                                        this.inspector.expanded.remove(&key);
                                    }
                                    cx.notify();
                                })),
                        ),
                    )
                });
            let once = self.note_sentence_once(&note.files);
            for file in &note.files {
                block = block.child(self.picture(file, false, once, p, cx));
            }
            if once {
                block = block.child(self.note_view_sentence(ix, p, cx));
            }
            body = body.child(timeline_item(block, first, last, false, full, p));
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_combines_notes_and_recorded_moves_by_instant() {
        let bead: api::Bead = serde_json::from_str(
            r#"{
            "id":"demo-12", "stage":"review",
            "moves":[{"from":"build","to":"review","outcome":"done","at":"2026-12-22T13:20:00Z"}],
            "now":{"session":{"state":"running","group":"reviewers","model":"test"}}
        }"#,
        )
        .unwrap();
        let note = |at: &str| model::CardNote {
            author: "Sam".into(),
            at: at.into(),
            text: "Ready".into(),
            files: vec![],
        };
        let notes = [
            note("2026-12-22T14:15:00+01:00"),
            note("2026-12-22T13:25:00Z"),
        ];
        assert_eq!(
            timeline(&notes, &bead.moves),
            [Entry::Note(1), Entry::Move(0), Entry::Note(0)]
        );
        assert_eq!(timeline(&notes, &[]), [Entry::Note(1), Entry::Note(0)]);
        assert_eq!(bead.now.unwrap().session.unwrap().group, "reviewers");
        let old: api::Bead = serde_json::from_str(r#"{"id":"demo-13"}"#).unwrap();
        assert!(old.now.is_none() && old.moves.is_empty());
        let row: api::FlowBead =
            serde_json::from_str(r#"{"bead":"demo-12","type":"task"}"#).unwrap();
        assert_eq!(row.bead_type, "task");
    }

    #[test]
    fn stage_instructions_match_the_depot_flow_type_source_and_stage() {
        let key = StageKey {
            depot: "app".into(),
            flow: "normal".into(),
            flow_type: "task".into(),
            source: "repo@abcd".into(),
            stage: "review".into(),
        };
        let line: api::Line = serde_json::from_str(r#"{
            "depot":"app","flows":[{"name":"normal","type":"task","source":"repo@abcd",
                "stages":[{"stage":"review","stage_file":{"path":"review.md","text":"Read the tests."},
                "outcomes":[{"name":"done","to":"land"}]}]}]
        }"#).unwrap();
        let data = key.read(line.clone()).unwrap();
        assert_eq!(data.outcomes[0].to, "land");
        assert_eq!(data.file.unwrap().1, "Read the tests.");
        for other in [
            StageKey {
                depot: "another".into(),
                ..key.clone()
            },
            StageKey {
                flow: "other".into(),
                ..key.clone()
            },
            StageKey {
                flow_type: "pr".into(),
                ..key.clone()
            },
            StageKey {
                source: "repo@efgh".into(),
                ..key.clone()
            },
            StageKey {
                stage: "build".into(),
                ..key
            },
        ] {
            assert!(other.read(line.clone()).is_none());
        }
    }
}
