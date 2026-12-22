//! Where the window opens, and the frame it comes back to. A first launch
//! opens it at a size that fits the display ([`opening`]); a later one in
//! the frame it was left in ([`restore`]), which the settings keep
//! ([`Frame`]) once the window has stood still for half a second after it
//! was moved or resized. What the launch itself makes of the window is no
//! such change and rewrites nothing ([`Keeper::takes`]). The rules are plain
//! functions over the displays' rectangles, tested with no screen; [`here`]
//! hands them this machine's displays as gpui lists them, and the keeper at
//! the foot writes the frame through the settings' one door
//! (`Footplate::set`), behind a door of its own (`Means::place`), which a
//! test's window has shut.
//!
//! The pixels and the origin are the system's, as gpui gives a window's
//! frame: on a Mac from the top left of the window's own display, on
//! Windows and under X11 from the top left of the whole desktop. So a frame
//! is kept with its display's uuid, and found again by it. Every system
//! runs the same functions; what differs between them is told to the rules
//! in a word each: whether a display tells what of it is free
//! ([`Screen::told`]), whether the system's title bar stands outside the
//! bounds gpui names ([`less_frame`]), whether a window that fills its
//! display tells the frame it goes back to ([`filling`]), and whether a new
//! window stands at once as it was opened ([`Keeper::takes`]).

use std::ffi::OsString;
use std::time::Duration;

use gpui::{
    App, Bounds, Context, DisplayId, Pixels, PlatformDisplay, Task, Window, WindowBounds, point,
    px, size,
};

use super::Footplate;
use super::metrics::{OPEN_H, OPEN_MARGIN, OPEN_W, WINDOW_MIN, WINDOW_MIN_H};
use crate::settings::{Frame, FrameState, Settings};

/// How long the window stands still before its frame is kept. gpui tells
/// of every step of a drag, and the settings file is written whole: once,
/// when the drag has ended.
pub(crate) const PAUSE: Duration = Duration::from_millis(500);

/// What is taken off each edge of a display that does not tell what of it
/// is free ([`visible`]), in pixels: the tallest of the usual panels (a
/// KDE panel's 44, the 32 of GNOME's top bar), rounded up.
const PANELS: f32 = 48.;

/// Whether this system tells what of a display is free of its bars: a Mac
/// does (the menu bar and the Dock) and so does Windows (the taskbar).
/// gpui has no such word from X11 or Wayland, and answers the display
/// whole there.
const TELLS_VISIBLE: bool = cfg!(any(target_os = "macos", target_os = "windows"));

/// Whether this system's title bar and frame stand outside the bounds gpui
/// opens a window with and tells of it, so that the rules leave them their
/// room ([`less_frame`]): Windows. A Mac's title bar is inside them, and on
/// Linux the desktop places the window, and a title bar of its own with it.
const FRAMED: bool = cfg!(target_os = "windows");

/// How far such a window reaches above the bounds gpui names, and how far
/// below them, in pixels. gpui halves the height the title bar and the
/// frame take between the two ends, wherever they stand: of the 39 they
/// are at 100 % (31 above what is footplate's and 8 below) 19 lie above the
/// bounds and 20 below, the last 7 of which are a border nobody sees. At
/// the larger scales it is as much or a little less.
const ABOVE: f32 = 19.;
const BELOW: f32 = 13.;

/// Whether a new window stands at once as it was opened, as a Mac's and
/// Windows' does ([`Keeper::takes`]). On Linux the desktop has its say
/// after gpui has opened the window: X11's window manager places it, since
/// gpui asks for no place there, a tiling desktop gives it a size of its
/// own, and of several outputs Wayland names the one it is on.
pub(super) const STANDS_AT_ONCE: bool = cfg!(any(target_os = "macos", target_os = "windows"));

/// A display as the rules read it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Screen {
    /// The system's uuid for it, by which a kept frame finds it again.
    /// Empty where the system gives none.
    pub uuid: String,
    /// The display whole.
    pub bounds: Bounds<Pixels>,
    /// What of it is free for a window: what the system tells, or what
    /// stands in for that ([`visible`]), less the room of a frame that the
    /// bounds leave out ([`less_frame`]).
    pub visible: Bounds<Pixels>,
    /// Whether the system told `visible`. Where it did not, `visible` is a
    /// guess, good for the size of a first opening and for nothing else:
    /// see [`restore`].
    pub told: bool,
}

impl Screen {
    /// A display from what the system says of it: its uuid if it gives
    /// one, its bounds, and what it calls free (`free`), which counts only
    /// where the system tells that at all (`tells`, [`TELLS_VISIBLE`]);
    /// and whether a window's frame is to have its room there as well
    /// (`framed`, [`FRAMED`]).
    pub(crate) fn of(
        uuid: Option<String>,
        bounds: Bounds<Pixels>,
        free: Bounds<Pixels>,
        tells: bool,
        framed: bool,
    ) -> Screen {
        Screen {
            uuid: named(uuid),
            bounds,
            visible: less_frame(visible(bounds, free, tells), framed),
            told: tells,
        }
    }
}

/// A display's uuid as a frame is kept under it: the system's, or none
/// where it gives none or gives the nil one, which names no display. X11
/// has that one for its whole screen, whatever monitors make it up.
fn named(uuid: Option<String>) -> String {
    match uuid {
        Some(uuid) if uuid.chars().any(|c| c != '0' && c != '-') => uuid,
        _ => String::new(),
    }
}

/// What of a display is free for a window: what the system tells (`free`),
/// or, where it tells nothing (`tells` is false, and `free` is then the
/// display whole), the display less [`PANELS`] at every edge, since a
/// panel may stand at any of them. A display too small for that keeps its
/// middle.
pub(crate) fn visible(bounds: Bounds<Pixels>, free: Bounds<Pixels>, tells: bool) -> Bounds<Pixels> {
    if tells {
        return free;
    }
    let (x, y, width, height) = sides(bounds);
    let (across, down) = (PANELS.min(width / 2.), PANELS.min(height / 2.));
    rect(
        x + across,
        y + down,
        width - 2. * across,
        height - 2. * down,
    )
}

/// `free` as the room for the bounds gpui names of a window, which are what
/// the rules place: `free` as it stands on a Mac and on Linux. Where the
/// system's title bar and frame stand outside those bounds (`framed`,
/// [`FRAMED`]), it is less by what the window reaches above them and below
/// them ([`ABOVE`], [`BELOW`]): with the bounds at the very top of it the
/// title bar, which the window is taken hold of by, is on the display
/// still, and with them at its foot the window ends above the taskbar.
fn less_frame(free: Bounds<Pixels>, framed: bool) -> Bounds<Pixels> {
    if !framed {
        return free;
    }
    let (x, y, width, height) = sides(free);
    rect(x, y + ABOVE, width, height - ABOVE - BELOW)
}

/// The bounds a first launch opens the window at, in what a display has
/// free (`visible`): [`OPEN_W`] by [`OPEN_H`] where there is the room, else
/// what is free less [`OPEN_MARGIN`] at each edge, and never under the
/// window's floor. Centred across, with a third of the free height above
/// it and two thirds below: somewhat above the middle, where a Mac puts a
/// new window itself. A display with less than the floor has the window
/// from its top left corner.
pub(crate) fn opening(visible: Bounds<Pixels>) -> Bounds<Pixels> {
    let (left, top, room_w, room_h) = sides(visible);
    let width = OPEN_W.min(room_w - 2. * OPEN_MARGIN).max(WINDOW_MIN);
    let height = OPEN_H.min(room_h - 2. * OPEN_MARGIN).max(WINDOW_MIN_H);
    let across = ((room_w - width) / 2.).max(0.).floor();
    let down = ((room_h - height) / 3.).max(0.).floor();
    rect(left + across, top + down, width, height)
}

/// The opening size with no display known to hold it to or to place it
/// on, from the origin: gpui and the system put it somewhere.
fn unplaced() -> Bounds<Pixels> {
    rect(0., 0., OPEN_W.max(WINDOW_MIN), OPEN_H.max(WINDOW_MIN_H))
}

/// What a launch opens the window with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Restored {
    /// The frame and the state, as gpui takes them: a window that opens
    /// maximized or in full screen carries the frame it goes back to.
    pub bounds: WindowBounds,
    /// The display it opens on, by its place among the displays given.
    /// None where none was given.
    pub display: Option<usize>,
}

/// The bounds, the display and the state a launch opens the window with,
/// from the frame the settings keep (`saved`) and the displays there are
/// now, the primary first.
///
/// Nothing kept is a first launch: [`opening`] on the primary display. A
/// kept frame opens on the display it was kept on, found by its uuid; if
/// that is gone, on the one the frame overlaps most; else on the primary.
/// There it is never larger than what the display has free nor smaller
/// than the window's floor, and it is moved, not shrunk, until it lies
/// inside what is free: a window never opens under the menu bar, or off a
/// display that was unplugged. A window left maximized or in full screen
/// comes back so, with the kept frame as the one it returns to.
///
/// That holds where the system tells what a display has free
/// ([`Screen::told`]: a Mac, Windows). Where it does not (Linux), what
/// stands in is a guess, and a kept frame is not held to a guess: a window
/// the desktop let the person tile against an edge would come back
/// smaller at every launch. There a frame found on its own display comes
/// back as it was left, held to the floor alone, and one that opens on
/// another display is held inside that display whole.
///
/// The first of the two is not held to its own display's size either, and
/// so opens too large on a smaller monitor that took the place of the one
/// it was kept on: Wayland knows a display by its connector. But under a
/// fractional scale gpui tells a display there smaller than it is (its
/// pixels over the next whole scale), with no word of the scale, so that a
/// frame that fits it would be cut at every launch.
pub(crate) fn restore(saved: Option<&Frame>, displays: &[Screen]) -> Restored {
    let Some(frame) = saved.filter(|frame| frame.stands()) else {
        let primary = displays.first();
        return Restored {
            bounds: WindowBounds::Windowed(
                primary.map_or_else(unplaced, |primary| opening(primary.visible)),
            ),
            display: primary.map(|_| 0),
        };
    };
    let kept = rect(frame.x, frame.y, frame.width, frame.height);
    let display = chosen(frame, kept, displays);
    let bounds = match display {
        Some((place, own)) => held(kept, &displays[place], own),
        None => fit(kept, kept),
    };
    Restored {
        bounds: match frame.state {
            FrameState::Windowed => WindowBounds::Windowed(bounds),
            FrameState::Maximized => WindowBounds::Maximized(bounds),
            FrameState::Fullscreen => WindowBounds::Fullscreen(bounds),
        },
        display: display.map(|(place, _)| place),
    }
}

/// The display a kept frame opens on, by its place among `displays`, and
/// whether it is the one the frame was kept on: that one by its uuid, else
/// the one the frame overlaps most (the earlier of two it overlaps alike,
/// so the primary of them), else the first, which is the primary. None
/// where there is no display.
fn chosen(frame: &Frame, kept: Bounds<Pixels>, displays: &[Screen]) -> Option<(usize, bool)> {
    if !frame.uuid.is_empty()
        && let Some(place) = displays
            .iter()
            .position(|display| display.uuid == frame.uuid)
    {
        return Some((place, true));
    }
    let mut most: Option<(usize, f32)> = None;
    for (place, display) in displays.iter().enumerate() {
        let shared = overlap(kept, display.bounds);
        if shared > most.map_or(0., |(_, area)| area) {
            most = Some((place, shared));
        }
    }
    let place = match most {
        Some((place, _)) => place,
        None if displays.is_empty() => return None,
        None => 0,
    };
    Some((place, false))
}

/// A kept frame as it opens on `screen`, which is the display it was kept
/// on (`own`) or another: see [`restore`].
fn held(kept: Bounds<Pixels>, screen: &Screen, own: bool) -> Bounds<Pixels> {
    match (screen.told, own) {
        (true, _) => fit(kept, screen.visible),
        // As it was left: `kept` is its own room, and the floor alone
        // holds it.
        (false, true) => fit(kept, kept),
        (false, false) => fit(kept, screen.bounds),
    }
}

/// `kept` no larger than `room` and no smaller than the window's floor,
/// then moved, not shrunk, until it lies inside `room`. Where the floor is
/// more than the room has, it begins at the room's left or top edge.
fn fit(kept: Bounds<Pixels>, room: Bounds<Pixels>) -> Bounds<Pixels> {
    let (x, y, width, height) = sides(kept);
    let (left, top, room_w, room_h) = sides(room);
    let width = width.min(room_w).max(WINDOW_MIN);
    let height = height.min(room_h).max(WINDOW_MIN_H);
    rect(
        slid(x, width, left, room_w),
        slid(y, height, top, room_h),
        width,
        height,
    )
}

/// Where a stretch `long` that began at `at` begins once it lies within
/// the `room` from `start`: where it was if it fits there, else moved by
/// as little as brings it in, and at `start` where it is longer than the
/// room.
fn slid(at: f32, long: f32, start: f32, room: f32) -> f32 {
    at.min(start + room - long).max(start)
}

/// The area two rectangles share, nothing where they do not meet.
fn overlap(one: Bounds<Pixels>, other: Bounds<Pixels>) -> f32 {
    let (x, y, width, height) = sides(one);
    let (left, top, room_w, room_h) = sides(other);
    let wide = (x + width).min(left + room_w) - x.max(left);
    let high = (y + height).min(top + room_h) - y.max(top);
    if wide > 0. && high > 0. {
        wide * high
    } else {
        0.
    }
}

/// A rectangle's left, top, width and height as numbers.
fn sides(bounds: Bounds<Pixels>) -> (f32, f32, f32, f32) {
    (
        bounds.origin.x.into(),
        bounds.origin.y.into(),
        bounds.size.width.into(),
        bounds.size.height.into(),
    )
}

/// The rectangle of a left, a top, a width and a height.
fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

/// What is kept of a window as it stands (`stands`, gpui's word for its
/// bounds and state) on the display the system gives `uuid` for: of a
/// window that is maximized or in full screen, the frame it goes back to.
/// None where that is no frame a window stands in, which no system tells.
pub(crate) fn frame(stands: WindowBounds, uuid: Option<String>) -> Option<Frame> {
    let (bounds, state) = match stands {
        WindowBounds::Windowed(bounds) => (bounds, FrameState::Windowed),
        WindowBounds::Maximized(bounds) => (bounds, FrameState::Maximized),
        WindowBounds::Fullscreen(bounds) => (bounds, FrameState::Fullscreen),
    };
    let (x, y, width, height) = sides(bounds);
    let frame = Frame {
        x,
        y,
        width,
        height,
        uuid: named(uuid),
        state,
    };
    frame.stands().then_some(frame)
}

/// Whether the system tells, of a window that fills its display, the frame
/// it goes back to. X11 does not, as gpui reads it (`compositor` is gpui's
/// name for what draws the desktop, empty off Linux): a maximized window's
/// frame is there the one it fills, and of full screen its bounds say
/// nothing.
fn tells_return(compositor: &str) -> bool {
    compositor != "X11"
}

/// What is kept of a window read as `now`, which gpui says is in full
/// screen or is not (`fullscreen`). Where the system tells the frame a
/// window that fills its display goes back to (`returns`), `now` says it
/// all. Where it does not, a window in full screen is kept as one, and the
/// frame a filling window goes back to is the last one known (`last`), the
/// one it stood in before it filled its display: so the next launch opens
/// it filling the display again, over the frame it had as a window.
fn filling(now: Frame, fullscreen: bool, last: Option<&Frame>, returns: bool) -> Frame {
    if returns {
        return now;
    }
    let state = if fullscreen {
        FrameState::Fullscreen
    } else {
        now.state
    };
    match (state, last) {
        (FrameState::Windowed, _) => now,
        (_, Some(last)) => Frame {
            uuid: now.uuid,
            state,
            ..last.clone()
        },
        (_, None) => Frame { state, ..now },
    }
}

/// What stands of a window read as `now` while it shows or does not
/// (`shows`). Windows and X11 tell of a maximized window that is minimized
/// as of a window, and it fills its display again when it is back: so one
/// that was last known (`last`) to fill its display, and reads as a window
/// while it does not show, stands as it was last known. Nobody moves a
/// window that does not show.
fn unshown(now: Frame, last: Option<&Frame>, shows: bool) -> Frame {
    match last {
        Some(last)
            if !shows
                && now.state == FrameState::Windowed
                && last.state != FrameState::Windowed =>
        {
            last.clone()
        }
        _ => now,
    }
}

/// Whether this run is posed for a picture: a debug build's shot of a
/// state (`FOOTPLATE_SHOT`, shot.rs) or at a size (`SHOT_SIZE`). Its
/// window opens at the shot's own size, as its pictures were always taken,
/// and keeps no frame, so that the settings stay what the shot wrote and a
/// person's own gain nothing from a picture. A release build reads neither
/// variable, nor does Windows, which has no shot.
pub(crate) fn posed() -> bool {
    cfg!(all(debug_assertions, unix))
        && posed_by(
            std::env::var_os("FOOTPLATE_SHOT"),
            std::env::var_os("SHOT_SIZE"),
        )
}

/// Whether what the two variables hold poses a run. One that is set to
/// nothing asks for nothing, as shot.rs reads it.
fn posed_by(state: Option<OsString>, size: Option<OsString>) -> bool {
    let asked = |value: Option<OsString>| value.is_some_and(|value| !value.is_empty());
    asked(state) || asked(size)
}

/// What the window opens with on this machine's displays: [`restore`] over
/// the displays gpui lists, with gpui's id of the one it chose.
pub(crate) fn here(saved: Option<&Frame>, cx: &App) -> (WindowBounds, Option<DisplayId>) {
    let primary = cx.primary_display().map(|display| display.id());
    let mut displays = cx.displays();
    // The primary leads, as `restore` reads them. Where the system names
    // none (Wayland) they stand as it lists them.
    displays.sort_by_key(|display| Some(display.id()) != primary);
    let screens: Vec<Screen> = displays
        .iter()
        .map(|display| {
            Screen::of(
                uuid_of(display.as_ref()),
                display.bounds(),
                display.visible_bounds(),
                TELLS_VISIBLE,
                FRAMED,
            )
        })
        .collect();
    // On Linux the desktop places the window. Wayland gives an app no say
    // over where it stands, and does not tell it where it does: the origin
    // gpui holds for it is the one asked for here. Under X11 gpui asks the
    // window manager for no place, and hears the one it gave. Nothing is
    // decided apart for either. The frame is kept and asked for as on every
    // system, and of it the size alone comes back.
    let at = restore(saved, &screens);
    let display = at
        .display
        .and_then(|place| displays.get(place))
        .map(|display| display.id());
    (at.bounds, display)
}

/// The uuid the system gives a display, if it gives one.
fn uuid_of(display: &dyn PlatformDisplay) -> Option<String> {
    display.uuid().ok().map(|uuid| uuid.to_string())
}

/// The window's frame as it stands now, for the settings to keep, `last`
/// being the one it was last known to stand in ([`filling`],
/// [`unshown`]). A Linux window's own decorations are left out of it, as
/// they are of the bounds gpui opens a window with. None while it is on no
/// display: of a Mac's window that lies on none, as a hidden one may once
/// its display is unplugged, gpui tells bounds that stand in for its own,
/// and Wayland says which of several outputs a new window is on only once
/// it shows there.
fn standing(window: &Window, cx: &App, last: Option<&Frame>) -> Option<Frame> {
    let display = window.display(cx)?;
    let now = frame(window.inner_window_bounds(), uuid_of(display.as_ref()))?;
    let now = filling(
        now,
        window.is_fullscreen(),
        last,
        tells_return(cx.compositor_name()),
    );
    Some(unshown(now, last, window.is_visible()))
}

/// The state a launch asks the system for, from the frame the settings
/// keep (`saved`): maximized or full screen, and none where the window opens
/// as a plain one, since it is that from the start.
pub(super) fn asked(saved: Option<&Frame>) -> Option<FrameState> {
    saved
        .filter(|frame| frame.stands())
        .map(|frame| frame.state)
        .filter(|state| *state != FrameState::Windowed)
}

/// What the window holds to keep its frame by.
pub(super) struct Keeper {
    /// The frame as it last stood, as far as the keeper knows: the one the
    /// window opened in, then each one it settled in. gpui tells of the
    /// bounds when the window comes to the front as well, so a change that
    /// leaves the window in this frame writes nothing. Under X11 it is also
    /// the frame a window that fills its display goes back to ([`filling`]),
    /// and on every system what a window that does not show is read against
    /// ([`unshown`]).
    stood: Option<Frame>,
    /// The state the launch asked the system for ([`asked`]), until the
    /// window is in it.
    pub(super) asked: Option<FrameState>,
    /// Whether the window has settled in a frame since it opened. True from
    /// the start where it stands at once as it was opened
    /// ([`STANDS_AT_ONCE`]); elsewhere the first frame it settles in is
    /// taken for the desktop's, whether or not the person had a hand in it.
    settled: bool,
    /// The wait since the last change, none where no change waits to be
    /// kept. The next change takes its place, and a wait that is dropped
    /// never ends.
    pause: Option<Task<()>>,
}

impl Keeper {
    /// The keeper of a window as it opens, on a system where it stands at
    /// once as it was opened or on one where it does not (`settled`).
    pub(super) fn opened(window: &Window, cx: &App, settled: bool) -> Keeper {
        Keeper {
            stood: standing(window, cx, None),
            asked: None,
            settled,
            pause: None,
        }
    }

    /// Notes whether the window, read as `now`, has come into the state the
    /// launch asked for, which stands from then on as the frame it opened
    /// in. gpui opens every window as a plain one and asks the system for
    /// the state after it, which takes its time over it.
    fn arrives(&mut self, now: &Frame) {
        if self.asked == Some(now.state) {
            self.asked = None;
            self.stood = Some(now.clone());
        }
    }

    /// Takes in the frame the window has settled in (`now`), and answers
    /// whether it is one to keep: another than the last one known, because
    /// the window was moved, resized, or brought into or out of a state it
    /// fills its display in. What the launch itself made of the window is
    /// none of that, and the settings stay as they were: its coming into
    /// the state they had it open in, and, where a desktop places and sizes
    /// a new window, the first frame it settles in.
    fn takes(&mut self, now: &Frame) -> bool {
        self.arrives(now);
        let settled = std::mem::replace(&mut self.settled, true);
        let last = self.stood.replace(now.clone());
        let moved = settled && last.is_some_and(|last| last != *now);
        if moved {
            // A state the window comes into after that is the person's
            // doing, whichever it is.
            self.asked = None;
        }
        moved
    }
}

impl Footplate {
    /// gpui says the bounds of `window`, which is this one, changed: it was
    /// moved or resized, by one step of a drag perhaps, or it only came to
    /// the front. The frame is kept once the window has stood for [`PAUSE`]
    /// after the last such word, so that a drag writes the settings once.
    /// Nothing where the door is shut (`Means::place`).
    pub(super) fn frame_moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.means.place {
            return;
        }
        // The state the launch asked for is noted as it comes: one that is
        // left again before the pause is over is seen to be left.
        if self.placed.asked.is_some()
            && let Some(now) = standing(window, cx, self.placed.stood.as_ref())
        {
            self.placed.arrives(&now);
        }
        self.placed.pause = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update(cx, |this, cx| this.keep_frame(cx));
        }));
    }

    /// Keeps the window's frame as it stands now, where gpui has told of a
    /// change since it was last read. The frame is read here, and not when
    /// gpui told of the change: a Mac's window on its way into full screen
    /// tells of frames it only passes through. Quitting asks this too, so
    /// that a window moved a moment before is not left where it was.
    pub(super) fn keep_frame(&mut self, cx: &mut Context<Self>) {
        if self.placed.pause.is_none() {
            return;
        }
        let last = self.placed.stood.clone();
        // No window to read once it has closed.
        let Ok(now) = self
            .handle
            .update(cx, |_, window, cx| standing(window, cx, last.as_ref()))
        else {
            return;
        };
        self.keep(now, cx);
    }

    /// Keeps the frame of `window`, which is this one, for a caller that
    /// has it at hand: the close button's, since a window that closes is
    /// gone before quitting asks.
    pub(super) fn keep_frame_of(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.placed.pause.is_none() {
            return;
        }
        let now = standing(window, cx, self.placed.stood.as_ref());
        self.keep(now, cx);
    }

    /// Keeps `now` where it is a frame and one to keep ([`Keeper::takes`]),
    /// through the settings' own door: whatever else the settings hold is
    /// written with it as it stands, and what keeps them from being kept is
    /// said where it is for any setting.
    fn keep(&mut self, now: Option<Frame>, cx: &mut Context<Self>) {
        self.placed.pause = None;
        let Some(now) = now else {
            return;
        };
        if !self.placed.takes(&now) {
            return;
        }
        self.set(
            Settings {
                window: Some(now),
                ..self.settings.clone()
            },
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A display a Mac or Windows tells of: its uuid, its bounds, and what
    /// of them is free.
    fn told(uuid: &str, bounds: Bounds<Pixels>, free: Bounds<Pixels>) -> Screen {
        Screen::of(Some(uuid.to_string()), bounds, free, true, false)
    }

    /// A display Linux tells of: its uuid if it has one, and its bounds.
    fn untold(uuid: Option<&str>, bounds: Bounds<Pixels>) -> Screen {
        Screen::of(uuid.map(str::to_string), bounds, bounds, false, false)
    }

    /// A 13 inch MacBook's display at its default, with the menu bar's 25
    /// taken off the top.
    fn laptop() -> Screen {
        told(
            "laptop",
            rect(0., 0., 1470., 956.),
            rect(0., 25., 1470., 931.),
        )
    }

    fn windowed(x: f32, y: f32, width: f32, height: f32, uuid: &str) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
            uuid: uuid.to_string(),
            state: FrameState::Windowed,
        }
    }

    /// What `at` leaves of `room` at its left, right, top and bottom.
    fn around(room: Bounds<Pixels>, at: Bounds<Pixels>) -> [f32; 4] {
        let (left, top, room_w, room_h) = sides(room);
        let (x, y, width, height) = sides(at);
        [
            x - left,
            left + room_w - (x + width),
            y - top,
            top + room_h - (y + height),
        ]
    }

    /// Whether `at` lies inside `room`.
    fn inside(room: Bounds<Pixels>, at: Bounds<Pixels>) -> bool {
        around(room, at).iter().all(|gap| *gap >= 0.)
    }

    #[test]
    fn a_first_launch_opens_at_its_full_size_where_the_display_has_the_room() {
        // A large display, the menu bar's 25 off its top.
        let visible = rect(0., 25., 2560., 1415.);
        let at = opening(visible);
        assert_eq!(at.size, size(px(OPEN_W), px(OPEN_H)));
        // Centred across, a third of the free height above and two thirds
        // below.
        let [left, right, above, below] = around(visible, at);
        assert_eq!(left, ((2560. - OPEN_W) / 2.).floor());
        assert!((left - right).abs() <= 1., "{left} {right}");
        assert_eq!(above, ((1415. - OPEN_H) / 3.).floor());
        assert!((below - 2. * above).abs() <= 2., "{above} {below}");
        // Under the menu bar, never behind it.
        assert_eq!(f32::from(at.origin.y), 25. + above);
    }

    #[test]
    fn a_first_launch_fits_a_13_inch_laptop_and_a_1280_by_800_display() {
        // 1470 by 956: the size where it fits, else what the display has
        // less the margins, and the margins are kept at least.
        let visible = rect(0., 0., 1470., 956.);
        let at = opening(visible);
        assert_eq!(
            at.size,
            size(
                px(OPEN_W.min(1470. - 2. * OPEN_MARGIN)),
                px(OPEN_H.min(956. - 2. * OPEN_MARGIN))
            )
        );
        let [left, right, above, below] = around(visible, at);
        assert!(left >= OPEN_MARGIN && right >= OPEN_MARGIN, "{at:?}");
        assert!(
            above * 3. >= OPEN_MARGIN * 2. - 3. && below >= OPEN_MARGIN,
            "{at:?}"
        );
        assert!((left - right).abs() <= 1., "{at:?}");
        assert_eq!(above, ((956. - f32::from(at.size.height)) / 3.).floor());

        // 1280 by 800: shorter than the size asks, so the height is the
        // display's less a margin above and below, shared a third above.
        let visible = rect(0., 0., 1280., 800.);
        let at = opening(visible);
        assert_eq!(
            at.size,
            size(
                px(OPEN_W.min(1280. - 2. * OPEN_MARGIN)),
                px(OPEN_H.min(800. - 2. * OPEN_MARGIN))
            )
        );
        assert!(inside(visible, at), "{at:?}");
        let [left, right, above, below] = around(visible, at);
        assert!((left - right).abs() <= 1., "{at:?}");
        assert_eq!(above, ((800. - f32::from(at.size.height)) / 3.).floor());
        assert!(below >= above, "{at:?}");
    }

    #[test]
    fn a_first_launch_is_never_under_the_floor() {
        // A display with less than the floor: the floor, from the top left
        // of what it has free.
        let visible = rect(40., 30., 600., 400.);
        assert_eq!(opening(visible), rect(40., 30., WINDOW_MIN, WINDOW_MIN_H));
        // One that has the floor and no more than the margins beside it.
        let visible = rect(0., 0., WINDOW_MIN + OPEN_MARGIN, WINDOW_MIN_H + OPEN_MARGIN);
        let at = opening(visible);
        assert_eq!(at.size, size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
        assert!(inside(visible, at), "{at:?}");
        // Whatever the display, the window has its floor.
        for (width, height) in [(1., 1.), (800., 300.), (500., 2000.), (5120., 2880.)] {
            let at = opening(rect(0., 0., width, height));
            assert!(
                f32::from(at.size.width) >= WINDOW_MIN && f32::from(at.size.height) >= WINDOW_MIN_H,
                "{width} by {height}: {at:?}"
            );
        }
    }

    #[test]
    fn a_first_launch_stands_in_the_display_it_is_given() {
        // A display left of the main one and under a bar: the window is
        // in it, by its own origin.
        let visible = rect(-1920., 40., 1920., 1040.);
        let at = opening(visible);
        assert!(inside(visible, at), "{at:?}");
        let [left, right, ..] = around(visible, at);
        assert!((left - right).abs() <= 1., "{at:?}");
    }

    #[test]
    fn where_the_system_tells_nothing_free_a_fixed_allowance_stands_in() {
        let bounds = rect(0., 0., 1920., 1080.);
        // A Mac and Windows tell: what they tell stands.
        let free = rect(0., 25., 1920., 975.);
        assert_eq!(visible(bounds, free, true), free);
        // Linux answers the display whole: the allowance comes off every
        // edge.
        assert_eq!(
            visible(bounds, bounds, false),
            rect(PANELS, PANELS, 1920. - 2. * PANELS, 1080. - 2. * PANELS)
        );
        // By the display's own origin.
        assert_eq!(
            visible(rect(1920., -200., 1280., 1024.), bounds, false),
            rect(
                1920. + PANELS,
                -200. + PANELS,
                1280. - 2. * PANELS,
                1024. - 2. * PANELS
            )
        );
        // A display too small for it keeps its middle, and no side is
        // less than nothing.
        assert_eq!(
            visible(rect(0., 0., 60., 40.), bounds, false),
            rect(30., 20., 0., 0.)
        );
        // The display a rule reads carries which of the two it is.
        let mac = Screen::of(Some("a".into()), bounds, free, true, false);
        assert_eq!((mac.visible, mac.told), (free, true));
        let linux = Screen::of(Some("a".into()), bounds, bounds, false, false);
        assert_eq!(
            (linux.visible, linux.told),
            (visible(bounds, bounds, false), false)
        );
    }

    #[test]
    fn nothing_kept_opens_as_a_first_launch_on_the_primary_display() {
        let external = told(
            "external",
            rect(0., 0., 2560., 1440.),
            rect(0., 25., 2560., 1415.),
        );
        // The primary is the first of the list.
        assert_eq!(
            restore(None, &[laptop(), external.clone()]),
            Restored {
                bounds: WindowBounds::Windowed(opening(laptop().visible)),
                display: Some(0),
            }
        );
        assert_eq!(
            restore(None, &[external.clone(), laptop()]),
            Restored {
                bounds: WindowBounds::Windowed(opening(external.visible)),
                display: Some(0),
            }
        );
        // Linux: in the stand-in for what is free.
        let linux = untold(None, rect(0., 0., 1920., 1080.));
        assert_eq!(
            restore(None, std::slice::from_ref(&linux)).bounds,
            WindowBounds::Windowed(opening(linux.visible))
        );
        // No display known: the opening size, for the system to place.
        let at = restore(None, &[]);
        assert_eq!(at.display, None);
        assert_eq!(
            at.bounds,
            WindowBounds::Windowed(rect(
                0.,
                0.,
                OPEN_W.max(WINDOW_MIN),
                OPEN_H.max(WINDOW_MIN_H)
            ))
        );
        // A kept value that is no frame is nothing kept.
        let broken = windowed(f32::NAN, 0., 900., 700., "laptop");
        assert_eq!(
            restore(Some(&broken), &[laptop()]),
            restore(None, &[laptop()])
        );
    }

    #[test]
    fn a_kept_frame_comes_back_on_its_display_as_it_was_left() {
        let external = told(
            "external",
            rect(0., 0., 2560., 1440.),
            rect(0., 25., 2560., 1415.),
        );
        // On a Mac each display has its own origin, so a frame says where
        // it stood only with its display: found by its uuid, wherever the
        // display is in the list.
        let frame = windowed(1300., 200., 1200., 800., "external");
        for (displays, place) in [
            (vec![laptop(), external.clone()], 1),
            (vec![external.clone(), laptop()], 0),
        ] {
            assert_eq!(
                restore(Some(&frame), &displays),
                Restored {
                    bounds: WindowBounds::Windowed(rect(1300., 200., 1200., 800.)),
                    display: Some(place),
                }
            );
        }
    }

    #[test]
    fn a_frame_whose_display_is_gone_opens_on_one_that_is_there() {
        // Kept on an external display, which is unplugged: it opens on the
        // laptop's, moved inside what that has free, at its own size.
        let frame = windowed(1300., 200., 1200., 800., "external");
        assert_eq!(
            restore(Some(&frame), &[laptop()]),
            Restored {
                bounds: WindowBounds::Windowed(rect(270., 156., 1200., 800.)),
                display: Some(0),
            }
        );
        // On Windows the displays share one desktop: of those that are
        // left, the one the frame overlaps most has it.
        let main = told(
            "main",
            rect(0., 0., 1920., 1080.),
            rect(0., 0., 1920., 1040.),
        );
        let right = told(
            "right",
            rect(1920., 0., 1920., 1080.),
            rect(1920., 0., 1920., 1040.),
        );
        let mostly_right = windowed(1700., 100., 1000., 700., "gone");
        assert_eq!(
            restore(Some(&mostly_right), &[main.clone(), right.clone()]),
            Restored {
                bounds: WindowBounds::Windowed(rect(1920., 100., 1000., 700.)),
                display: Some(1),
            }
        );
        // Shared alike, the earlier has it: the primary.
        let astride = windowed(1420., 100., 1000., 700., "gone");
        assert_eq!(
            restore(Some(&astride), &[main.clone(), right.clone()]).display,
            Some(0)
        );
        // Overlapping none of them, the primary has it, inside what it
        // has free.
        let far = windowed(9000., 5000., 1000., 700., "gone");
        assert_eq!(
            restore(Some(&far), &[main.clone(), right.clone()]),
            Restored {
                bounds: WindowBounds::Windowed(rect(920., 340., 1000., 700.)),
                display: Some(0),
            }
        );
        // A frame kept with no uuid is looked for by where it stood.
        let unnamed = windowed(2000., 100., 1000., 700., "");
        assert_eq!(restore(Some(&unnamed), &[main, right]).display, Some(1));
    }

    #[test]
    fn a_frame_hanging_off_an_edge_is_moved_inside_and_not_shrunk() {
        // Off the right edge: moved left by what hung off, as tall and as
        // wide as it was, and no lower or higher.
        let frame = windowed(900., 100., 1000., 700., "laptop");
        assert_eq!(
            restore(Some(&frame), &[laptop()]).bounds,
            WindowBounds::Windowed(rect(470., 100., 1000., 700.))
        );
        // Off the foot, off the left, and under the menu bar.
        for (x, y, to_x, to_y) in [
            (100., 500., 100., 256.),
            (-300., 100., 0., 100.),
            (100., 0., 100., 25.),
            (-300., -80., 0., 25.),
        ] {
            let frame = windowed(x, y, 1000., 700., "laptop");
            assert_eq!(
                restore(Some(&frame), &[laptop()]).bounds,
                WindowBounds::Windowed(rect(to_x, to_y, 1000., 700.)),
                "{x} {y}"
            );
        }
        // One that lies inside stays where it is.
        let frame = windowed(200., 120., 1000., 700., "laptop");
        assert_eq!(
            restore(Some(&frame), &[laptop()]).bounds,
            WindowBounds::Windowed(rect(200., 120., 1000., 700.))
        );
    }

    #[test]
    fn a_frame_is_never_larger_than_its_display_has_free_nor_under_the_floor() {
        // Larger than the display: what the display has free, whole.
        let frame = windowed(-50., 0., 3000., 2000., "laptop");
        assert_eq!(
            restore(Some(&frame), &[laptop()]).bounds,
            WindowBounds::Windowed(laptop().visible)
        );
        // Wider only: as wide as is free, as tall as it was.
        let frame = windowed(10., 100., 2000., 600., "laptop");
        assert_eq!(
            restore(Some(&frame), &[laptop()]).bounds,
            WindowBounds::Windowed(rect(0., 100., 1470., 600.))
        );
        // Under the floor (a file edited by hand, or an older floor): the
        // floor.
        let frame = windowed(100., 100., 300., 200., "laptop");
        assert_eq!(
            restore(Some(&frame), &[laptop()]).bounds,
            WindowBounds::Windowed(rect(100., 100., WINDOW_MIN, WINDOW_MIN_H))
        );
        // A display with less than the floor: the floor all the same, from
        // its top left corner.
        let small = told("small", rect(0., 0., 600., 400.), rect(0., 20., 600., 380.));
        let frame = windowed(50., 50., 900., 700., "small");
        assert_eq!(
            restore(Some(&frame), &[small]).bounds,
            WindowBounds::Windowed(rect(0., 20., WINDOW_MIN, WINDOW_MIN_H))
        );
    }

    #[test]
    fn a_frame_under_the_floor_is_raised_to_it_before_it_is_placed() {
        // In the far corner of what is free, a frame smaller than the
        // floor lies inside; at the floor it would hang off by what it
        // gained. It is placed as it opens, so it lies inside whole.
        let corner = rect(
            1470. - WINDOW_MIN,
            956. - WINDOW_MIN_H,
            WINDOW_MIN,
            WINDOW_MIN_H,
        );
        // On its own display, and on another of a system that tells what
        // is free or does not.
        for (uuid, display) in [
            ("laptop", laptop()),
            ("gone", laptop()),
            ("gone", untold(Some("output"), rect(0., 0., 1470., 956.))),
        ] {
            let frame = windowed(1170., 756., 300., 200., uuid);
            for state in [
                FrameState::Windowed,
                FrameState::Maximized,
                FrameState::Fullscreen,
            ] {
                let frame = Frame {
                    state,
                    ..frame.clone()
                };
                let at = restore(Some(&frame), std::slice::from_ref(&display)).bounds;
                assert_eq!(at.get_bounds(), corner, "{uuid} {at:?}");
            }
        }
    }

    #[test]
    fn a_title_bar_outside_the_bounds_stays_on_the_display() {
        // What the window takes of the display where the system frames it
        // outside `at`, as Windows does at 100 %: gpui puts 19 of what the
        // frame takes above the bounds and 20 below, the last 7 of them a
        // border that is not seen.
        let taken = |at: Bounds<Pixels>| {
            let (x, y, width, height) = sides(at);
            rect(x, y - 19., width, height + 19. + 13.)
        };
        // A 1080p display with the taskbar at its foot, at 100 % and at
        // 125 %, one with the bar at its top, and one left of the main one.
        for (whole, free) in [
            (rect(0., 0., 1920., 1080.), rect(0., 0., 1920., 1032.)),
            (rect(0., 0., 1536., 864.), rect(0., 0., 1536., 816.)),
            (rect(0., 0., 1920., 1080.), rect(0., 48., 1920., 1032.)),
            (
                rect(-1920., 40., 1920., 1080.),
                rect(-1920., 40., 1920., 1032.),
            ),
        ] {
            let framed = Screen::of(Some("main".into()), whole, free, true, true);
            // A first launch.
            assert!(inside(free, taken(opening(framed.visible))), "{free:?}");
            // A frame left at the very top, off every edge, larger than the
            // display, and maximized over such a one.
            for (x, y, width, height) in [
                (100., 0., 1000., 600.),
                (-400., -200., 1000., 600.),
                (1800., 900., 1000., 600.),
                (0., 0., 3000., 2000.),
            ] {
                for state in [FrameState::Windowed, FrameState::Maximized] {
                    let frame = Frame {
                        state,
                        ..windowed(x, y, width, height, "main")
                    };
                    let at = restore(Some(&frame), std::slice::from_ref(&framed)).bounds;
                    assert!(inside(free, taken(at.get_bounds())), "{free:?} {at:?}");
                }
            }
            // One the person left filling the display from its top to the
            // taskbar comes back to the pixel.
            let (left, top, width, height) = sides(free);
            let full = rect(left, top + 19., width, height - 19. - 13.);
            let frame = frame(WindowBounds::Windowed(full), Some("main".into())).unwrap();
            assert_eq!(
                restore(Some(&frame), std::slice::from_ref(&framed)).bounds,
                WindowBounds::Windowed(full)
            );
            // A Mac, whose windows are their bounds, and Linux, whose
            // desktop sees to its own title bar: all that is free.
            let bare = Screen::of(Some("main".into()), whole, free, true, false);
            assert_eq!(bare.visible, free);
            let linux = Screen::of(Some("main".into()), whole, whole, false, false);
            assert_eq!(linux.visible, visible(whole, whole, false));
            // The display itself is as large as it was.
            assert_eq!((framed.bounds, framed.told), (whole, true));
        }
    }

    #[test]
    fn a_window_left_maximized_or_in_full_screen_comes_back_so() {
        let kept = rect(200., 120., 1000., 700.);
        let maximized = Frame {
            state: FrameState::Maximized,
            ..windowed(200., 120., 1000., 700., "laptop")
        };
        // The kept frame is the one it returns to.
        assert_eq!(
            restore(Some(&maximized), &[laptop()]),
            Restored {
                bounds: WindowBounds::Maximized(kept),
                display: Some(0),
            }
        );
        let fullscreen = Frame {
            state: FrameState::Fullscreen,
            ..maximized.clone()
        };
        assert_eq!(
            restore(Some(&fullscreen), &[laptop()]),
            Restored {
                bounds: WindowBounds::Fullscreen(kept),
                display: Some(0),
            }
        );
        // That frame is held to the display as a window's is: one kept on
        // a display that is gone is brought inside the one it opens on.
        let elsewhere = Frame {
            state: FrameState::Fullscreen,
            ..windowed(1300., 200., 1200., 800., "external")
        };
        assert_eq!(
            restore(Some(&elsewhere), &[laptop()]).bounds,
            WindowBounds::Fullscreen(rect(270., 156., 1200., 800.))
        );
    }

    #[test]
    fn on_linux_a_frame_is_not_held_to_a_guess_of_what_is_free() {
        // Wayland names its displays, and a frame found on its own comes
        // back as it was left: tiled against the display's edges, where
        // the stand-in for what is free would shrink it at every launch,
        // or larger than gpui tells the display to be, as under a
        // fractional scale.
        let output = untold(Some("output"), rect(0., 0., 1280., 720.));
        for (x, y, width, height) in [
            (0., 32., 640., 688.),
            (0., 0., 1500., 900.),
            (700., 400., 1000., 700.),
        ] {
            let frame = windowed(x, y, width, height, "output");
            assert_eq!(
                restore(Some(&frame), std::slice::from_ref(&output)),
                Restored {
                    bounds: WindowBounds::Windowed(rect(x, y, width, height)),
                    display: Some(0),
                },
                "{x} {y} {width} {height}"
            );
        }
        // Held to the floor all the same.
        let frame = windowed(10., 10., 300., 200., "output");
        assert_eq!(
            restore(Some(&frame), std::slice::from_ref(&output)).bounds,
            WindowBounds::Windowed(rect(10., 10., WINDOW_MIN, WINDOW_MIN_H))
        );
        // On another display (its own is gone) it is held inside that
        // display whole, not inside the guess.
        let frame = windowed(0., 0., 2400., 1300., "gone");
        assert_eq!(
            restore(Some(&frame), std::slice::from_ref(&output)).bounds,
            WindowBounds::Windowed(rect(0., 0., 1280., 720.))
        );
        let frame = windowed(900., 32., 640., 688., "gone");
        assert_eq!(
            restore(Some(&frame), std::slice::from_ref(&output)).bounds,
            WindowBounds::Windowed(rect(640., 32., 640., 688.))
        );
        // X11 names no display (its one uuid is the nil one, kept as
        // none), so its frames are always held inside the screen whole.
        let screen = untold(
            Some("00000000-0000-0000-0000-000000000000"),
            rect(0., 0., 1920., 1080.),
        );
        assert_eq!(screen.uuid, "");
        let frame = windowed(0., 32., 960., 1048., "");
        assert_eq!(
            restore(Some(&frame), std::slice::from_ref(&screen)).bounds,
            WindowBounds::Windowed(rect(0., 32., 960., 1048.))
        );
        let frame = windowed(1500., 32., 2400., 1300., "");
        assert_eq!(
            restore(Some(&frame), std::slice::from_ref(&screen)).bounds,
            WindowBounds::Windowed(rect(0., 0., 1920., 1080.))
        );
    }

    #[test]
    fn with_no_display_known_a_kept_frame_opens_as_it_was_left() {
        let frame = Frame {
            state: FrameState::Maximized,
            ..windowed(300., 200., 1000., 700., "laptop")
        };
        assert_eq!(
            restore(Some(&frame), &[]),
            Restored {
                bounds: WindowBounds::Maximized(rect(300., 200., 1000., 700.)),
                display: None,
            }
        );
        // At the floor at least.
        let frame = windowed(300., 200., 100., 100., "laptop");
        assert_eq!(
            restore(Some(&frame), &[]).bounds,
            WindowBounds::Windowed(rect(300., 200., WINDOW_MIN, WINDOW_MIN_H))
        );
    }

    #[test]
    fn a_display_s_uuid_is_kept_unless_it_names_none() {
        assert_eq!(
            named(Some("37d8832a-2d66-02ca-b9f7-8f30a301b230".into())),
            "37d8832a-2d66-02ca-b9f7-8f30a301b230"
        );
        // X11's, for its whole screen.
        assert_eq!(
            named(Some("00000000-0000-0000-0000-000000000000".into())),
            ""
        );
        // Wayland's where the output has no name.
        assert_eq!(named(None), "");
        assert_eq!(named(Some(String::new())), "");
    }

    #[test]
    fn what_is_kept_of_a_window_is_its_frame_its_display_and_its_state() {
        let bounds = rect(135., 77., 1200., 800.);
        for (stands, state) in [
            (WindowBounds::Windowed(bounds), FrameState::Windowed),
            (WindowBounds::Maximized(bounds), FrameState::Maximized),
            (WindowBounds::Fullscreen(bounds), FrameState::Fullscreen),
        ] {
            let kept = frame(stands, Some("laptop".into())).unwrap();
            assert_eq!(
                kept,
                Frame {
                    state,
                    ..windowed(135., 77., 1200., 800., "laptop")
                }
            );
            // And it opens the window as it stood.
            assert_eq!(
                restore(Some(&kept), &[laptop()]),
                Restored {
                    bounds: stands,
                    display: Some(0),
                }
            );
        }
        // No uuid from the system: kept as none.
        assert_eq!(
            frame(WindowBounds::Windowed(bounds), None).unwrap().uuid,
            ""
        );
        // What no window stands in is not kept.
        assert_eq!(
            frame(WindowBounds::Windowed(rect(0., 0., 0., 0.)), None),
            None
        );
        assert_eq!(
            frame(WindowBounds::Windowed(rect(f32::NAN, 0., 900., 700.)), None),
            None
        );
    }

    #[test]
    fn where_the_system_tells_no_frame_to_go_back_to_the_last_one_known_stands() {
        let before = windowed(200., 120., 1000., 700., "");
        // As X11 reads a maximized window: maximized, in the frame it fills.
        let fills = Frame {
            state: FrameState::Maximized,
            ..windowed(0., 32., 1920., 1048., "")
        };
        // A system that tells the frame it goes back to: what it says is
        // kept, whatever was known before.
        for fullscreen in [false, true] {
            assert_eq!(
                filling(fills.clone(), fullscreen, Some(&before), true),
                fills
            );
            assert_eq!(
                filling(before.clone(), fullscreen, Some(&fills), true),
                before
            );
        }
        // X11: maximized over the frame it had as a window.
        assert_eq!(
            filling(fills.clone(), false, Some(&before), false),
            Frame {
                state: FrameState::Maximized,
                ..before.clone()
            }
        );
        // Full screen, of which its bounds say nothing: gpui's word for
        // the window says it, and the frame is the one from before.
        let screen = windowed(0., 0., 1920., 1080., "");
        let full = Frame {
            state: FrameState::Fullscreen,
            ..before.clone()
        };
        assert_eq!(filling(screen.clone(), true, Some(&before), false), full);
        // And from maximized into full screen, the frame from before still.
        let maximized = Frame {
            state: FrameState::Maximized,
            ..before.clone()
        };
        assert_eq!(filling(fills.clone(), true, Some(&maximized), false), full);
        // It still fills its display, as the frame known says: nothing new.
        assert_eq!(
            filling(fills.clone(), false, Some(&maximized), false),
            maximized
        );
        // A window is kept as it stands, and so the frame it comes back to
        // when it fills its display no longer.
        let after = windowed(240., 150., 1100., 760., "");
        assert_eq!(filling(after.clone(), false, Some(&full), false), after);
        // Nothing known before: what the system reads, in the state it is.
        assert_eq!(filling(fills.clone(), false, None, false), fills);
        assert_eq!(
            filling(screen.clone(), true, None, false),
            Frame {
                state: FrameState::Fullscreen,
                ..screen
            }
        );
        // The display is the one the window stands on now.
        let named = Frame {
            uuid: "output".to_string(),
            ..fills
        };
        assert_eq!(filling(named, false, Some(&before), false).uuid, "output");
    }

    #[test]
    fn a_minimized_window_that_filled_its_display_stands_as_it_was_last_known() {
        let maximized = Frame {
            state: FrameState::Maximized,
            ..windowed(200., 120., 1000., 700., "main")
        };
        // As Windows reads it once it is minimized: a window, in the frame
        // it would go back to. It does not show, so it stands maximized.
        let read = windowed(200., 120., 1000., 700., "main");
        assert_eq!(unshown(read.clone(), Some(&maximized), false), maximized);
        // As X11 reads it: a window in the frame it fills.
        let fills = windowed(0., 32., 1920., 1048., "");
        assert_eq!(unshown(fills, Some(&maximized), false), maximized);
        // And so one left in full screen.
        let full = Frame {
            state: FrameState::Fullscreen,
            ..maximized.clone()
        };
        assert_eq!(unshown(read.clone(), Some(&full), false), full);
        // While it shows, what is read stands: it was taken out of the
        // state it filled its display in.
        assert_eq!(unshown(read.clone(), Some(&maximized), true), read);
        // A window that was a window is read as ever, shown or not, and so
        // is one that fills its display now.
        let before = windowed(240., 150., 1100., 760., "main");
        for shows in [true, false] {
            assert_eq!(unshown(read.clone(), Some(&before), shows), read);
            assert_eq!(unshown(read.clone(), None, shows), read);
            assert_eq!(unshown(maximized.clone(), Some(&before), shows), maximized);
            assert_eq!(unshown(full.clone(), Some(&maximized), shows), full);
        }
    }

    /// The keeper of a window that opened in `stood`, with a state the
    /// launch asked for or none, on a system where a window stands at once
    /// as it was opened (`settled`) or on one where it does not.
    fn keeper(stood: &Frame, asked: Option<FrameState>, settled: bool) -> Keeper {
        Keeper {
            stood: Some(stood.clone()),
            asked,
            settled,
            pause: None,
        }
    }

    #[test]
    fn a_launch_into_a_state_that_was_kept_is_no_change() {
        let plain = windowed(200., 120., 1000., 700., "main");
        // Held inside another display than it was kept on, say.
        let elsewhere = windowed(0., 25., 900., 600., "laptop");
        for state in [FrameState::Maximized, FrameState::Fullscreen] {
            for settled in [true, false] {
                for back in [&plain, &elsewhere] {
                    let fills = Frame {
                        state,
                        ..back.clone()
                    };
                    let mut keeper = keeper(&plain, Some(state), settled);
                    // It opens as a plain window and comes to the front,
                    // and into the state after that, whatever it goes back
                    // to from there.
                    assert!(!keeper.takes(&plain));
                    assert!(!keeper.takes(&fills));
                    assert!(!keeper.takes(&fills));
                    // The person leaves the state, and goes back to it.
                    assert!(keeper.takes(back));
                    assert!(keeper.takes(&fills));
                    assert!(!keeper.takes(&fills));
                }
            }
        }
    }

    #[test]
    fn a_state_is_seen_to_be_left_as_soon_as_the_window_was_in_it() {
        let plain = windowed(200., 120., 1000., 700., "main");
        let fills = Frame {
            state: FrameState::Fullscreen,
            ..plain.clone()
        };
        let asked = Some(FrameState::Fullscreen);
        // The window was told to be in it, and is out of it again once it
        // stands still.
        let mut seen = keeper(&plain, asked, true);
        seen.arrives(&plain);
        assert_eq!(seen.asked, asked);
        seen.arrives(&fills);
        assert_eq!(seen.asked, None);
        assert!(seen.takes(&plain));
        // It never was in it yet: the same read is the window as it opened.
        let mut waiting = keeper(&plain, asked, true);
        assert!(!waiting.takes(&plain));
        assert!(!waiting.takes(&fills));
    }

    #[test]
    fn a_window_that_never_came_into_the_state_is_kept_as_it_is_moved() {
        // A desktop that gives no window the state: what the person does is
        // kept, and that state too when they bring the window into it.
        let plain = windowed(200., 120., 1000., 700., "main");
        let moved = windowed(240., 150., 1100., 760., "main");
        let maximized = Frame {
            state: FrameState::Maximized,
            ..moved.clone()
        };
        let mut keeper = keeper(&plain, Some(FrameState::Maximized), true);
        assert!(!keeper.takes(&plain));
        assert!(keeper.takes(&moved));
        assert!(keeper.takes(&maximized));
    }

    #[test]
    fn the_frame_a_desktop_gives_a_new_window_is_no_change() {
        let opened = windowed(320., 93., 1280., 800., "");
        let placed = windowed(12., 40., 1280., 800., "");
        let moved = windowed(300., 200., 1000., 700., "");
        // Linux: the first frame it settles in is the desktop's, and what
        // comes after it is the person's.
        let mut linux = keeper(&opened, None, false);
        assert!(!linux.takes(&placed));
        assert!(!linux.takes(&placed));
        assert!(linux.takes(&moved));
        assert!(linux.takes(&placed));
        // A Mac and Windows: it stood as it opened, so another frame is the
        // person's from the first.
        let mut mac = keeper(&opened, None, true);
        assert!(!mac.takes(&opened));
        assert!(mac.takes(&placed));
        // One that no frame is known of has not moved out of it.
        for settled in [true, false] {
            let mut unknown = Keeper {
                stood: None,
                ..keeper(&opened, None, settled)
            };
            assert!(!unknown.takes(&placed));
            assert!(unknown.takes(&moved));
        }
    }

    #[test]
    fn a_launch_asks_for_the_state_the_window_was_left_in() {
        let kept = windowed(200., 120., 1000., 700., "main");
        let left = |state| Frame {
            state,
            ..kept.clone()
        };
        assert_eq!(asked(None), None);
        // A plain window is one as it opens.
        assert_eq!(asked(Some(&left(FrameState::Windowed))), None);
        for state in [FrameState::Maximized, FrameState::Fullscreen] {
            assert_eq!(asked(Some(&left(state))), Some(state));
            // What is no frame opens as a first launch does.
            let broken = Frame {
                width: f32::NAN,
                ..left(state)
            };
            assert_eq!(asked(Some(&broken)), None);
        }
    }

    #[test]
    fn x11_alone_tells_no_frame_to_go_back_to() {
        assert!(!tells_return("X11"));
        // Wayland, a Linux with no display, and a Mac or Windows, for
        // which gpui has no name.
        for compositor in ["Wayland", "headless", ""] {
            assert!(tells_return(compositor), "{compositor:?}");
        }
    }

    #[test]
    fn the_area_two_rectangles_share() {
        let one = rect(0., 0., 100., 100.);
        assert_eq!(overlap(one, rect(50., 50., 100., 100.)), 2500.);
        assert_eq!(overlap(one, rect(-20., 10., 50., 50.)), 1500.);
        assert_eq!(overlap(one, one), 10000.);
        // Touching at an edge, and apart: nothing.
        assert_eq!(overlap(one, rect(100., 0., 100., 100.)), 0.);
        assert_eq!(overlap(one, rect(300., 300., 10., 10.)), 0.);
    }

    #[test]
    fn a_run_is_posed_by_a_shot_s_state_or_by_its_size() {
        let set = |value: &str| Some(OsString::from(value));
        assert!(posed_by(set("yardmaster"), None));
        assert!(posed_by(None, set("1200x800")));
        assert!(posed_by(set("yardmaster"), set("624x389")));
        // Neither asked, or asked with nothing: the person's own run.
        assert!(!posed_by(None, None));
        assert!(!posed_by(set(""), set("")));
        assert!(!posed_by(set(""), None));
    }

    #[gpui::test]
    fn the_window_opens_on_the_displays_gpui_lists(cx: &mut gpui::TestAppContext) {
        // gpui's test platform has one display, which is its primary:
        // nothing kept opens there as a first launch does, and the display
        // is named to gpui by its id.
        let (display, screen) = cx.update(|cx| {
            let display = cx.primary_display().unwrap();
            let screen = Screen::of(
                uuid_of(display.as_ref()),
                display.bounds(),
                display.visible_bounds(),
                TELLS_VISIBLE,
                FRAMED,
            );
            (display.id(), screen)
        });
        assert!(!screen.uuid.is_empty());
        assert_eq!(
            cx.update(|cx| here(None, cx)),
            (
                WindowBounds::Windowed(opening(screen.visible)),
                Some(display)
            )
        );
        // A frame kept on it comes back on it.
        let (x, y, ..) = sides(screen.visible);
        let frame = windowed(x + 60., y + 40., 900., 600., &screen.uuid);
        assert_eq!(
            cx.update(|cx| here(Some(&frame), cx)),
            (
                WindowBounds::Windowed(rect(x + 60., y + 40., 900., 600.)),
                Some(display)
            )
        );
    }
}
