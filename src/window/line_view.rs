//! Installed presentations share the Lines selection and the native bead drawer.
use super::keys::{MAC, row, spell};
use super::metrics::RADIUS_CONTROL;
use super::{
    Footplate,
    agents::key_bar_fitted,
    arrivals::depots_head,
    renderer::{Painted, Request, Screen, Snapshot, Worker},
    ui::{
        MarkShape, button_bezel, button_symbol, in_row, pane_head, status_mark, tip_of, tip_words,
        tipped,
    },
};
use crate::api::{Flow, FlowDepot};
use crate::model::{Effect, FlowView, Mode, Model, Selected};
use crate::plugins::{self, Plugin};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_META};
use gpui::{
    Context, Div, KeyBinding, MouseButton, Pixels, Point, Window, canvas, div, prelude::*, px, rems,
};
use gpui_kit::{assets::IconName, component::Disableable};
use serde_json::json;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) const CONTEXT: &str = "FootplateLineView";
gpui::actions!(
    line_view,
    [
        PreviousWagon,
        NextWagon,
        OpenWagon,
        ZoomIn,
        ZoomOut,
        FitLine,
        PanLeft,
        PanRight,
        PanUp,
        PanDown
    ]
);

pub(super) fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([
        KeyBinding::new("left", PreviousWagon, Some(CONTEXT)),
        KeyBinding::new("right", NextWagon, Some(CONTEXT)),
        KeyBinding::new("enter", OpenWagon, Some(CONTEXT)),
        KeyBinding::new("?", super::ShowKeys, Some(CONTEXT)),
        KeyBinding::new("=", ZoomIn, Some(CONTEXT)),
        KeyBinding::new("+", ZoomIn, Some(CONTEXT)),
        KeyBinding::new("-", ZoomOut, Some(CONTEXT)),
        KeyBinding::new("0", FitLine, Some(CONTEXT)),
        KeyBinding::new("shift-left", PanLeft, Some(CONTEXT)),
        KeyBinding::new("shift-right", PanRight, Some(CONTEXT)),
        KeyBinding::new("shift-up", PanUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", PanDown, Some(CONTEXT)),
    ]);
}

pub(super) fn actions(root: Div, cx: &mut Context<Footplate>) -> Div {
    root.on_action(cx.listener(|this, _: &PreviousWagon, _, cx| this.step_wagon(false, cx)))
        .on_action(cx.listener(|this, _: &NextWagon, _, cx| this.step_wagon(true, cx)))
        .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.panel.zoom([0., 0.], 100., cx)))
        .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.panel.zoom([0., 0.], -100., cx)))
        .on_action(cx.listener(|this, _: &PanLeft, _, cx| this.panel.pan(-64., 0., cx)))
        .on_action(cx.listener(|this, _: &PanRight, _, cx| this.panel.pan(64., 0., cx)))
        .on_action(cx.listener(|this, _: &PanUp, _, cx| this.panel.pan(0., -64., cx)))
        .on_action(cx.listener(|this, _: &PanDown, _, cx| this.panel.pan(0., 64., cx)))
        .on_action(cx.listener(|this, _: &FitLine, _, cx| this.fit_line(cx)))
        .on_action(cx.listener(|this, _: &OpenWagon, window, cx| {
            if this.panel.can_open()
                && let Some(frame) = &this.panel.painted
                && let Some(at) = this.panel.cursor
                && let Some((bead, _)) = frame.wagons.get(at)
            {
                this.open_bead(bead.clone(), window, cx);
            }
        }))
}

// A projection of served stages, with numeric keys for same-named typed flows.
// Titles, prompts, repository paths and connection details stay in the host.
fn snapshot(depot: &FlowDepot, focus: Option<&Flow>) -> Option<Snapshot> {
    let mut flows = vec![];
    let mut ids = std::collections::HashSet::new();
    for flow in &depot.flows {
        if flow.stages.is_empty()
            || focus.is_some_and(|f| f.name != flow.name || f.flow_type != flow.flow_type)
        {
            continue;
        }
        let stages: Vec<_> = flow
            .stages
            .iter()
            .map(|s| {
                let beads: Vec<_> = s
                    .beads
                    .iter()
                    .map(|b| {
                        ids.insert(b.bead.clone());
                        json!({"bead":b.bead,"tone":b.tone,"working":b.working})
                    })
                    .collect();
                json!({
                    "stage": s.stage, "lamp": s.lamp,
                    "terminal": s.terminal, "human": s.human, "group": s.group,
                    "limit": s.limit, "taken": s.taken, "beads": beads
                })
            })
            .collect();
        let landings: Vec<_> = flow
            .landings
            .iter()
            .map(|b| {
                ids.insert(b.bead.clone());
                json!({"bead":b.bead})
            })
            .collect();
        flows.push(json!({
            "name": flows.len().to_string(), "label": Footplate::flow_shown(depot, flow),
            "stages": stages, "landings": landings
        }));
    }
    (!flows.is_empty()).then(|| Snapshot {
        data: json!({"depots":[{"name":depot.name,"flows":flows}]}),
        beads: ids,
    })
}

fn selection(model: &Model) -> Option<(&FlowDepot, Option<&Flow>)> {
    match model.selected()? {
        Selected::Line(d) => Some((model.depot(d)?, None)),
        Selected::Flow(d, n, t) => Some((model.depot(d)?, Some(model.flow(d, n, t)?))),
        _ => None,
    }
}

/// Has the model stand on a row that a view draws, a depot or a flow: the
/// open one, else the one an open bead came from, else the first depot with
/// something under way.
pub(super) fn stand_under(m: &mut Model) -> Vec<Effect> {
    m.shut_context();
    let mut effects = if m.flow_view() == FlowView::Build {
        m.set_flow_view(FlowView::List)
    } else {
        Vec::new()
    };
    if selection(m).is_some() {
        return effects;
    }
    let back = m.bead_back();
    let row = if matches!(m.selected(), Some(Selected::Bead(_)))
        && matches!(back, Selected::Line(_) | Selected::Flow(..))
    {
        Some(back)
    } else {
        m.depots()
            .iter()
            .filter(|d| !d.flows.is_empty())
            .min_by_key(|d| d.travelling == 0)
            .map(|d| Selected::Line(d.name.clone()))
    };
    if let Some(row) = row {
        if let Selected::Line(d) = &row
            && m.depot(d).is_some_and(|d| d.travelling == 0)
            && !m.quiet_expanded()
        {
            m.toggle_quiet();
        }
        effects.extend(m.select(row));
    } else if matches!(m.selected(), Some(Selected::Bead(_) | Selected::NoLine)) {
        // With no depot to draw, show the view's empty pane. A bead or
        // No Line would make sync_panel leave the view on arrival.
        effects.extend(m.select(Selected::Arrivals));
    }
    effects
}

const FIT: [f32; 3] = [1., 0., 0.];
fn zoomed([z, x, y]: [f32; 3], [a, b]: [f32; 2], dy: f32) -> [f32; 3] {
    let next = (z * 1.1f32.powf(dy / 50.)).clamp(0.5, 8.);
    if z == next {
        return [z, x, y];
    }
    [next, a + (x - a) * (next / z), b + (y - b) * (next / z)]
}

struct Shown {
    depot: FlowDepot,
    row: Selected,
    screen: Screen,
    dark: bool,
    session: u64,
    snapshot: Arc<Snapshot>,
}

#[derive(Default)]
pub(super) struct Panel {
    pub(super) plugin: Option<Arc<Plugin>>,
    screen: Option<Screen>,
    centre: Point<Pixels>,
    drag: Option<Point<Pixels>>,
    camera: [f32; 3],
    requested: Option<Shown>,
    generation: u64,
    run: u64,
    worker: Option<Worker>,
    painted: Option<Painted>,
    pub(super) failure: Option<String>,
    cursor: Option<usize>,
    // The drawer clips the existing scene. Keep this offset fixed while
    // panning with the drawer open so the camera never fights a drag.
    crop: Option<f32>,
    animation: Option<gpui::Task<()>>,
    tick: Option<Instant>,
    waiting: bool,
}

impl Panel {
    fn can_open(&self) -> bool {
        self.plugin.as_ref().is_some_and(|p| p.allows("beads.open"))
    }
    pub(super) fn leave(&mut self) {
        self.plugin = None;
        self.reset();
    }
    /// Whether the line is asked of the view and stands: what a test asks
    /// after, where no view draws a frame.
    #[cfg(test)]
    pub(super) fn asked(&self) -> bool {
        self.requested.is_some()
    }
    /// The view stands on, with nothing drawn yet: of another line, or of
    /// another yard's.
    pub(super) fn reset(&mut self) {
        self.crop = None;
        self.animation = None;
        self.tick = None;
        self.waiting = false;
        self.worker = None;
        self.run += 1;
        self.generation += 1;
        self.requested = None;
        self.drag = None;
        self.cursor = None;
        self.camera = FIT;
        self.failure = None;
    }
    fn send(&mut self) {
        self.animation = None;
        self.tick = None;
        if let (Some(worker), Some(view)) = (&self.worker, &self.requested) {
            let job = Request {
                generation: self.generation,
                snapshot: view.snapshot.clone(),
                screen: view.screen,
                dark: view.dark,
                camera: self.camera,
            };
            // The receiver reports why a worker stopped, even if the
            // first request races a refused launch.
            self.waiting = worker.jobs.force_send(job).is_ok();
        }
    }
    pub(super) fn zoom(&mut self, at: [f32; 2], dy: f32, cx: &mut Context<Footplate>) {
        let next = zoomed(self.camera, at, dy);
        if self.camera != next && self.requested.is_some() {
            self.camera = next;
            self.send();
            cx.notify();
        }
    }
    fn pan(&mut self, x: f32, y: f32, cx: &mut Context<Footplate>) {
        if self.requested.is_some() && (x != 0. || y != 0.) {
            self.camera[1] += x;
            self.camera[2] += y;
            self.send();
            cx.notify();
        }
    }
    // Only a completed frame can request the next one. No periodic wakeup
    // for static views, small figures, hidden windows or a backed-up pipe.
    fn animate(&mut self, active: bool, drawer: f32, cx: &mut Context<Footplate>) {
        let picture = self.painted.as_ref().filter(|p| {
            active
                && !self.waiting
                && self.failure.is_none()
                && self.screen.is_some_and(|s| {
                    motion_visible(&p.motion, s, self.crop.unwrap_or_default(), drawer)
                })
        });
        let Some(p) = picture else {
            self.animation = None;
            self.tick = None;
            return;
        };
        if self.animation.is_some() {
            return;
        }
        let at = next_frame(self.tick.unwrap_or(p.started), Instant::now());
        self.animation = Some(cx.spawn(async move |this, cx| {
            #[cfg(target_os = "macos")]
            cx.background_executor()
                .spawn(async move { wait_for_frame(at) })
                .await;
            #[cfg(not(target_os = "macos"))]
            cx.background_executor()
                .timer(at.saturating_duration_since(Instant::now()))
                .await;
            let _ = this.update(cx, |this, _| {
                this.panel.send();
                this.panel.tick = Some(at);
            });
        }));
    }
    fn start(&mut self, plugin: Arc<Plugin>, cx: &mut Context<Footplate>) {
        let (ready, pictures) = async_channel::bounded(1);
        let (worker, quit) = Worker::start(plugin.clone(), ready, cx);
        self.worker = Some(worker);
        let run = self.run;
        cx.spawn(async move |view, cx| {
            let _quit = quit;
            let reason = loop {
                let (generation, picture) = match pictures.recv().await {
                    Ok(Ok(pair)) => pair,
                    Ok(Err(why)) => break why,
                    Err(_) => break "Could not draw this line. Press 0 to retry.".to_string(),
                };
                if view
                    .update(cx, |this, cx| {
                        let panel = &mut this.panel;
                        if panel.run == run && panel.generation == generation {
                            if let Some(old) = panel.painted.take().and_then(|p| p.image.atlas()) {
                                cx.drop_image(old, None);
                            }
                            this.plugins.refusal(&plugin, None);
                            panel.waiting = false;
                            panel.painted = Some(picture);
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            };
            let _ = view.update(cx, |this, cx| {
                if this.panel.run == run {
                    this.panel.waiting = false;
                    this.plugins.refusal(&plugin, Some(&reason));
                    this.panel.failure = Some(reason);
                    this.panel.worker = None;
                    // Wait for the worker's refusal before showing the row.
                    // A catalog fetch would replace the shot's fixture.
                    #[cfg(all(debug_assertions, unix))]
                    if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("settings-view-refused") {
                        this.settings_open = true;
                        this.settings.section = crate::settings::Section::Plugins;
                    }
                    if let Some(old) = this.panel.painted.take().and_then(|p| p.image.atlas()) {
                        cx.drop_image(old, None);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
// Keep a steady cadence through small scheduling delays. A slow frame
// starts the clock afresh instead of queuing catch-up requests.
fn next_frame(previous: Instant, now: Instant) -> Instant {
    (previous + Duration::from_secs(1) / 30).max(now)
}

// macOS can coalesce a 50 ms dispatch_after into over 100 ms. Use the
// frame proof's one-shot timer off the window thread, only while moving.
#[cfg(target_os = "macos")]
fn wait_for_frame(at: Instant) {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let Some(delay) = at.checked_duration_since(Instant::now()) else {
        return;
    };
    let fd = unsafe { libc::kqueue() };
    if fd >= 0 {
        let queue = unsafe { OwnedFd::from_raw_fd(fd) };
        let timer = libc::kevent {
            ident: 1,
            filter: libc::EVFILT_TIMER,
            flags: libc::EV_ADD | libc::EV_ONESHOT,
            fflags: libc::NOTE_NSECONDS | libc::NOTE_CRITICAL,
            data: delay.as_nanos().max(1) as isize,
            udata: std::ptr::null_mut(),
        };
        let mut event = timer;
        if unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                &timer,
                1,
                &mut event,
                1,
                std::ptr::null(),
            )
        } == 1
            && event.flags & libc::EV_ERROR == 0
        {
            return;
        }
    }
    std::thread::sleep(at.saturating_duration_since(Instant::now()));
}

fn motion_visible(areas: &[[f32; 4]], screen: Screen, left: f32, drawer: f32) -> bool {
    let right = left + screen.w - drawer;
    areas
        .iter()
        .any(|&[x, y, w, h]| x + w > left && x < right && y + h > 0. && y < screen.h)
}

fn reveal(right: f32, width: f32, drawer: f32) -> f32 {
    // Keep a little ground beside the selected wagon when it would be clipped.
    (right + 24. - (width - drawer)).ceil().clamp(0., drawer)
}

impl Footplate {
    fn view_drawer_width(&self) -> f32 {
        if self.drawer.is_some() {
            self.inspector.width
        } else {
            0.
        }
    }
    pub(super) fn open_panel(
        &mut self,
        plugin: Arc<Plugin>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.is_none() {
            return;
        }
        self.set_mode(Mode::Timetable, window, cx);
        self.drawer = None;
        self.depot_panel = None;
        self.context = None;
        self.change_in_window(Some(window), cx, stand_under);
        self.panel.reset();
        self.panel.plugin = Some(plugin);
        self.row_to.set(true);
        cx.notify();
    }

    pub(super) fn list_panel(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut list = self.list_body().child(depots_head(None, palette));
        for depot in model.depots() {
            list = list.child(self.depot_group(model, depot, false, palette, cx));
        }
        self.column(
            super::ui::scrolls(list, &self.rows),
            palette,
            top,
            window,
            cx,
        )
    }

    pub(super) fn step_panel(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.screen_open = None;
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let mut rows = Vec::new();
        for d in model.depots() {
            rows.push(Selected::Line(d.name.clone()));
            rows.extend(model.flow_stops(d));
        }
        if rows.is_empty() {
            return;
        }
        let current = rows
            .iter()
            .position(|r| Some(r) == model.selected())
            .unwrap_or(0);
        let next = (current as isize + by).rem_euclid(rows.len() as isize) as usize;
        self.select(rows.swap_remove(next), window, cx);
    }

    pub(super) fn sync_panel(
        &mut self,
        window: &mut Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) {
        let inactive = self.mode() != Mode::Timetable
            || self.model.as_ref().is_some_and(|m| {
                matches!(m.selected(), Some(Selected::Bead(_) | Selected::NoLine))
            });
        // Until a yard has answered there is no line to draw.
        let hidden = self.model.is_none()
            || self.row_covered()
            || self.switch_question.is_some()
            || self.first_run.is_some()
            || !self.keeps_view();
        let drawer = self.view_drawer_width();
        // While the yard is reconnected to the picture stands as it was,
        // and nothing in it moves: what moves says that work goes on.
        let active = self.front && window.is_visible() && self.down.is_none();
        let panel = &mut self.panel;
        if inactive && panel.plugin.is_some() {
            panel.leave();
        }
        if panel.plugin.is_none() || hidden {
            if panel.requested.is_some() {
                panel.reset();
            }
            if let Some(old) = panel.painted.take().and_then(|p| p.image.atlas()) {
                let _ = window.drop_image(old);
            }
            return;
        }
        let Some(screen) = panel.screen else { return };
        if drawer == 0. {
            panel.crop = None;
        } else if panel.crop.is_none() {
            let right = panel
                .painted
                .as_ref()
                .and_then(|p| {
                    p.wagons
                        .iter()
                        .find(|(id, _)| Some(id) == self.drawer.as_ref())
                })
                .map_or(0., |(_, b)| f32::from(b.right()));
            panel.crop = Some(reveal(right, screen.w, drawer));
        }
        let model = self.model.as_ref().unwrap();
        let selected = selection(model);
        let previous = panel.requested.as_ref();
        let same = previous.is_some_and(|v| {
            v.session == self.session && Some(&v.row) == model.selected() && screen == v.screen
        });
        if same
            && let (Some(v), Some((depot, _))) = (previous, selected)
            && v.dark == palette.dark
            && depot == &v.depot
        {
            panel.animate(active, drawer, cx);
            return;
        }
        if !same {
            panel.camera = FIT;
            panel.drag = None;
        }
        panel.cursor = None;
        panel.generation += 1;
        panel.requested = None;
        panel.failure = None;
        if let Some(old) = panel.painted.take().and_then(|p| p.image.atlas()) {
            let _ = window.drop_image(old);
        }
        let Some((depot, flow)) = selected else {
            panel.reset();
            return;
        };
        let Some(snapshot) = snapshot(depot, flow) else {
            panel.reset();
            return;
        };
        if screen.w <= 112. || screen.h <= 192. {
            panel.reset();
            return;
        }
        if panel.worker.is_none() {
            panel.start(panel.plugin.clone().unwrap(), cx);
        }
        panel.requested = Some(Shown {
            depot: depot.clone(),
            row: model.selected().unwrap().clone(),
            screen,
            dark: palette.dark,
            session: self.session,
            snapshot: Arc::new(snapshot),
        });
        panel.send();
    }
    /// Fits the line in the pane, or draws a view that failed again: `0`,
    /// and "Try Again" under a failed view's reason.
    pub(super) fn fit_line(&mut self, cx: &mut Context<Self>) {
        let p = &mut self.panel;
        if p.failure.is_some() {
            p.reset();
        } else {
            p.camera = FIT;
            p.send();
        }
        cx.notify();
    }
    fn step_wagon(&mut self, next: bool, cx: &mut Context<Self>) {
        let Some(p) = &self.panel.painted else {
            return;
        };
        let n = p.wagons.len();
        if n == 0 {
            return;
        }
        let at = self.panel.cursor;
        self.panel.cursor = Some(if next {
            at.map_or(0, |i| (i + 1) % n)
        } else {
            at.map_or(n - 1, |i| (i + n - 1) % n)
        });
        cx.notify();
    }

    pub(super) fn view_pane(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        let panel = &self.panel;
        let selected = selection(model);
        let title = match selected {
            Some((d, Some(f))) => format!("{} › {}", d.name, Self::flow_shown(d, f)),
            Some((d, None)) => d.name.clone(),
            None => panel.plugin.as_ref().unwrap().label.clone(),
        };
        let frame = panel.painted.as_ref();
        let count = frame.map_or(0, |p| {
            p.wagons.len() + p.overflow.iter().map(|(n, _)| n).sum::<usize>()
        });
        let mut keys = vec![row("tab", "switch", MAC)];
        if count > 0 && self.drawer.is_none() {
            keys.push(row("← →", "wagon", MAC));
        }
        if panel.can_open() && panel.cursor.is_some() && self.drawer.is_none() {
            keys.push(row("enter", "open bead", MAC));
        }
        if self.drawer.is_none() && frame.is_some() {
            keys.extend([
                row("±", "zoom", MAC),
                row("0", "fit", MAC),
                row("shift-← ↑ ↓ →", "pan", MAC),
            ]);
        }
        let failed = panel.failure.is_some() && plugins::supported().is_ok();
        if failed {
            keys.push(row("0", "retry", MAC));
        }
        // What the view shows, and which wagon the keys stand at.
        let at = frame
            .and_then(|p| panel.cursor.and_then(|i| p.wagons.get(i)))
            .map(|(id, _)| id.clone());
        let quiet = frame.map(|_| {
            let count = format!("{count} {}", if count == 1 { "wagon" } else { "wagons" });
            match at {
                Some(at) => format!("{count} \u{b7} {at}"),
                None => count,
            }
        });
        let mut head = pane_head("line view", title, palette);
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
        }
        if let Some(quiet) = quiet {
            head = head.quiet(quiet);
        }
        // While a bead's drawer stands beside the view its keys are the
        // drawer's, so the tips say none.
        let key = |key: &str| self.drawer.is_none().then(|| spell(key, MAC));
        let still = frame.is_none();
        let zoom = |id: &'static str, icon: IconName, title: &'static str, k: &str, dy: f32| {
            button_symbol(id, icon, tip_of(title, key(k)))
                .disabled(still)
                .tab_stop(false)
                .on_click(cx.listener(move |this, _, _, cx| this.panel.zoom([0., 0.], dy, cx)))
        };
        let head = head.trail(
            div()
                .flex()
                .gap_1()
                .child(zoom(
                    "view zoom out",
                    IconName::ZoomOut,
                    "Zoom Out",
                    "-",
                    -100.,
                ))
                .child(zoom("view zoom in", IconName::ZoomIn, "Zoom In", "+", 100.))
                .child(
                    button_symbol("view fit", IconName::Scan, tip_of("Zoom to Fit", key("0")))
                        .disabled(still && !failed)
                        .tab_stop(false)
                        .on_click(cx.listener(|this, _, _, cx| this.fit_line(cx))),
                ),
        );
        let entity = cx.weak_entity();
        let last = panel.screen;
        let centre = panel.centre;
        let image = frame.map(|p| p.image.clone());
        let picture = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let screen = Screen {
                    w: bounds.size.width.into(),
                    h: bounds.size.height.into(),
                    k: window.scale_factor(),
                };
                let now = bounds.center();
                if last != Some(screen) || now != centre {
                    cx.defer(move |cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.panel.screen = Some(screen);
                            this.panel.centre = now;
                            cx.notify();
                        });
                    });
                }
                if last == Some(screen)
                    && let Some(image) = image
                {
                    image.paint(bounds, window);
                }
            },
        )
        .absolute()
        .size_full();
        // Match the drawer's occupied width with an equal overflow. The
        // canvas, overlays and input coordinates keep the same logical size.
        let drawer = self.view_drawer_width();
        let crop = panel.crop.unwrap_or_default().min(drawer);
        let mut body = div()
            .absolute()
            .left(px(-crop))
            .right(px(crop - drawer))
            .top_0()
            .bottom_0()
            .overflow_hidden()
            .child(picture)
            .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, window, cx| {
                let at = e.position - this.panel.centre;
                this.panel.zoom(
                    [at.x.into(), at.y.into()],
                    e.delta.pixel_delta(window.line_height()).y.into(),
                    cx,
                );
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &gpui::MouseDownEvent, _, _| {
                    this.panel.drag = Some(e.position);
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &gpui::MouseMoveEvent, _, cx| {
                if e.pressed_button != Some(MouseButton::Left) {
                    this.panel.drag = None;
                }
                if let Some(last) = this.panel.drag {
                    let d = e.position - last;
                    this.panel.drag = Some(e.position);
                    this.panel.pan(d.x.into(), d.y.into(), cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.panel.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.panel.drag = None),
            );
        if let Some(p) = frame {
            if p.lines.len() > 1 && panel.screen.is_some_and(|s| s.w >= 480.) {
                for (name, at) in &p.lines {
                    body = body.child(
                        div()
                            .absolute()
                            .left(at.x - px(114.))
                            .top(at.y - px(9.))
                            .w(px(108.))
                            .text_right()
                            .truncate()
                            .text_size(rems(TYPE_META))
                            .child(name.clone()),
                    );
                }
            }
            // Leave a chip out where the next station would overwrite it.
            let mut labels: Vec<(f32, f32, f32)> = vec![];
            for (stage, at) in &p.stations {
                let w = (stage.chars().count() as f32 * 7. + 12.).min(120.);
                let (x, y) = (f32::from(at.x), f32::from(at.y) + 8.);
                if labels
                    .iter()
                    .any(|&(a, b, r)| (x - a).abs() < (r + w) * 0.5 + 3. && (y - b).abs() < 19.)
                {
                    continue;
                }
                labels.push((x, y, w));
                body = body.child(
                    div()
                        .absolute()
                        .left(px(x - w / 2.))
                        .top(px(y))
                        .w(px(w))
                        .text_center()
                        .truncate()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.text)
                        .rounded(px(RADIUS_CONTROL))
                        .bg(palette.raised)
                        .border_1()
                        .border_color(palette.strong)
                        .child(stage.clone()),
                );
            }
            for (extra, at) in &p.overflow {
                body = body.child(
                    div()
                        .absolute()
                        .left(at.x - px(32.))
                        .top(at.y - px(10.))
                        .w(px(32.))
                        .text_center()
                        .rounded_full()
                        .bg(palette.raised)
                        .border_1()
                        .border_color(palette.strong)
                        .text_size(rems(TYPE_META))
                        .child(format!("+{extra}")),
                );
            }
            for (index, (id, area)) in p.wagons.iter().enumerate() {
                let picked = panel.cursor == Some(index);
                let w = area.size.width.max(px(24.));
                let h = area.size.height.max(px(24.));
                let pos = area.center();
                let bead = id.clone();
                let tip = model
                    .flow_bead(id)
                    .map_or_else(|| id.clone(), |(b, _)| format!("{id} · {}", b.title));
                body = body.child(
                    div()
                        .id(("view-wagon", index))
                        .absolute()
                        .left(pos.x - w / 2.)
                        .top(pos.y - h / 2.)
                        .w(w)
                        .h(h)
                        .rounded(px(RADIUS_CONTROL))
                        .border_2()
                        .border_color(gpui::transparent_black())
                        .when(picked, |el| el.border_color(palette.accent))
                        .when(!picked, |el| el.hover(|s| s.border_color(palette.strong)))
                        .tooltip(tip_words(tip).build())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if this.panel.can_open() {
                                this.open_bead(bead.clone(), window, cx)
                            }
                        })),
                );
            }
        } else {
            // Even without a depot or room for a frame, a chosen view
            // should say why this build cannot open it.
            let status = panel
                .failure
                .as_deref()
                .or_else(|| plugins::supported().err())
                .unwrap_or_else(|| match selected {
                    None if model.depots().is_empty() => "There are no depots yet.",
                    None => "Choose a depot to see its line.",
                    Some((d, _)) if !d.error.is_empty() => d.error.as_str(),
                    _ if panel.requested.is_none() => "This flow has no stages.",
                    _ => "Drawing the line…",
                });
            // What went wrong has its mark; what is only so has none.
            let wrong = panel.failure.is_some()
                || plugins::supported().is_err()
                || selected.is_some_and(|(d, _)| !d.error.is_empty());
            // The words wrap in a narrow pane, the mark on their first line.
            let status = div()
                .debug_selector(|| "line view status".into())
                .min_w_0()
                .max_w_full()
                .flex()
                .items_start()
                .gap_2()
                .when(wrong, |el| {
                    el.text_color(palette.text).child(
                        div()
                            .flex_none()
                            .h(select::line_of(TYPE_BODY))
                            .flex()
                            .items_center()
                            .child(status_mark(MarkShape::Triangle, palette.warn, palette)),
                    )
                })
                .child(div().min_w_0().child(status.to_string()));
            // A failed view can be drawn again, as Zoom to Fit does. While a
            // bead's drawer stands beside the view, `0` is not the view's.
            let again = failed.then(|| {
                let (id, label) = ("line view retry", "Try Again");
                in_row(match key("0") {
                    Some(key) => tipped(button_bezel(id, label), id, tip_of(label, Some(key))),
                    None => button_bezel(id, label),
                })
                .tab_stop(false)
                .on_click(cx.listener(|this, _, _, cx| this.fit_line(cx)))
            });
            body = body
                .flex()
                .items_center()
                .justify_center()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .px_4()
                .child(match again {
                    None => status,
                    Some(button) => div()
                        .min_w_0()
                        .max_w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .child(status)
                        .child(button),
                });
        }
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(head)
            // The status stands over the picture's top: a row of its own would
            // size the view anew, and the camera go back to the whole line.
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .overflow_hidden()
                    .child(body)
                    .children(self.lead_status(palette, cx).map(|status| {
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .w_full()
                            .bg(palette.ground)
                            .child(status)
                    })),
            )
            // The key hint bar, while the window draws its key hints: where
            // it draws none the picture has the bar's height.
            .children(
                self.hints()
                    .then(|| self.foot_clear(key_bar_fitted("line view", &keys, palette))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_views_keep_same_named_flows_separate_and_projects_only_the_chosen_flow() {
        let depot: FlowDepot = serde_json::from_value(serde_json::json!({
            "name":"works","flows":[
                {"name":"empty","stages":[]},
                {"name":"default","stages":[{"stage":"build","group":"builders","limit":9,
                    "beads":[{"bead":"w-1","title":"private","working":true}]}]},
                {"name":"default","type":"issue","stages":[
                    {"stage":"build","human":true,"lamp":"turn","beads":[{"bead":"w-2"}]},
                    {"stage":"land","terminal":true}
                ],"landings":[{"bead":"w-3"}]}
            ]
        }))
        .unwrap();
        let all = snapshot(&depot, None).unwrap();
        let flows = all.data["depots"][0]["flows"].as_array().unwrap();
        assert_eq!(flows.len(), 2);
        assert_ne!(flows[0]["label"], flows[1]["label"]);
        assert!(!all.data.to_string().contains("private"));
        let only = snapshot(&depot, Some(&depot.flows[2])).unwrap();
        assert!(!only.beads.contains("w-1"));
        assert!(only.beads.contains("w-2") && only.beads.contains("w-3"));
        assert!(snapshot(&depot, Some(&depot.flows[0])).is_none());
    }

    #[test]
    fn external_views_keep_the_wagon_visible_without_rescaling() {
        let start = Instant::now();
        let tick = next_frame(start, start + Duration::from_millis(20));
        assert_eq!(tick - start, Duration::from_secs(1) / 30);
        let late = start + Duration::from_millis(190);
        assert_eq!(next_frame(tick, late), late);
        let screen = Screen {
            w: 1088.,
            h: 816.,
            k: 2.,
        };
        assert_eq!(reveal(640., screen.w, 320.), 0.);
        let shift = reveal(990., screen.w, 320.);
        assert_eq!(shift, 246.);
        assert!(motion_visible(
            &[[970., 100., 20., 40.]],
            screen,
            shift,
            320.
        ));
        assert!(!motion_visible(&[[970., 100., 20., 40.]], screen, 0., 320.));
        assert!(!motion_visible(
            &[[5., 100., 20., 40.]],
            screen,
            shift,
            320.
        ));
        assert!(!motion_visible(&[], screen, 0., 0.));
    }
    #[test]
    fn external_views_zoom_about_pointer_after_pan() {
        let at = [-120., 70.];
        let before = [2., 89., -45.];
        let next = zoomed(before, at, 150.);
        for i in 1..=2 {
            let world = (at[i - 1] - before[i]) / before[0];
            assert!((world * next[0] + next[i] - at[i - 1]).abs() < 0.001);
        }
        assert_eq!(zoomed(FIT, at, 5000.)[0], 8.);
        assert_eq!(zoomed(FIT, at, -5000.)[0], 0.5);
    }
}
