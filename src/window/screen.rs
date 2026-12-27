//! One session's screen in the window's main area: what the session's pane
//! shows, drawn like the terminal — monospace, dark, the styling as
//! printed. It is followed as it changes on the yard's screen stream, whose
//! frames [`crate::grid`] keeps, and read every two seconds by
//! `SessionScreen`, parsed by [`crate::ansi`], wherever that stream does not
//! open.

use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, Div, FocusHandle, FontStyle, FontWeight, MouseButton, Rgba, SharedString,
    Stateful, StyledText, Task, TextRun, TextStyle, UnderlineStyle, Window, div, prelude::*, px,
    rems, rgb,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _};

use super::Footplate;
use super::agents::mono_share;
use super::typing::{Naming, Typing, typing_words};
use crate::ansi::{self, Color, Span};
use crate::api;
use crate::grid::Grid;
use crate::model;
use crate::select;
use crate::theme::{Look, Palette, TYPE_TITLE};

/// How long an answered screen stands before it is read again, where it is
/// read and not followed. It counts from the answer and not from the request,
/// so a slow link is never asked twice at once. A stream that was cut, or
/// whose session ended, is asked for again after as long.
pub(crate) const READ_AGAIN: Duration = Duration::from_secs(2);

/// How much later than the best of its stream a line may come before the
/// stream is let go for another: what a slow link holds back is only shown
/// after everything before it, and a new stream begins with the screen as it
/// is now.
const BEHIND: Duration = Duration::from_secs(2);

/// How many frames wait for the window at most. Its reader waits past that,
/// so a window that cannot keep up is behind, as a slow link is.
const FRAMES_WAITING: usize = 64;

/// The head's row, the page head's measure (look.md).
const HEAD: f32 = 52.;

/// What the head says while the pane is followed.
pub(crate) const LIVE: &str = "Watching live. Keys go nowhere";
/// What it says while the pane is read by the call.
pub(crate) const READ: &str = "Read every 2 s";
/// What it says once the screen shown is no longer the pane's now.
pub(crate) const NOT_UPDATING: &str = "Not updating";
/// What it says once the session is over, its last screen left standing.
pub(crate) const ENDED: &str = "Ended";
/// Why a stream that was cut says nothing: under the pointer on
/// [`NOT_UPDATING`].
const CUT: &str = "the yard's stream was cut off";

/// The screen open in the window: the session it shows, what there is of it,
/// how it is asked for, and the focus to give back when it shuts.
pub(crate) struct ScreenOpen {
    pub(crate) session: String,
    pub(crate) shown: Shown,
    pub(crate) back: Option<FocusHandle>,
    /// The newest thing asked of the yard for it, a stream or a read: what
    /// answers an older one is dropped.
    pub(super) request: u64,
    /// The text `shown` was parsed from, where it was read: the same again
    /// changes nothing.
    text: Option<String>,
    pub(super) standing: Standing,
    ask: Ask,
    /// A stream was asked for and has not answered.
    asking: bool,
    /// The stream followed, while one is.
    live: Option<Live>,
    /// The screen as the streams' frames left it.
    grid: Grid,
    /// The wait until it is asked for again, which ends with this. None while
    /// an answer or a frame is waited for, and none where nothing is asked
    /// any more. A wait that ended with the window out of view stays here
    /// until it is in view again.
    next: Option<Task<()>>,
    /// What this one screen is known by to what comes back to it later: one
    /// opened or refreshed since is another.
    pub(super) same: Rc<()>,
    /// The program in front in the pane, by the stream's last word of it.
    pub(super) program: Option<String>,
    /// The keys are the pane's, while they are.
    pub(super) typing: Option<Typing>,
    /// The name is asked for, or the system's unlock, before they are.
    pub(super) naming: Option<Naming>,
    pub(super) unlocking: bool,
    /// Keys are with the yard, from typing that may have ended since: no more
    /// are sent until it answers.
    pub(super) type_out: bool,
    /// The last call's start, even if typing was stopped while it was out.
    /// The next call starts at least 100 ms after it.
    pub(super) type_started: Option<Instant>,
    /// What the head says of typing that was stopped or not begun.
    pub(super) said: Option<String>,
}

impl ScreenOpen {
    /// The session's screen, not asked for yet.
    pub(super) fn new(session: String, back: Option<FocusHandle>) -> ScreenOpen {
        ScreenOpen {
            session,
            shown: Shown::Asked,
            back,
            request: 0,
            text: None,
            standing: Standing::Unsaid,
            ask: Ask::Stream,
            asking: false,
            live: None,
            grid: Grid::default(),
            next: None,
            same: Rc::default(),
            program: None,
            typing: None,
            naming: None,
            unlocking: false,
            type_out: false,
            type_started: None,
            said: None,
        }
    }

    pub(super) fn is(&self, same: &Rc<()>) -> bool {
        Rc::ptr_eq(&self.same, same)
    }

    /// The program keys may go to now: the one the stream names, while the
    /// screen is followed.
    pub(super) fn typeable(&self) -> Option<&str> {
        (self.live.is_some() && self.standing == Standing::Live)
            .then_some(self.program.as_deref())
            .flatten()
    }

    /// Whether this answer is to the newest thing asked of this open screen.
    fn takes(&self, session: &str, request: u64) -> bool {
        self.session == session && self.request == request
    }
}

/// How the open screen is asked for next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    /// The stream, as the person opens the screen or presses Refresh. Where
    /// it does not open, whatever the answer, the pane is read.
    Stream,
    /// The stream again, after one that was followed was cut, went quiet or
    /// fell behind. A yard that is not reached is asked again, and one that
    /// refuses it has the pane read.
    Again,
    /// The stream again, after a crew member's session ended: it answers
    /// once they have started again.
    Restarted,
    /// The pane, by the call.
    Read,
}

/// What the head says of the screen shown: how it stands to the pane's now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    /// Nothing: no answer yet, or none that brought a screen.
    Unsaid,
    /// Each change shows as it happens.
    Live,
    /// It is read every two seconds.
    Read,
    /// It is not the pane's now, and why.
    NotUpdating(String),
    /// The session is over, in the yard's words.
    Ended(String),
}

impl Standing {
    /// The head's words, and what stands under the pointer on them.
    fn words(&self) -> Option<(&'static str, Option<&str>)> {
        match self {
            Standing::Unsaid => None,
            Standing::Live => Some((LIVE, None)),
            Standing::Read => Some((READ, None)),
            Standing::NotUpdating(why) => Some((NOT_UPDATING, Some(why))),
            Standing::Ended(why) => Some((ENDED, Some(why))),
        }
    }
}

/// A stream followed: its frames come in by `_told`, and it is stopped when
/// this goes, so that no screen that is shut or out of sight holds one.
struct Live {
    stop: api::EventStop,
    _told: Task<()>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

/// What the stream's thread tells the window.
enum Told {
    /// The program in front in the pane, or that none may be typed to.
    Program(Option<String>),
    /// A frame, with the screen's columns and rows where it draws all of it.
    Frame(Option<(usize, usize)>, Vec<u8>),
    /// The session ended, in the yard's words.
    Ended(String),
    /// The lines come too late to be the pane's now.
    Behind,
    /// The stream is gone, and why.
    Cut(String),
}

/// How late a stream's lines come, by the yard's clock against this one's:
/// the least of it is the way they take, and what is over that is waiting.
#[derive(Default)]
struct Pace {
    best: Option<i128>,
}

impl Pace {
    /// Whether the line the yard sent at `at`, which came at `came` since the
    /// stream opened, is behind the best of the stream so far.
    fn behind(&mut self, at: Duration, came: Duration) -> bool {
        let late = came.as_millis() as i128 - at.as_millis() as i128;
        let best = self.best.map_or(late, |best| best.min(late));
        self.best = Some(best);
        late - best > BEHIND.as_millis() as i128
    }
}

/// Reads the stream until it ends or the window lets it go, and tells what
/// comes. A beat has nothing to show: it says that the stream lives, how
/// late it is and, as the first line does, which program is in front.
fn follow(lines: api::ScreenLines, tell: &async_channel::Sender<Told>) {
    let opened = Instant::now();
    let mut pace = Pace::default();
    let mut first = true;
    for line in lines {
        if let Ok(line) = &line
            && (std::mem::take(&mut first) || line.beat())
            && tell
                .send_blocking(Told::Program(line.program.clone()))
                .is_err()
        {
            return;
        }
        let told = match line {
            Ok(api::ScreenLine {
                ended: Some(why), ..
            }) => Told::Ended(why),
            Ok(line)
                if line
                    .at
                    .is_some_and(|at| pace.behind(Duration::from_millis(at), opened.elapsed())) =>
            {
                Told::Behind
            }
            Ok(line) => match line.frame() {
                Some(bytes) => Told::Frame(line.full.then_some((line.cols, line.rows)), bytes),
                None => continue,
            },
            Err(err) => Told::Cut(err.to_string()),
        };
        let more = matches!(told, Told::Frame(..));
        if tell.send_blocking(told).is_err() || !more {
            return;
        }
    }
    let _ = tell.send_blocking(Told::Cut(CUT.to_string()));
}

/// What the open screen has: it is asked for, the lines to draw, that
/// the yard reads it on its machine alone, or why there is none.
pub(crate) enum Shown {
    /// The yard is asked for it.
    Asked,
    Here(ansi::Screen),
    /// The yard refused a screen as a request come down the link from its
    /// edge, as one from before it served the screen there does: it is read
    /// on the yard's machine, and the yard is asked no more. Nothing is
    /// wrong, so nothing is red.
    OnTheYard,
    /// Why there is none to show, in a line.
    Not(String),
}

/// What the entries' hover says: what opening the screen shows.
pub(crate) const SCREEN_TIP: &str = "screen: what the session shows";

/// How wide a tip's words run before they wrap, in rems: the yard's may be
/// many.
pub(super) const TIP_MAX: f32 = 20.;

/// The control that opens `session`'s screen: link-styled "Screen" text
/// with the hover, small wherever it stands. A click opens the screen
/// instead of what the control stands on.
pub(crate) fn screen_control(
    session: String,
    id: String,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .flex_none()
        .text_xs()
        .text_color(palette.link)
        .cursor_pointer()
        .tooltip(|window, cx| Tooltip::new(SCREEN_TIP).build(window, cx))
        // The press takes no focus: the window holds the keys once the
        // screen shows, and the focus goes back where the click found
        // it when it shuts.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.open_screen(session.clone(), window, cx);
        }))
        .child("Screen")
}

/// The control that opens `session`'s screen from the conversation
/// header: a small outline button, the terminal's mark and "Screen", as the
/// Context button beside it is drawn. The kit's button takes no focus, so
/// the window holds the keys once the screen shows, and the focus goes back
/// where the click found it when it shuts.
pub(crate) fn screen_icon(session: String, id: String, cx: &mut Context<Footplate>) -> Button {
    Button::new(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .outline()
        .small()
        .icon(IconName::SquareTerminal)
        .label("Screen")
        .tooltip(SCREEN_TIP)
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.open_screen(session.clone(), window, cx);
        }))
}

/// The triple draws as an Rgba.
fn tint(color: Color) -> Rgba {
    let (r, g, b) = color.rgb();
    rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

/// The colour dimmed: halfway to the ground it stands on.
fn dimmed(color: Rgba, ground: Rgba) -> Rgba {
    Rgba {
        r: (color.r + ground.r) / 2.,
        g: (color.g + ground.g) / 2.,
        b: (color.b + ground.b) / 2.,
        a: color.a,
    }
}

/// The colours `span` draws in: its foreground and ground, inverse
/// with the pane's ground for the missing one, and dim halfway there.
/// The text's own colour is the dark palette's, on the pane's ground.
fn tints(span: &Span, dark: &Palette) -> (Rgba, Option<Rgba>) {
    let mut fg = span.style.fg.map(tint).unwrap_or(dark.text);
    let mut bg = span.style.bg.map(tint);
    if span.style.inverse {
        (fg, bg) = (bg.unwrap_or(dark.ground), Some(fg));
    }
    if span.style.dim {
        fg = dimmed(fg, bg.unwrap_or(dark.ground));
    }
    (fg, bg)
}

/// The run `span` is drawn in, in the mono `face`: its weight, slant,
/// underline in its own colour, and the foreground [`tints`] resolves.
/// One span draws in one run, in an element of its own: gpui walks
/// glyphs in the order the shaper returns them, and CoreText returns
/// cascade-fallback glyphs (the panes' ornaments) out of string order,
/// so a run that shares its element with another styling can draw in
/// the wrong one. The span's ground rides on its div below, for the
/// same reason: a run's background starts at its first-visited glyph,
/// which is past a leading ornament.
fn run(span: &Span, face: &TextStyle, dark: &Palette, mono: Option<&SharedString>) -> TextRun {
    let (fg, _) = tints(span, dark);
    let mut run = face.to_run(span.text.len());
    if let Some(mono) = mono {
        run.font.family = mono.clone();
    }
    if span.style.bold {
        run.font.weight = FontWeight::BOLD;
    }
    if span.style.italic {
        run.font.style = FontStyle::Italic;
    }
    run.color = fg.into();
    if span.style.underline {
        run.underline = Some(UnderlineStyle {
            thickness: px(1.),
            color: Some(fg.into()),
            wavy: false,
        });
    }
    run
}

/// Whether a failed read may be answered the next time. A `Refused` or
/// `NotLetIn` ends the watch; every other error is tried again.
fn passes(err: &api::Error) -> bool {
    !matches!(err, api::Error::Refused { .. } | api::Error::NotLetIn)
}

impl Footplate {
    /// Opens the session's screen in the window's main area: the yard is
    /// asked, and the screen shows when it answers. With one shown already
    /// the second takes its place, and the focus still goes back where the
    /// first found it. While one shows, the window holds the keys: nothing
    /// typed goes to a line that is not in view.
    pub(crate) fn open_screen(
        &mut self,
        session: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let back = self
            .screen_open
            .take()
            .and_then(|open| open.back)
            .or_else(|| window.focused(cx));
        self.screen_open = Some(ScreenOpen::new(session, back));
        // The pointer leaves the letters with no word of it, as under a
        // sheet.
        self.react_hover = None;
        // A pane is read from its left edge, where its lines begin, and
        // from its bottom, which the answer stands it at: the handle
        // outlives the screen, and how far the last one was read sideways
        // is not for this one. A refresh leaves the reader where they are.
        self.screen_scroll.set_offset(gpui::Point::default());
        window.focus(&self.focus, cx);
        self.read_screen(cx);
        cx.notify();
    }

    /// Asks for the open screen as the person does: the open, and the
    /// refresh, which starts again whatever stopped. What was shown goes,
    /// and the answer stands at the pane's bottom. The stream is asked for
    /// first, always: a yard that gave none may be one that gives it now. A
    /// yard that refused a screen as a request come down the link from its
    /// edge is not asked again: the pane says where the screen is read.
    pub(crate) fn read_screen(&mut self, cx: &mut Context<Self>) {
        self.end_typing(None, cx);
        let on_the_yard = self.model.as_ref().is_some_and(|m| m.screen_on_the_yard());
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        let session = std::mem::take(&mut open.session);
        *open = ScreenOpen::new(session, open.back.take());
        if on_the_yard {
            open.shown = Shown::OnTheYard;
        } else {
            self.ask_screen_next(cx);
        }
        cx.notify();
    }

    /// The window is in view again: a screen that was to be asked for
    /// meanwhile, or whose stream was let go for it, is asked for at once.
    /// One whose read is out has its answer coming, and one that stopped
    /// waits for the refresh.
    pub(crate) fn screen_in_view(&mut self, cx: &mut Context<Self>) {
        if self
            .screen_open
            .as_ref()
            .is_some_and(|open| open.next.is_some())
        {
            self.ask_screen_next(cx);
        }
    }

    /// The window is out of view: its stream is let go, open or only asked
    /// for, and asked for again when the window is seen again. What is shown
    /// stands.
    pub(crate) fn screen_out_of_view(&mut self, cx: &mut Context<Self>) {
        self.end_typing(None, cx);
        let Some(open) = self
            .screen_open
            .as_mut()
            .filter(|open| open.asking || open.live.is_some())
        else {
            return;
        };
        if open.live.take().is_some() {
            open.ask = Ask::Again;
        }
        open.program = None;
        open.asking = false;
        self.screen_read = self.screen_read.wrapping_add(1);
        open.request = self.screen_read;
        open.next = Some(Task::ready(()));
    }

    /// Asks the yard for the open screen in the way that is next, and keeps
    /// what is shown until it answers.
    fn ask_screen_next(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        self.screen_read = self.screen_read.wrapping_add(1);
        let request = self.screen_read;
        open.request = request;
        open.next = None;
        open.live = None;
        open.asking = open.ask != Ask::Read;
        let session = open.session.clone();
        let asked = session.clone();
        // An answer to what no longer stands current is dropped: a shut
        // screen stays shut, and a refresh keeps its own. A stream dropped
        // so is closed.
        if open.asking {
            self.ask(
                cx,
                move |client, _| client.screen_stream(&asked),
                move |this, answer, cx| this.stream_answered(&session, request, answer, cx),
            );
        } else {
            self.ask(
                cx,
                move |client, _| client.session_screen(&asked),
                move |this, answer, cx| this.screen_answered(&session, request, answer, cx),
            );
        }
    }

    /// Asks for the open screen again in a while, unless the window is out
    /// of view by then.
    fn ask_screen_later(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        open.next = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(READ_AGAIN).await;
            this.update(cx, |this, cx| {
                if !this.pages.window_hidden {
                    this.ask_screen_next(cx);
                }
            })
            .ok();
        }));
    }

    /// Takes the answer to a stream asked for: it is followed, or the pane
    /// is read in its place, or the stream is asked for again, as [`Ask`]
    /// says.
    fn stream_answered(
        &mut self,
        session: &str,
        request: u64,
        answer: api::Result<api::ScreenLines>,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self
            .screen_open
            .as_mut()
            .filter(|open| open.takes(session, request))
        else {
            return;
        };
        open.asking = false;
        match answer {
            Ok(lines) => {
                let stop = lines.stop_handle();
                let (tell, told) = async_channel::bounded(FRAMES_WAITING);
                thread::spawn(move || follow(lines, &tell));
                // What came while the window drew is taken in together, and
                // drawn once.
                let task = cx.spawn(async move |this, cx| {
                    while let Ok(first) = told.recv().await {
                        let mut all = vec![first];
                        while let Ok(more) = told.try_recv() {
                            all.push(more);
                        }
                        let kept = this.update(cx, |this, cx| this.screen_told(request, all, cx));
                        if kept.is_err() {
                            return;
                        }
                    }
                });
                open.live = Some(Live { stop, _told: task });
            }
            Err(_) if open.ask == Ask::Restarted => self.ask_screen_later(cx),
            Err(err) if open.ask == Ask::Again && err.passes() => {
                open.standing = Standing::NotUpdating(err.to_string());
                cx.notify();
                self.ask_screen_later(cx);
            }
            Err(_) => {
                open.ask = Ask::Read;
                open.text = None;
                self.ask_screen_next(cx);
            }
        }
    }

    /// Takes in what the stream `request` said since the window last looked:
    /// its frames, and then what ended it, where something did.
    fn screen_told(&mut self, request: u64, told: Vec<Told>, cx: &mut Context<Self>) {
        let Some(open) = self
            .screen_open
            .as_mut()
            .filter(|open| open.request == request)
        else {
            return;
        };
        let (mut drew, mut over) = (false, None);
        let mut programs = Vec::new();
        for told in told {
            match told {
                Told::Program(program) => {
                    programs.push(program);
                    continue;
                }
                Told::Frame(Some((cols, rows)), bytes) => open.grid.full(cols, rows, &bytes),
                Told::Frame(None, bytes) => open.grid.frame(&bytes),
                last => {
                    over = Some(last);
                    break;
                }
            }
            drew = true;
        }
        if drew {
            let screen = open.grid.screen();
            if open.standing != Standing::Live {
                open.standing = Standing::Live;
                cx.notify();
            }
            // One that is cut later is asked for again, not read.
            open.ask = Ask::Again;
            self.stand_screen(screen, cx);
        }
        for program in programs {
            self.program_told(program, cx);
        }
        if over.is_some() {
            self.end_typing(None, cx);
        }
        let Some(open) = self.screen_open.as_mut().filter(|_| over.is_some()) else {
            return;
        };
        open.live = None;
        open.program = None;
        match over {
            Some(Told::Ended(why)) => {
                open.standing = Standing::Ended(why);
                cx.notify();
                // A crew member's session starts again under the same name; a
                // builder's does not.
                let crew = self
                    .model
                    .as_ref()
                    .is_some_and(|m| m.is_crew(&open.session));
                if crew {
                    open.ask = Ask::Restarted;
                    self.ask_screen_later(cx);
                }
            }
            Some(Told::Behind) => {
                open.ask = Ask::Again;
                self.ask_screen_next(cx);
            }
            Some(Told::Cut(why)) => {
                open.ask = Ask::Again;
                open.standing = Standing::NotUpdating(why);
                cx.notify();
                self.ask_screen_later(cx);
            }
            Some(Told::Program(_) | Told::Frame(..)) | None => {}
        }
    }

    /// Shows `screen` in the open one. The pane's now is at its bottom, where
    /// the agent's input line is: the first screen after the open and the
    /// refresh stands there, and a reader who is there stays there. One who
    /// scrolled up is left where they are. How far the bottom is, only the
    /// layout knows: gpui's flag is taken in the prepaint of the frame that
    /// first draws these lines, from its own measure.
    fn stand_screen(&mut self, screen: ansi::Screen, cx: &mut Context<Self>) {
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        let first = match &open.shown {
            Shown::Here(before) if *before == screen => return,
            Shown::Here(_) => false,
            _ => true,
        };
        let scroll = &self.screen_scroll;
        if first || scroll.offset().y <= px(1.) - scroll.max_offset().y {
            scroll.scroll_to_bottom();
        }
        open.shown = Shown::Here(screen);
        if let Some(typing) = open.typing.as_mut() {
            typing.fresh = true;
        }
        cx.notify();
    }

    /// Takes the answer to a read of the open screen, and waits for the next
    /// read where there is to be one.
    fn screen_answered(
        &mut self,
        session: &str,
        request: u64,
        answer: api::Result<api::SessionScreen>,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self
            .screen_open
            .as_mut()
            .filter(|open| open.takes(session, request))
        else {
            return;
        };
        // Lines still shown when an answer comes are those of a read the
        // window made by itself: one the person asks for clears them first.
        let by_itself = matches!(open.shown, Shown::Here(_));
        match answer {
            Ok(screen) => {
                if open.standing != Standing::Read {
                    open.standing = Standing::Read;
                    cx.notify();
                }
                if !by_itself || open.text.as_ref() != Some(&screen.screen) {
                    let lines = ansi::parse(&screen.screen);
                    open.text = Some(screen.screen);
                    self.stand_screen(lines, cx);
                }
            }
            // A yard from before it served the screen down the link from its
            // edge, however the client came by it: no Screen is offered from
            // here, and the refusal's advice is not shown, since the device
            // did nothing wrong.
            Err(err) if model::screen_over_the_link(&err) => {
                if let Some(model) = self.model.as_mut() {
                    model.screen_refused_down_the_link();
                }
                open.standing = Standing::Unsaid;
                open.shown = Shown::OnTheYard;
                cx.notify();
                return;
            }
            Err(err) if by_itself => {
                open.standing = Standing::NotUpdating(err.to_string());
                cx.notify();
                if !passes(&err) {
                    return;
                }
            }
            Err(err) => {
                open.shown = Shown::Not(format!("the screen could not be read: {err}"));
                cx.notify();
                return;
            }
        }
        self.ask_screen_later(cx);
    }

    /// Shuts the open screen: what stood in its place stands again, and the
    /// focus goes back where it was before it opened. Shutting none shuts
    /// nothing.
    pub(crate) fn shut_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.screen_open.take() {
            match open.back {
                Some(back) => window.focus(&back, cx),
                None => window.focus(&self.focus.clone(), cx),
            }
        }
        cx.notify();
    }

    /// Whether something stands over the open row, a sheet, a session's
    /// screen or the editor: nothing of the row is laid out, scrolled, answered or told of
    /// as seen, and no key is for it.
    pub(crate) fn covered(&self) -> bool {
        self.sheet_open() || self.screen_open.is_some() || self.editor_open()
    }

    /// The open screen where the row's pane is: a head of one row with the
    /// session's name, how the screen stands to the pane's now, the refresh
    /// and the close button, and under it the screen's lines as the terminal
    /// draws them — monospace, dark, no wrapping. `listed` is whether a list
    /// column stands beside it, whose head says that the yard is reconnected
    /// to.
    pub(crate) fn screen_pane(
        &self,
        open: &ScreenOpen,
        listed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // The dark palette explicitly, whatever the window's look: the
        // screen looks like the terminal, dark always.
        let dark = Palette::of(Look::Dark, window.appearance());
        let reconnecting = match listed {
            true => self
                .reconnect_strip(dark)
                .map(IntoElement::into_any_element),
            false => self.reconnect_head(dark, cx),
        };
        let session = open.session.clone();
        let body = div()
            .debug_selector({
                let session = session.clone();
                move || format!("screen body {session}")
            })
            .flex_1()
            .min_h_0()
            .min_w_0()
            .p_4()
            .flex()
            .child(self.screen_lines(open, dark, window, cx));
        self.typing_focus(open, div())
            .debug_selector(move || format!("screen pane {session}"))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(dark.ground)
            .text_color(dark.text)
            .child(self.screen_head(open, dark, cx))
            .children(reconnecting)
            .child(self.typing_body(open, dark, body, cx))
    }

    /// The head: the name, what is said of typing or else what [`Standing`]
    /// says, Type where the pane takes keys, Refresh where the screen is not
    /// followed, and the close button last.
    fn screen_head(&self, open: &ScreenOpen, dark: Palette, cx: &mut Context<Self>) -> Div {
        let session = open.session.clone();
        let mut said = div().flex_1().min_w_0();
        let standing = open.standing.words();
        let words = match (&open.said, &open.typing) {
            // That the screen is not the pane's now is said before it.
            (Some(said), _) => Some(match standing {
                Some((words, why)) if open.standing != Standing::Live => {
                    (format!("{words}  ·  {said}"), why, dark.warn)
                }
                _ => (said.clone(), None, dark.warn),
            }),
            (None, Some(_)) => Some((typing_words(), None, dark.text)),
            (None, None) => standing.map(|(words, why)| (words.to_string(), why, dark.faint)),
        };
        if let Some((words, why, color)) = words {
            // In a narrow window the words are cut before the name is, those of
            // typing after two lines, which the head has the height for: the
            // pointer has them whole.
            let tip = why.unwrap_or(&words).to_string();
            said = said.child(
                div()
                    .id("screen standing")
                    .debug_selector(|| "screen standing".to_string())
                    .map(|words| match open.said.is_some() {
                        true => words.line_clamp(2).text_ellipsis(),
                        false => words.truncate(),
                    })
                    .text_sm()
                    .text_color(color)
                    .tooltip(move |window, cx| {
                        Tooltip::new(tip.clone())
                            .max_w(rems(TIP_MAX))
                            .build(window, cx)
                    })
                    .child(words),
            );
        }
        div()
            .flex_none()
            .h(px(HEAD))
            .px_4()
            .flex()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(dark.line)
            .child(
                div()
                    .debug_selector(move || format!("screen head {session}"))
                    .flex_none()
                    .max_w_1_2()
                    .truncate()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(open.session.clone()),
            )
            .child(said)
            .children(self.typing_controls(open, dark, cx))
            .when(open.standing != Standing::Live, |head| {
                head.child(
                    div()
                        .id("screen refresh")
                        .debug_selector(|| "screen refresh".to_string())
                        .flex_none()
                        .text_sm()
                        .text_color(dark.link)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.read_screen(cx)))
                        .child("Refresh"),
                )
            })
            .child(
                // Drawn here and not by the kit's Button, whose colours are
                // the window's look and not the terminal's.
                div()
                    .id("screen close")
                    .debug_selector(|| "screen close".to_string())
                    .flex_none()
                    .p_1()
                    .rounded_md()
                    .text_color(dark.faint)
                    .cursor_pointer()
                    .hover(|style| style.bg(dark.hover).text_color(dark.text))
                    .tooltip(|window, cx| Tooltip::new("Close  ·  Esc").build(window, cx))
                    .on_click(cx.listener(|this, _, window, cx| this.shut_screen(window, cx)))
                    .child(Icon::new(IconName::Close).small()),
            )
    }

    /// What stands under the head: the lines, or why there are none.
    fn screen_lines(
        &self,
        open: &ScreenOpen,
        dark: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let screen = match &open.shown {
            Shown::Here(screen) => screen,
            Shown::Asked => {
                return div()
                    .text_color(dark.faint)
                    .child("Reading the screen.")
                    .into_any_element();
            }
            Shown::OnTheYard => {
                return div()
                    .debug_selector(|| "screen on the yard".to_string())
                    .text_color(dark.faint)
                    .child(model::SCREEN_ON_THE_YARD)
                    .into_any_element();
            }
            Shown::Not(why) => {
                let why = why.clone();
                // gpui lays a text out unbroken when asked for its min or
                // max content, so as a flex item the line would be its own
                // minimum width and run out of the pane: free of it, the
                // item takes the pane's width and the line wraps there.
                // Where the pane is shorter than the wrapped line (a short
                // window), the line scrolls, as the terminal's screen does.
                return div()
                    .id("screen refusal")
                    .debug_selector(|| "screen refusal".to_string())
                    .min_w_0()
                    .overflow_y_scroll()
                    .text_color(dark.warn)
                    .child(
                        div()
                            .debug_selector(|| "screen refusal text".to_string())
                            .child(why),
                    )
                    .into_any_element();
            }
        };
        Self::typing_caret_gone(open, cx);
        // Solid, as a terminal draws the cursor of a window that has the keys.
        let solid = open.typing.is_some() && self.front;
        let mut face = window.text_style();
        let mono = select::mono(cx);
        if let Some(mono) = mono.as_ref() {
            face.font_family = mono.clone();
        }
        face.color = dark.text.into();
        // The lines do not shrink, as the cells in their rows do not: they
        // stand as wide as their longest row, whatever the pane is (see the
        // scroll below). They stand as wide as the widest row so far, too,
        // where a live screen's rows are shorter now: a reader who scrolled
        // to its end is not moved by a line that goes. The view's own style
        // still has gpui's 1 rem here, so the size is the root's.
        let size = window.rem_size() * select::ROOT_TEXT_REM;
        let advance = size * mono_share(mono.as_ref(), cx);
        let mut lines = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_w(advance * screen.width as f32);
        for line in &screen.lines {
            let mut row = div().flex().flex_row();
            if line.is_empty() {
                // An empty line stands as a space: an empty text draws no
                // height, and the terminal's blank lines stand.
                row = row.child(StyledText::new(" ").with_runs(vec![face.to_run(1)]));
            }
            for span in line {
                let mut span = span.clone();
                span.style.inverse ^= solid && span.style.cursor;
                let span = &span;
                let (fg, bg) = tints(span, &dark);
                let mut cell = div().flex_none();
                if let Some(bg) = bg {
                    cell = cell.bg(bg);
                }
                cell = cell.child(StyledText::new(span.text.clone()).with_runs(vec![run(
                    span,
                    &face,
                    &dark,
                    mono.as_ref(),
                )]));
                // Hollow, as a terminal draws the cursor of a window that
                // does not have the keys. It takes no room, so the row is
                // as wide with it as without.
                if span.style.cursor {
                    cell = cell
                        .relative()
                        .child(
                            div()
                                .debug_selector(|| "screen cursor".to_string())
                                .absolute()
                                .inset_0()
                                .when(!solid, |cursor| cursor.border_1().border_color(fg)),
                        )
                        .children(Self::typing_cursor(open, dark, cx));
                }
                row = row.child(cell);
            }
            lines = lines.child(row);
        }
        // gpui takes how far a scroll goes from the bounds of its direct
        // children. A block child would be as wide as the pane, and the
        // cells that run out of it would not count: the height would scroll,
        // the width never. A flex item that does not shrink is as wide as
        // its content, which the layout measures as the text is drawn, so a
        // wide pane scrolls to its last character and not past it, and a
        // narrow one has nowhere to go. Items at the start keep the lines
        // their own height, for the scroll down.
        div()
            .id("screen scroll")
            .debug_selector(|| "screen scroll".to_string())
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .items_start()
            .overflow_scroll()
            .track_scroll(&self.screen_scroll)
            .child(lines)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_read_of_the_open_session_is_taken() {
        let mut open = ScreenOpen::new("assembly".into(), None);
        open.request = 2;

        assert!(!open.takes("assembly", 1));
        assert!(!open.takes("yardmaster", 2));
        assert!(open.takes("assembly", 2));
    }
    #[test]
    fn a_read_is_tried_again_after_other_errors_and_not_after_a_refusal() {
        let refused = |code: &str| api::Error::Refused {
            code: code.into(),
            message: "no".into(),
        };
        assert!(!passes(&refused("error")));
        assert!(!passes(&refused("not-found")));
        assert!(!passes(&api::Error::NotLetIn));
        for code in ["away", "no_answer", "busy"] {
            assert!(!passes(&refused(code)), "{code}");
        }
        assert!(passes(&api::Error::Gateway));
        assert!(passes(&api::Error::NotSignedIn));
        assert!(passes(&api::Error::NoDevice));
        assert!(passes(&api::Error::Protocol("bad answer".into())));
        assert!(passes(&api::Error::Slow {
            idempotent: true,
            sent: true
        }));
        assert!(passes(&api::Error::Down(std::io::Error::other("gone"))));
    }

    /// A stream that says nothing for as long as it is waited for is gone,
    /// in the words its silence has.
    #[test]
    fn a_stream_that_goes_quiet_is_cut() {
        let yard = crate::fake::Yard::start();
        yard.screen(&[crate::fake::screen_frame(0, Some((80, 24)), "hi")]);
        let lines = yard.client().screen_stream("assembly").unwrap();
        lines.set_quiet(Duration::from_millis(50)).unwrap();
        let (tell, told) = async_channel::unbounded();
        follow(lines, &tell);
        // Its first line names no program, as an older yard's.
        assert!(matches!(told.try_recv(), Ok(Told::Program(None))));
        assert!(matches!(
            told.try_recv(),
            Ok(Told::Frame(Some((80, 24)), bytes)) if bytes == b"hi"
        ));
        let Ok(Told::Cut(why)) = told.try_recv() else {
            panic!("a quiet stream was not let go");
        };
        assert_eq!(why, api::Error::Silent.to_string());
    }

    #[test]
    fn a_line_is_behind_once_it_comes_two_seconds_later_than_the_best() {
        let ms = Duration::from_millis;
        let mut pace = Pace::default();
        // The first line is the best so far, whatever the way took.
        assert!(!pace.behind(ms(0), ms(300)));
        // The same way, a quicker one, and two seconds over that one.
        assert!(!pace.behind(ms(1_000), ms(1_300)));
        assert!(!pace.behind(ms(2_000), ms(2_100)));
        assert!(!pace.behind(ms(3_000), ms(5_100)));
        assert!(pace.behind(ms(3_000), ms(5_101)));
        // One that catches up is not behind.
        assert!(!pace.behind(ms(9_000), ms(9_200)));
    }

    #[test]
    fn the_head_s_words_are_the_states_and_the_reason_is_under_them() {
        assert_eq!(Standing::Unsaid.words(), None);
        assert_eq!(Standing::Live.words(), Some((LIVE, None)));
        assert_eq!(Standing::Read.words(), Some((READ, None)));
        assert_eq!(
            Standing::NotUpdating("cut".into()).words(),
            Some((NOT_UPDATING, Some("cut")))
        );
        assert_eq!(
            Standing::Ended("the pane closed".into()).words(),
            Some((ENDED, Some("the pane closed")))
        );
    }
}
