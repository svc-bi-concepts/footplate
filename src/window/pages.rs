//! The Pages sheet: the pages agents published for the window's own user
//! (`yardr page publish`), a list newest first in the list column and the
//! chosen page beside it. A page is a bead of the yard: its notes with files
//! are its versions, oldest first, and its notes with none its comments,
//! which the note box under it adds to by `AddNote`, with no files.
//!
//! On a Mac whose WebKit build the page cage was proved on
//! (`webview::PROVED_WEBKIT`), the version's page draws in the pane in the
//! system's web view, scripts running, held to the cage (design
//! footplate-yk75, section 3.5): the head holds the versions as buttons,
//! the page fills the pane, and the foot holds the comments and the
//! version's words and files, folded. The page is the version's bytes,
//! read from the yard as any file is, so it draws the same on the yard's
//! machine and through the edge. A native view stands over whatever gpui
//! draws in its rectangle, so it is hidden (not unloaded) while a layer of
//! the window's, another sheet, or a hidden window stands. A page that asks
//! to open an address is refused, and the head says so with Open in browser,
//! which takes a press only once the address has stood a second.
//!
//! Elsewhere (Linux, Windows, a Mac whose build is not proved) a version's
//! page opens in the browser on the yard's web view, and only where the
//! view acts as the window's own user (`view.as` of its `/health`): the
//! view serves a page to that user alone, and footplate never opens one for
//! another, mints no token and signs no URL. Anywhere else Open stands
//! disabled with the line that says how to make it open. On a Mac held
//! back, a sentence says why; a window not the operator's has no browser
//! way to the page there, and the sentence says that instead of Open.
//! A page whose row carries a `host` (its own address under the edge,
//! which the yard gives its operator alone) opens there instead, at
//! `https://<host>/`, whatever the view and the WebKit build are: Open
//! goes to it with no gate and no line, and a page drawn in the web view
//! has Open ↗ in its head, at the right after the versions. The browser asks for the
//! edge's login the first time, as for a preview. A row with no `host`
//! (a reader the page is shared with, a yard on no edge) opens as above.
//! A version's images draw as a note's do, and its other files open for
//! download as a note's do. A window that reaches its yard through the edge
//! lists and reads pages as one on the yard's machine does: the yard serves
//! a paired device the pages its user may read, with their versions and
//! files.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(debug_assertions)]
use gpui::EntityInputHandler;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, DispatchPhase, Div,
    ElementInputHandler, Entity, FocusHandle, Focusable as _, FontWeight, Hitbox, HitboxBehavior,
    InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, RenderImage, ScrollDelta,
    ScrollEvent, ScrollHandle, Stateful, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, canvas, div, prelude::FluentBuilder as _, px, rems,
};
use gpui_kit::component::{
    Disableable as _, Icon, IconName,
    button::Button,
    input::{Enter, InputEvent, TextareaState},
};

use super::Footplate;
use super::agents::key_bar_fitted;
use super::bead::PICTURE_ASKS;
use super::chrome::{RAIL_AWAY, fault_line, rail_tile, read_failed, row_shell, tile_ink};
use super::keys::{MAC, Row, spell};
use super::metrics::{
    AGENTS_LIST, LIST_INSET, PANE_SIDE, RADIUS_CARD, RAIL_GLYPH, READING_WIDTH, ROW_TWO,
    pane_width_at,
};
use super::painted::PageText;
use super::providers::{meta_line, when};
use super::ui::{
    Choice, Picker, SEARCH_AT, button_bezel, button_filled, button_plain, button_symbol,
    empty_state, file_glyph, group, group_row, in_row, kit_link, measure, pane_head, scrolls,
    section_label, segmented, select as kit_select, set_textarea_value, setting_note,
    text_measured, textarea as kit_textarea, tip_of, tip_words, tipped, tipped_row,
};
use crate::api::{
    Address, Bead, BeadNote, BlobRef, Event as YardEvent, PageAnchor, PageAt, PageRow,
};
use crate::model::{self, Model, READ_INTERVAL};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META};
use crate::webview::{ASK_HOLD, Event, Rect, ask_ready};

/// What the pane says under "No Pages Yet".
pub(crate) const EMPTY: &str = "An agent publishes one with yardr page publish.";

/// The help line under Open: a browser that never had the view's cookie is
/// answered a missing page by the yard, and the address the view printed
/// as it started gives it one.
pub(crate) const FIRST_TIME: &str = "The first time, open the address yardr web serve printed.";

/// The two lines as they stand beside a button that does it.
const FIRST_TIME_HERE: &str = "The first time, the browser has to be let in to the yard’s view.";
const VIEW_DOWN: &str = "The yard’s web view is not running.";

/// What a page the yard does not answer for the window's user says: one
/// private to another is missing to them, as one that is not there.
pub(crate) const MISSING: &str = "This page is missing.";

/// What stands in the web view's place when WebKit ended the page's
/// process: a page that ran away, or a crash. Reload draws it again.
pub(crate) const STOPPED: &str = "The page stopped.";

/// What a version's page file says where the yard no longer has it.
pub(crate) const PAGE_GONE: &str = "The yard no longer has this version's page.";

/// The most versions the head holds as segments, the newest; past them
/// "Older…" opens every version in the foot.
pub(crate) const VERSIONS_SHOWN: usize = 6;

/// A version's segment in the head, "Older…", what the segments' own bar
/// takes round them, the least the title keeps beside them, and what the
/// head's sides and its gap take, in pixels at the usual text size.
pub(crate) const VERSION_BUTTON: f32 = 38.;
pub(crate) const OLDER_BUTTON: f32 = 66.;
const VERSION_BAR: f32 = 4.;
/// What Open in Browser takes in the head, where the page's row has a host,
/// and the head's gap before it: its most, since the button keeps its
/// label's width.
pub(crate) const OPEN_BUTTON: f32 = 128.;
/// What it takes where the pane has no room for its words ([`open_worded`]).
const OPEN_SYMBOL: f32 = 28.;
const HEAD_GAP: f32 = 12.;
/// The key that opens the page at its host, which the key hint bar names.
pub(crate) const OPEN_HOST_KEY: &str = "secondary-o";
pub(crate) const TITLE_LEAST: f32 = 96.;
const HEAD_SIDES: f32 = 2. * PANE_SIDE + HEAD_GAP;

/// The most an opened fold of the foot takes before it scrolls: the page
/// keeps the rest of the pane.
const FOOT_OPEN: f32 = 220.;

/// The most the "Comment on" field takes, in rems: a heading's line, with
/// the pane's rest left empty where it is wide.
const COMMENT_ON: f32 = 20.;

/// The least it takes: in the narrowest pane the count beside it wraps under
/// it.
const COMMENT_ON_LEAST: f32 = 8.;

/// Whether Open in Browser stands in words in the head of a pane `pane`
/// pixels wide at the text size `rem`: where the words would leave the title
/// and the versions too little, its glyph stands alone and says them under
/// the pointer.
pub(crate) fn open_worded(pane: f32, rem: f32) -> bool {
    let least = HEAD_SIDES + TITLE_LEAST + HEAD_GAP + OPEN_BUTTON;
    pane >= (least + VERSION_BAR + VERSION_BUTTON + OLDER_BUTTON) * rem / 16.
}

/// How many of a page's `count` versions the head holds as segments in a
/// pane `pane` pixels wide at the text size `rem`, the newest, and whether
/// "Older…" stands after them: at most `VERSIONS_SHOWN`, and fewer where
/// the title would keep less than `TITLE_LEAST` beside them, but never
/// none of a page that has one. Open in Browser, where it stands (`open`),
/// takes its width first. The title truncates in what they leave, so the
/// head stays one row.
pub(crate) fn head_versions(pane: f32, rem: f32, count: usize, open: bool) -> (usize, bool) {
    let scale = rem / 16.;
    let open = match (open, open_worded(pane, rem)) {
        (true, true) => HEAD_GAP + OPEN_BUTTON,
        (true, false) => HEAD_GAP + OPEN_SYMBOL,
        (false, _) => 0.,
    };
    let room = pane - (HEAD_SIDES + TITLE_LEAST + open) * scale;
    let need = |n: usize, older: bool| {
        let older = match older {
            true => OLDER_BUTTON,
            false => 0.,
        };
        (VERSION_BAR + n as f32 * VERSION_BUTTON + older) * scale
    };
    let most = count.min(VERSIONS_SHOWN);
    (1..=most)
        .rev()
        .map(|n| (n, n < count))
        .find(|&(n, older)| need(n, older) <= room)
        .unwrap_or((most.min(1), count > 1))
}

/// How often the pane asks again where a build being checked stands.
const RECHECK: Duration = Duration::from_secs(1);

/// What keeps a page out of the web view on this machine, as the pane's
/// sentence names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// A Mac whose WebKit build (named) is not proved.
    #[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
    WebKit(String),
    /// Windows whose WebView2 runtime (its version) is not proved.
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    WebView2(String),
    /// Windows with no WebView2 runtime: footplate installs none.
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    NoWebView2,
    /// Linux with no WPE WebKit: footplate installs none.
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    NoWpe,
    /// Linux whose WPE WebKit (its version) has no WPEPlatform to draw
    /// through.
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    WpeTooOld(String),
    /// Linux whose WPE build (its version) is not proved, or could not be
    /// hashed.
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    Wpe(String),
    /// Linux where WebKit could not start its sandbox.
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    SandboxFailed,
    /// Linux where `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` is set.
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    SandboxOff,
    /// Linux where a variable turns WebKit's remote inspector on.
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    InspectorOn,
    /// Linux whose WPE build (its version) is neither on the list nor kept,
    /// while footplate's own proof of it runs (`wpe::proof_here`).
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    Checking(String),
    /// Linux where that proof could not run, as read before it started.
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    CheckBlocked(String, crate::wpe::Blocked),
    /// Linux where that proof ran and did not pass, and why.
    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    CheckFailed(String, String),
}

impl Held {
    /// What the sentence says of this machine's web view.
    fn words(&self) -> String {
        match self {
            Held::WebKit(build) => format!(
                "This Mac's WebKit ({build}) has not yet been checked to keep a page off the network"
            ),
            Held::WebView2(runtime) => format!(
                "This computer's WebView2 ({runtime}) has not yet been checked to keep a page off the network"
            ),
            Held::NoWebView2 => {
                "This computer has no Microsoft Edge WebView2 Runtime to draw a page in".into()
            }
            Held::NoWpe => "This system has no WPE WebKit".into(),
            Held::WpeTooOld(version) => {
                format!("This system's WPE WebKit ({version}) is too old to draw a page here")
            }
            Held::Wpe(version) => format!(
                "This system's WebKit build (WPE {version}) has not yet been checked to keep a page off the network"
            ),
            Held::SandboxFailed => "WebKit could not start its sandbox on this system".into(),
            Held::SandboxOff => "WebKit's sandbox is turned off where footplate runs".into(),
            Held::InspectorOn => {
                "WebKit's remote inspector is turned on where footplate runs".into()
            }
            Held::Checking(version) => format!(
                "footplate is checking that this system's WebKit build (WPE {version}) keeps a page off the network"
            ),
            Held::CheckBlocked(version, why) => format!(
                "footplate could not check this system's WebKit build (WPE {version}): {}",
                why.words()
            ),
            Held::CheckFailed(version, why) => format!(
                "This system's WebKit build (WPE {version}) did not pass footplate's check to keep a page off the network ({why})"
            ),
        }
    }

    /// Whether a footplate update can lift it: only a build not proved yet.
    /// footplate installs no runtime or WebKit, nor turns a sandbox on.
    fn update_may(&self) -> bool {
        matches!(self, Held::WebKit(_) | Held::WebView2(_) | Held::Wpe(_))
    }
}

/// The sentence over Open where the web view is held back, for the yard's
/// operator: the page goes to the browser, as before.
pub(crate) fn held_back(held: &Held) -> String {
    if let Held::Checking(_) = held {
        return format!(
            "{}; until it has, the page opens in your browser.",
            held.words()
        );
    }
    match held.update_may() {
        true => format!(
            "{}, so the page opens in your browser. A footplate update may add it.",
            held.words()
        ),
        false => format!("{}, so the page opens in your browser.", held.words()),
    }
}

/// The sentence in Open's place there for a window that is not the
/// operator's: the yard gives a page's browser address to its operator
/// alone, so nothing here shows the page until the web view is proved.
pub(crate) fn no_fallback(held: &Held) -> String {
    if let Held::Checking(_) = held {
        return format!(
            "{}, and only the yard's operator can open a page in a browser, so it cannot be shown here until the check passes.",
            held.words()
        );
    }
    match held.update_may() {
        true => format!(
            "{}, and only the yard's operator can open a page in a browser, so it cannot be shown here until a footplate update adds it.",
            held.words()
        ),
        false => format!(
            "{}, and only the yard's operator can open a page in a browser, so it cannot be shown here.",
            held.words()
        ),
    }
}

/// The fold of the version's words and files in the foot: what it holds.
pub(crate) fn files_words(note: bool, files: usize) -> String {
    match (note, files) {
        (_, 0) => "Note".to_string(),
        (true, files) => format!("Note and Files {files}"),
        (false, files) => format!("Files {files}"),
    }
}

/// A page drawn in the system's web view, as the pane keeps it: the Mac's
/// or Windows' `webview::WebView`, a native view over the window; Linux's
/// page painted into the pane as an image (`painted::Painted`); or a test's
/// stand-in. Dropping it takes it out of the window.
pub trait Drawn {
    /// Stands it at `rect`, in the window's points: each frame, where its
    /// element was laid out.
    fn place(&self, rect: Rect);
    /// Hides it, or shows it again. Hiding is not unloading.
    fn hide(&self, hidden: bool);
    /// Gives the keyboard back to the window, where the page holds it.
    fn keys_back(&self);
    /// What it tells (an address asked for, the page stopped), as it tells it.
    fn events(&self) -> async_channel::Receiver<(Instant, Event)>;
    /// Whether it is painted in the pane as an image, which the window's
    /// layers draw over and which takes its input from the window, rather
    /// than a native view over it.
    fn painted(&self) -> bool {
        false
    }
    /// Paints it in its element's `bounds`, over the pane's ground, in the
    /// window's look: a native view draws itself.
    fn paint(&self, _bounds: Bounds<Pixels>, _palette: Palette, _window: &mut Window) {}
    /// Hands it what the person did in the page: a native view takes its
    /// own.
    fn input(&self, _input: crate::wpe::Input) {}
    /// The pointer's shape over it, where the window sets it.
    fn cursor(&self) -> Option<CursorStyle> {
        None
    }
    /// Where its caret stands, in its own logical pixels, where the window
    /// places an input method's candidates: a native view places its own.
    fn caret(&self) -> Option<Bounds<Pixels>> {
        None
    }
}

/// Makes a page's web view over the window at a rectangle, loading the
/// document: in a sentence, why it could not.
pub type Draws = Rc<dyn Fn(&mut Window, &mut App, Rect, Vec<u8>) -> Result<Box<dyn Drawn>, String>>;

/// What draws a kept page in the Pages pane on this machine.
#[derive(Clone)]
pub enum Engine {
    /// The system's web view, proved to hold the cage: made by this.
    Proved(Draws),
    /// A web view not proved, or none on a system that has one: the page
    /// goes to the browser, as where there is none, under a sentence.
    Held(Held),
    /// No web view here: a system with none.
    #[cfg_attr(
        all(any(target_os = "macos", windows, target_os = "linux"), not(test)),
        allow(dead_code)
    )]
    None,
}

impl Engine {
    /// Whether it stands for the run: all but a build being checked, which
    /// is asked again until its check ends.
    pub fn settled(&self) -> bool {
        !matches!(self, Engine::Held(Held::Checking(_)))
    }
}

/// What Windows draws with: its WebView2 runtime's version (None where it
/// has none) against `proved`, and where that holds the view `draws` makes.
/// A plain function, so that a test gives the list.
#[cfg_attr(all(not(windows), not(test)), allow(dead_code))]
pub fn windows_engine(
    runtime: Option<&str>,
    proved: &[crate::webview::ProvedRuntime],
    draws: Draws,
) -> Engine {
    match runtime {
        None => Engine::Held(Held::NoWebView2),
        Some(runtime) if crate::webview::runtime_allowed_in(proved, runtime) => {
            Engine::Proved(draws)
        }
        Some(runtime) => Engine::Held(Held::WebView2(runtime.to_string())),
    }
}

/// What keeps Linux's page out of the pane, from what `wpe` read of the
/// system (`found`, None where there is no WPE), whether WebKit's sandbox
/// check failed, the builds `proved` on the compiled list, and those
/// `kept` by this machine's own proof under the proof that runs now
/// (`proof`): None where nothing does. In the order a person can act on:
/// what is missing, then the sandbox, then the proof. A plain function, so
/// that a test gives each.
#[cfg_attr(all(not(target_os = "linux"), not(test)), allow(dead_code))]
pub fn linux_held(
    found: Option<&crate::wpe::Found>,
    sandbox_failed: bool,
    proved: &[crate::wpe::ProvedWpe],
    kept: &[crate::wpe::Kept],
    proof: &str,
) -> Option<Held> {
    let Some(found) = found else {
        return Some(Held::NoWpe);
    };
    if !found.platform {
        return Some(Held::WpeTooOld(found.version.clone()));
    }
    if found.sandbox_off {
        return Some(Held::SandboxOff);
    }
    if found.inspector {
        return Some(Held::InspectorOn);
    }
    if sandbox_failed {
        return Some(Held::SandboxFailed);
    }
    match crate::wpe::wpe_allowed(proved, kept, proof, found.hash.as_deref()) {
        true => None,
        false => Some(Held::Wpe(found.version.clone())),
    }
}

/// What the pane says of a build `linux_held` found not proved, by where
/// footplate's own proof of it stands: being checked, could not be checked
/// and why, or failed and why. A pass is None: the caller reads the kept
/// passes again, and only they let the build draw. A build with no hash is
/// no build to prove, and stays `Held::Wpe`.
#[cfg_attr(all(not(target_os = "linux"), not(test)), allow(dead_code))]
pub fn proving_held(version: &str, hashed: bool, proving: &crate::wpe::Proving) -> Option<Held> {
    use crate::wpe::{ProofEnd, Proving};
    if !hashed {
        return Some(Held::Wpe(version.to_string()));
    }
    match proving {
        Proving::Running => Some(Held::Checking(version.to_string())),
        Proving::Ended(ProofEnd::Passed) => None,
        Proving::Ended(ProofEnd::Blocked(why)) => {
            Some(Held::CheckBlocked(version.to_string(), *why))
        }
        Proving::Ended(ProofEnd::Failed(why)) => {
            Some(Held::CheckFailed(version.to_string(), why.clone()))
        }
    }
}

/// This machine's: on a Mac its macOS and WebKit build against
/// `PROVED_WEBKIT`, on Windows its WebView2 runtime against
/// `PROVED_WEBVIEW2`, on Linux its WPE build against `PROVED_WPE`,
/// elsewhere none.
#[cfg_attr(test, allow(dead_code))]
pub fn engine_here() -> Engine {
    #[cfg(target_os = "macos")]
    {
        let (macos, webkit) = crate::webview::this_mac();
        match crate::webview::web_view_allowed(&macos, &webkit) {
            true => Engine::Proved(system_draws()),
            false => Engine::Held(Held::WebKit(webkit)),
        }
    }
    #[cfg(windows)]
    {
        let runtime = crate::webview::this_runtime();
        let engine = windows_engine(
            runtime.as_deref(),
            crate::webview::PROVED_WEBVIEW2,
            system_draws(),
        );
        // The Windows close test can only wait for navigation on a
        // listed runtime. Edge updates the runner's between builds.
        #[cfg(debug_assertions)]
        if matches!(engine, Engine::Held(_)) {
            eprintln!("footplate: WebView2 unavailable for kept pages ({runtime:?})");
        }
        engine
    }
    // The sandbox check runs in a child once a run, and only where a page
    // would otherwise draw (wpe::sandbox_failed): WebKit aborts the process
    // where its sandbox cannot start, so nothing draws before it passed.
    //
    // A build neither on PROVED_WPE nor kept is proved here, once a run, in
    // a child (wpe::proof_here): while it runs the pane says so, and the
    // engine is asked again (`Engine::settled`); a pass counts once the kept
    // file, read again, lets the build draw.
    #[cfg(target_os = "linux")]
    {
        use crate::wpe;
        let found = wpe::here();
        let proof = wpe::proof_hash();
        let kept = || {
            wpe::state_folder()
                .map(|f| wpe::kept_in(&f))
                .unwrap_or_default()
        };
        let held = |kept: &[wpe::Kept]| {
            linux_held(found, false, wpe::PROVED_WPE, kept, &proof)
                .or_else(|| linux_held(found, wpe::sandbox_failed(), wpe::PROVED_WPE, kept, &proof))
        };
        let mut stands = held(&kept());
        if let (Some(Held::Wpe(version)), Some(found)) = (&stands, found)
            && found.hash.is_some()
        {
            stands = match proving_held(version, true, &wpe::proof_here()) {
                Some(held) => Some(held),
                None => held(&kept()),
            };
        }
        match stands {
            Some(held) => Engine::Held(held),
            None => Engine::Proved(linux_draws()),
        }
    }
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    Engine::None
}

/// The system's web view over the window, under the kept page's cage.
#[cfg(any(target_os = "macos", windows))]
#[cfg_attr(test, allow(dead_code))]
fn system_draws() -> Draws {
    use raw_window_handle::HasWindowHandle as _;
    Rc::new(|window, _, rect, document| {
        let handle = window.window_handle().map_err(|err| err.to_string())?;
        let view = crate::webview::WebView::new(
            handle.as_raw(),
            rect,
            crate::webview::Cage::PAGE,
            document,
        )?;
        Ok(Box::new(view) as Box<dyn Drawn>)
    })
}

/// The page painted in the pane by WPE WebKit on the page thread, under the
/// kept page's cage, at the element's size and the window's scale.
#[cfg(target_os = "linux")]
#[cfg_attr(test, allow(dead_code))]
fn linux_draws() -> Draws {
    Rc::new(|window, cx, rect, document| {
        let size = crate::wpe::Size {
            width: rect.width.round().max(1.) as u32,
            height: rect.height.round().max(1.) as u32,
            scale: f64::from(window.scale_factor()),
        };
        let view = crate::wpe::page::PageView::open(crate::webview::Cage::PAGE, document, size)?;
        let told = view.events.clone();
        let retired = LINUX_RETIRED.with(Clone::clone);
        Ok(Box::new(super::painted::Painted::new(
            view,
            told,
            retired,
            Rc::default(),
            window,
            cx,
        )) as Box<dyn Drawn>)
    })
}

#[cfg(target_os = "linux")]
thread_local! {
    /// The images of painted pages taken away, for the window to let go of
    /// (`Footplate::sync_page_view`).
    static LINUX_RETIRED: Rc<RefCell<Vec<Arc<RenderImage>>>> = Rc::default();
}

/// The images of painted pages taken away, which the window lets go of at
/// its next frame.
pub(crate) fn retired_images() -> Vec<Arc<RenderImage>> {
    #[cfg(target_os = "linux")]
    return LINUX_RETIRED.with(|retired| retired.borrow_mut().drain(..).collect());
    #[cfg(not(target_os = "linux"))]
    Vec::new()
}

#[cfg(any(target_os = "macos", windows))]
impl Drawn for crate::webview::WebView {
    fn place(&self, rect: Rect) {
        crate::webview::WebView::place(self, rect)
    }
    fn hide(&self, hidden: bool) {
        crate::webview::WebView::hide(self, hidden)
    }
    fn keys_back(&self) {
        crate::webview::WebView::keys_back(self)
    }
    fn events(&self) -> async_channel::Receiver<(Instant, Event)> {
        crate::webview::WebView::events(self)
    }
}

/// The slide or frame the next comment on each page points at, by the page.
pub(crate) type CommentOn = HashMap<String, (ViewKey, String)>;

/// The page drawn in the web view: another version or page is another view,
/// even where its file has the same bytes, so nothing carries from one to
/// the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ViewKey {
    page: String,
    note: u64,
    hash: String,
}

pub(crate) struct Live {
    key: ViewKey,
    /// Distinguishes a reload of the same version from its earlier view, so
    /// a queued event from the old view cannot reach the new one.
    instance: Rc<()>,
    /// The view, or why it could not be made or loaded.
    pub(crate) view: Result<Box<dyn Drawn>, String>,
    /// What it tells is waited on.
    heard: bool,
}

/// A version's page file, as read for the web view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Bytes {
    Asking,
    Here(Rc<Vec<u8>>),
    Failed(String),
}

/// Whether a page opens in the browser from the view that acts as
/// `view_as` (`view.as` of its `/health`; None where there is no view or
/// nothing answered), for the window's user `me`, and else the line that
/// says how it would. Only the view's own user is served the page there,
/// so the window opens none for another: an empty `as` is a view of
/// logins, or one started without `--as`, and it opens nothing.
pub(crate) fn open_gate(view_as: Option<&str>, me: &str) -> Result<(), String> {
    match view_as.unwrap_or_default() {
        "" => Err(format!(
            "Start the view with yardr web serve --as {me} to open pages"
        )),
        who if who == me => Ok(()),
        who => Err(format!("Open this as {who} in the yard's view")),
    }
}

/// The browser's address of a page at its `host` under the edge: None for
/// a row with none, and for one that is not a plain host name, so that a
/// row can name no path, port, user or scheme.
pub(crate) fn host_url(host: Option<&str>) -> Option<String> {
    let host = host?;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
    match !host.is_empty() && host.chars().all(plain) {
        true => Some(format!("https://{host}/")),
        false => None,
    }
}

/// Whether a page declares itself a deck, whose slides a browser presents.
fn is_deck(file: &BlobRef) -> bool {
    file.page_kind == "deck"
}

/// What a page file's row says of it: its name, or what it is where it has
/// none, then that it is a deck where its name does not say so, and its size.
fn file_words(file: &BlobRef) -> (String, String) {
    let size = model::size(file.bytes);
    match (file.name.as_str(), is_deck(file)) {
        ("", false) => ("Page".to_string(), size),
        ("", true) => ("Deck".to_string(), size),
        (name, false) => (name.to_string(), size),
        (name, true) => (name.to_string(), format!("Deck · {size}")),
    }
}

/// The rows newest publication first, whatever order they came in; rows
/// published at the same time keep the order the yard gave them.
pub(crate) fn newest_first(mut rows: Vec<PageRow>) -> Vec<PageRow> {
    let at = |row: &PageRow| chrono::DateTime::parse_from_rfc3339(&row.published_at).ok();
    rows.sort_by_key(|row| std::cmp::Reverse(at(row)));
    rows
}

/// The next page id when walking `rows` (already newest first) by `by`
/// from the `shown` page id, stopping at either end. With no listed page
/// shown, moving down (`by > 0`) opens the first row and moving up does
/// nothing.
pub(crate) fn step_page(rows: &[PageRow], shown: Option<&str>, by: isize) -> Option<String> {
    if rows.is_empty() || by == 0 {
        return None;
    }
    let next = match shown.and_then(|id| rows.iter().position(|row| row.id == id)) {
        Some(at) => {
            let to = at.checked_add_signed(by)?;
            if to >= rows.len() {
                return None;
            }
            to
        }
        None if by > 0 => 0,
        None => return None,
    };
    Some(rows[next].id.clone())
}

/// A page's versions: its notes that carry files, oldest first. The last is
/// the current one.
pub(crate) fn versions(page: &Bead) -> Vec<&BeadNote> {
    page.notes.iter().filter(|n| !n.files.is_empty()).collect()
}

/// A page's comments: its notes that carry no files, oldest first.
pub(crate) fn comments(page: &Bead) -> Vec<&BeadNote> {
    page.notes
        .iter()
        .filter(|n| n.files.is_empty() && !n.text.trim().is_empty())
        .collect()
}

/// Whether an event of the yard, of the kind `kind` about the bead `bead`,
/// has the sheet read the page `shown` again, and whether the list: what
/// happens to the page shown changes both, what happens to another page the
/// sheet knows (`known`), a bead just made and a page shared change the list
/// alone, and nothing else is the sheet's.
pub(crate) fn page_news(kind: &str, bead: &str, shown: Option<&str>, known: bool) -> (bool, bool) {
    if bead.is_empty() {
        return (false, false);
    }
    let here = shown == Some(bead);
    // A page shared, or no longer, is one its reader may have or not have in
    // the list from now on, whether or not it was listed before.
    let of_pages = kind == "created" || kind.starts_with("page_");
    (here, here || known || of_pages)
}

/// The version to stay on as the page is read again with nobody having
/// asked for its newest: the one shown while the page followed its newest
/// (`picked` none), where one came since, so that what is being read is not
/// taken away under the person. None leaves what is picked as it is.
pub(crate) fn stay_on(picked: Option<usize>, before: usize, after: usize) -> Option<usize> {
    (picked.is_none() && before > 0 && after > before).then_some(before)
}

/// What a slide or a frame is called: its first heading, or its id where it
/// has none.
fn anchor_words(id: &str, heading: &str) -> String {
    match heading.trim() {
        "" => id.to_string(),
        heading => heading.to_string(),
    }
}

/// Where a comment points, as the page's other views say it.
pub(crate) fn on_words(on: &PageAt) -> String {
    let place = anchor_words(&on.id, &on.heading);
    format!("On {place}, version {}", on.version)
}

/// What stands beside "Comment on" where the file has more slides or frames
/// than the yard lists.
pub(crate) fn first_words(file: &BlobRef) -> Option<String> {
    let listed = file.anchors.len();
    (file.anchors_total > listed).then(|| format!("First {listed} of {}", file.anchors_total))
}

/// Who a page is for, as its head says it: an empty originator reads as the
/// yard's operator.
pub(crate) fn for_words(originator: &str) -> String {
    match originator {
        "" => "for the yard's operator".to_string(),
        who => format!("for {who}"),
    }
}

/// Who published a version and when.
pub(crate) fn version_words(author: &str, at: &str) -> String {
    [author.to_string(), when(at, &chrono::Local::now())]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// When a page was published, as its row says it in the room it has: the
/// time today, and the day alone before (`Yesterday`, `9 Dec`). The row
/// says the rest under the pointer, and the page's versions say it whole.
fn since(at: &str, now: &chrono::DateTime<chrono::Local>) -> String {
    let day = (chrono::DateTime::parse_from_rfc3339(at).ok())
        .map(|at| at.with_timezone(&chrono::Local).date_naive());
    match day {
        Some(day) if day != now.date_naive() => model::decided_day(Some(day), now.date_naive()),
        _ => model::clock_time(at, &chrono::Local),
    }
}

/// The list as the yard last answered it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Listed {
    #[default]
    Asking,
    Rows(Vec<PageRow>),
    /// The yard refused, or did not answer: its words.
    Failed(String),
}

/// The page shown, as the yard last answered for it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Read {
    Asking,
    Here(Box<Bead>),
    /// The yard has none of that id for the window's user.
    Missing,
    Failed(String),
}

/// Who the web view acts as, as its `/health` was last asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum ViewAs {
    #[default]
    Unasked,
    /// Asked at this base address, with no answer yet.
    Asking(String),
    /// Answered at this base address: `view.as`, or None where nothing
    /// answered as a view.
    Read(String, Option<String>),
}

/// What the Pages sheet keeps beside the model, for the run of the window.
#[derive(Default)]
pub(crate) struct Pages {
    /// The sheet stands where the conversation is.
    pub(crate) open: bool,
    pub(crate) list: Listed,
    /// Where the list stands.
    pub(crate) rows: ScrollHandle,
    /// The page picked in the list; none is the first listed.
    pub(crate) picked: Option<String>,
    /// The page shown, by its id, as it was read.
    pub(crate) page: Option<(String, Read)>,
    /// The version picked among the shown page's, by its number from 1;
    /// none is the current one.
    pub(crate) version: Option<usize>,
    /// The page, and the version, stand picked because a newer one came
    /// while they were read, and not because the person picked them: opened
    /// again, the sheet shows the newest.
    pub(crate) stayed: Stayed,
    pub(crate) view_as: ViewAs,
    /// The note box under the page.
    pub(crate) comment: Option<Entity<TextareaState>>,
    /// The page whose words the note box holds. The box is one, and what is
    /// typed is one page's: it is put away and brought back as another page
    /// comes to show ([`Footplate::sync_page_draft`]).
    pub(crate) drafted: Option<String>,
    /// What was typed on each page whose words the box does not hold now,
    /// for the run of the window.
    pub(crate) drafts: HashMap<String, String>,
    /// A comment is with the yard: no second goes after it.
    pub(crate) sending: bool,
    /// Why the last comment on each page did not go, with its words still
    /// in that page's box.
    pub(crate) said: HashMap<String, String>,
    /// How often the list and a page were asked for, and the ask whose
    /// answer stands: an older one that answers later says nothing new.
    pub(crate) list_asked: (u64, u64),
    pub(crate) page_asked: (u64, u64),
    /// What the yard's events have the sheet read again.
    pub(crate) follow: Follow,
    /// The slide or frame the next comment on each page points at, by the
    /// page: its id, in the version it was chosen on. None is the whole page.
    pub(crate) comment_on: CommentOn,
    /// The "Comment on" list, where the version shown has slides or frames.
    pub(crate) comment_on_picker: Option<Picker>,
    /// That list stands open this frame: it floats over the page, and its
    /// keys are its own.
    pub(crate) choosing: bool,
    /// The page file shown in the web view, by its hash, as it was read.
    pub(crate) bytes: Option<(String, Bytes)>,
    /// The web view, where one stands: shared with the element that places
    /// it at each frame.
    pub(crate) web: Rc<RefCell<Option<Live>>>,
    /// The web view stands hidden this frame: another sheet stands, the
    /// window is out of view, or the page stopped. A painted page stays
    /// mapped under layers drawn over it.
    pub(crate) hidden: bool,
    /// The platform is not presenting this window's frames.
    pub(crate) window_hidden: bool,
    /// A painted page's element holds the keys while this is focused: a
    /// press in it focuses it, and the page hears of each change.
    pub(crate) focus: Option<FocusHandle>,
    /// A painted page's text input, as gpui's input handler.
    pub(crate) text: Option<Entity<PageText>>,
    pub(crate) focus_heard: Vec<Subscription>,
    /// The buttons pressed in a painted page and not yet let go, whose
    /// moves and releases go to the page wherever the pointer is.
    pub(crate) pressed: Rc<RefCell<Vec<u32>>>,
    /// The address the page last asked to open, and when the head came to
    /// show it; none while the head is hidden.
    pub(crate) asked: Option<(String, Option<Instant>)>,
    /// WebKit ended the page's process.
    pub(crate) stopped: bool,
    /// The foot's folds: the comments, the version's words and files, and
    /// every version ("older…").
    pub(crate) comments_open: bool,
    pub(crate) files_open: bool,
    pub(crate) versions_open: bool,
    /// A redraw is waited for while the build is being checked, so that the
    /// pane follows the check's end (`RECHECK`).
    pub(crate) rechecking: bool,
    /// How far the preedit shot has posed its page: the keys given to it,
    /// then the text in progress handed in. A debug build's alone.
    #[cfg(debug_assertions)]
    pub(crate) shot_posed: u8,
}

/// What the sheet stays on for the person who is reading it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Stayed {
    page: bool,
    version: bool,
}

/// What the yard's events have the sheet read again while it stands: at
/// most once in [`READ_INTERVAL`], whatever a burst of them asks.
#[derive(Default)]
pub(crate) struct Follow {
    page: bool,
    list: bool,
    /// When the last read an event asked for began.
    since: Option<Instant>,
    /// The next one is waited for.
    waiting: bool,
    /// The beads made while the sheet stands: one of them is a page once a
    /// version of it is noted.
    made: HashSet<String>,
}

impl Footplate {
    /// Whether the Pages sheet stands where the conversation is: it was
    /// opened, and there is a yard's own to show. One that reconnects has it
    /// stand, as Work does, with what was last read.
    pub(crate) fn pages_shown(&self) -> bool {
        self.pages.open && self.has_rows()
    }

    /// Whether the web view is hidden in this frame. A painted page is an
    /// image, so the window's layers can draw over it without hiding it;
    /// another sheet and a window the platform is not presenting still
    /// unmap it.
    pub(crate) fn page_hidden(&self) -> bool {
        let painted = (self.pages.web.borrow().as_ref())
            .is_some_and(|live| live.view.as_ref().is_ok_and(|view| view.painted()));
        !self.pages_shown()
            || (self.page_layer() && !painted)
            || self.pages.stopped
            || self.pages.window_hidden
    }

    /// Shows the Pages sheet where the conversation is, or what was open
    /// again. Opening it reads the list and asks the web view who it acts
    /// as; one sheet stands at a time, so the settings and the Yard view
    /// shut.
    pub(crate) fn toggle_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_search(window, cx);
        self.shut_menu();
        let opening = !self.pages_shown();
        if opening && (self.model.is_none() || self.down.is_some()) {
            return;
        }
        self.pages.open = opening;
        self.home_open = false;
        self.settings_open = false;
        self.agents_open = false;
        self.sheet_changed(cx);
        if opening {
            let stayed = std::mem::take(&mut self.pages.stayed);
            if stayed.page {
                self.pages.picked = None;
            }
            if stayed.page || stayed.version {
                self.pages.version = None;
            }
            self.pages_box(window, cx);
            self.read_pages(cx);
            self.pages.view_as = ViewAs::Unasked;
            self.ask_view_as(cx);
        }
        let focus = match self.model.as_ref().and_then(|m| m.selected_conversation()) {
            Some(_) if !self.sheet_open() => self.line.focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Reads the list where the sheet came to show with none asked for: in
    /// another yard than it was opened in, or as the window starts. Called as
    /// each frame starts; a yard that is away is asked once it answers.
    pub(crate) fn sync_pages(&mut self, cx: &mut Context<Self>) {
        if self.pages_shown() && self.down.is_none() && self.pages.list_asked.0 == 0 {
            self.read_pages(cx);
            self.ask_view_as(cx);
        }
    }

    /// Makes the note box under the page, where the sheet stands and has
    /// none yet: as the sheet opens, and as a frame is drawn, since a shot
    /// opens the sheet with no window at hand.
    pub(crate) fn pages_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pages.open && self.pages.focus.is_none() {
            let focus = cx.focus_handle();
            let told = |focused: bool| {
                move |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
                    if let Some(Live { view: Ok(view), .. }) = this.pages.web.borrow().as_ref()
                        && view.painted()
                    {
                        view.input(crate::wpe::Input::Focus(focused));
                    }
                }
            };
            self.pages.focus_heard = vec![
                cx.on_focus(&focus, window, told(true)),
                cx.on_blur(&focus, window, told(false)),
            ];
            let web = self.pages.web.clone();
            self.pages.text = Some(cx.new(|_| PageText { web, marked: None }));
            self.pages.focus = Some(focus);
        }
        if !self.pages.open || self.pages.comment.is_some() {
            return;
        }
        let comment = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 6)
                .submit_on_enter(true)
                .placeholder("Comment on this page…")
        });
        cx.subscribe_in(
            &comment,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.send_comment(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        self.pages.comment = Some(comment);
    }

    /// Has the note box hold the words of the page shown, at the start of
    /// each frame: whatever brought another page to show, what was typed on
    /// the one before is put away as its own, and what was typed on this one
    /// stands again.
    pub(crate) fn sync_page_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.pages.comment.clone() else {
            return;
        };
        let shown = self.page_shown();
        if self.pages.drafted == shown {
            return;
        }
        let typed = field.read(cx).value().to_string();
        if let Some(before) = self.pages.drafted.take()
            && !typed.trim().is_empty()
        {
            self.pages.drafts.insert(before, typed);
        }
        let words = (shown.as_ref())
            .and_then(|id| self.pages.drafts.remove(id))
            .unwrap_or_default();
        self.pages.drafted = shown;
        field.update(cx, |field, cx| field.set_value(words, window, cx));
    }

    /// The comments typed on the open yard's pages and not sent, by page: the
    /// one in the note box and those put away for other pages.
    pub(crate) fn page_drafts(&self, cx: &App) -> HashMap<String, String> {
        let mut drafts = self.pages.drafts.clone();
        if let (Some(id), Some(field)) = (&self.pages.drafted, &self.pages.comment) {
            let typed = field.read(cx).value().to_string();
            if !typed.trim().is_empty() {
                drafts.insert(id.clone(), typed);
            }
        }
        drafts
    }

    /// Reads the list again, and the page shown with it.
    pub(crate) fn read_pages(&mut self, cx: &mut Context<Self>) {
        if matches!(self.pages.list, Listed::Failed(_)) {
            self.pages.list = Listed::Asking;
        }
        // A page's file that could not be read is asked for again too.
        if matches!(self.pages.bytes, Some((_, Bytes::Failed(_)))) {
            self.pages.bytes = None;
        }
        self.read_list(false, cx);
        if let Some((id, _)) = self.pages.page.clone() {
            self.read_page(id, false, cx);
        }
    }

    /// Reads the list. `heard` where an event of the yard asked for it and
    /// not the person: the page being read stays the one shown, though a
    /// newer one now heads the list, and a read that fails leaves the list
    /// that stands.
    fn read_list(&mut self, heard: bool, cx: &mut Context<Self>) {
        self.pages.list_asked.0 += 1;
        let asked = self.pages.list_asked.0;
        self.ask(
            cx,
            |client, me| client.pages(me),
            move |this, answer, cx| {
                if asked < this.pages.list_asked.1 {
                    return;
                }
                let stands = matches!(this.pages.list, Listed::Rows(_));
                let list = match answer {
                    Ok(rows) => Listed::Rows(newest_first(rows)),
                    Err(_) if heard && stands => return,
                    Err(err) => Listed::Failed(err.to_string()),
                };
                if heard && let Some(id) = this.page_shown() {
                    this.pages.stayed.page |= this.pages.picked.is_none();
                    this.pages.picked = Some(id);
                }
                this.pages.list_asked.1 = asked;
                this.pages.list = list;
                if let Some(id) = this.page_shown() {
                    let stale = this.pages.page.as_ref().is_none_or(|(at, _)| at != &id);
                    if stale {
                        this.read_page(id, false, cx);
                    }
                }
                cx.notify();
            },
        );
    }

    /// An event of the yard while the sheet stands: what it changes of the
    /// pages is read again, so that a new page, a new version and an answer
    /// to a comment show by themselves.
    pub(crate) fn pages_hear(&mut self, event: &YardEvent, cx: &mut Context<Self>) {
        if !self.pages_shown() {
            return;
        }
        let bead = event.bead.as_str();
        let listed = match &self.pages.list {
            Listed::Rows(rows) => rows.iter().any(|row| row.id == bead),
            _ => false,
        };
        let known = listed || (event.kind == "noted" && self.pages.follow.made.contains(bead));
        let (page, list) = page_news(&event.kind, bead, self.page_shown().as_deref(), known);
        if event.kind == "created" && !bead.is_empty() {
            self.pages.follow.made.insert(bead.to_string());
        }
        self.pages_follow(page, list, cx);
    }

    /// Reads the page shown (`page`) and the list (`list`) again with nobody
    /// having asked: at once where the last such read began a
    /// [`READ_INTERVAL`] ago, else once that is over, one read for all that
    /// was asked meanwhile.
    pub(crate) fn pages_follow(&mut self, page: bool, list: bool, cx: &mut Context<Self>) {
        let now = (self.means.now)();
        let follow = &mut self.pages.follow;
        follow.page |= page;
        follow.list |= list;
        if follow.waiting || !(follow.page || follow.list) {
            return;
        }
        let gone = follow.since.map(|at| now.saturating_duration_since(at));
        match gone.and_then(|gone| READ_INTERVAL.checked_sub(gone)) {
            Some(left) if !left.is_zero() => {
                follow.waiting = true;
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(left).await;
                    this.update(cx, |this, cx| {
                        this.pages.follow.waiting = false;
                        this.pages_followed(cx);
                    })
                    .ok();
                })
                .detach();
            }
            _ => self.pages_followed(cx),
        }
    }

    /// The yard answers again: the sheet missed what it said of its pages
    /// meanwhile, and a page's file it could not give while it was away is
    /// asked for again, as a picture is.
    pub(crate) fn pages_resumed(&mut self, cx: &mut Context<Self>) {
        if matches!(self.pages.bytes, Some((_, Bytes::Failed(_)))) {
            self.pages.bytes = None;
        }
        self.pages_follow(true, true, cx);
    }

    /// Makes the reads the events asked for. A sheet shut meanwhile reads
    /// all of it as it opens again.
    fn pages_followed(&mut self, cx: &mut Context<Self>) {
        let (page, list) = (
            std::mem::take(&mut self.pages.follow.page),
            std::mem::take(&mut self.pages.follow.list),
        );
        if !self.pages_shown() || !(page || list) {
            return;
        }
        self.pages.follow.since = Some((self.means.now)());
        if list {
            self.read_list(true, cx);
        }
        if page && let Some(id) = self.page_shown() {
            self.read_page(id, true, cx);
        }
    }

    /// The id of the page the sheet shows: the one picked, else the first
    /// listed.
    pub(crate) fn page_shown(&self) -> Option<String> {
        if let Some(picked) = &self.pages.picked {
            return Some(picked.clone());
        }
        match &self.pages.list {
            Listed::Rows(rows) => rows.first().map(|row| row.id.clone()),
            _ => None,
        }
    }

    /// Shows the page `id` beside the list, whether or not the list holds
    /// it, and reads it: one the yard does not answer for the window's user
    /// shows as missing.
    pub(crate) fn open_page(&mut self, id: String, cx: &mut Context<Self>) {
        self.screen_open = None;
        let stayed = std::mem::take(&mut self.pages.stayed);
        if self.pages.picked.as_ref() != Some(&id) || stayed.version {
            self.pages.version = None;
        }
        self.pages.picked = Some(id.clone());
        self.read_page(id, false, cx);
        cx.notify();
    }

    /// Reads the page `id` as the window's user may: the yard answers one
    /// they may not read as missing. `heard` where the person did not ask to
    /// see it: an event of the yard did, or a comment that went. The version
    /// being read then stays, though a newer one came, and a read that fails
    /// leaves the page that stands.
    fn read_page(&mut self, id: String, heard: bool, cx: &mut Context<Self>) {
        let here = matches!(&self.pages.page, Some((at, Read::Here(_))) if at == &id);
        if !here {
            self.pages.page = Some((id.clone(), Read::Asking));
        }
        self.pages.page_asked.0 += 1;
        let number = self.pages.page_asked.0;
        let asked = id.clone();
        self.ask(
            cx,
            move |client, me| client.page(&asked, me),
            move |this, answer, cx| {
                if this.page_shown().as_ref() != Some(&id) || number < this.pages.page_asked.1 {
                    return;
                }
                let before = this.page_read().map(|page| versions(page).len());
                let read = match answer {
                    Ok(bead) => Read::Here(Box::new(bead)),
                    Err(err) if err.not_found() => Read::Missing,
                    Err(_) if heard && before.is_some() => return,
                    Err(err) => Read::Failed(err.to_string()),
                };
                if let (true, Some(before), Read::Here(page)) = (heard, before, &read)
                    && let Some(n) = stay_on(this.pages.version, before, versions(page).len())
                {
                    this.pages.version = Some(n);
                    this.pages.stayed.version = true;
                }
                this.pages.page_asked.1 = number;
                this.pages.page = Some((id, read));
                this.page_pictures(cx);
                cx.notify();
            },
        );
    }

    /// The page shown, where it was read.
    fn page_read(&self) -> Option<&Bead> {
        let id = self.page_shown()?;
        match &self.pages.page {
            Some((at, Read::Here(bead))) if at == &id => Some(bead),
            _ => None,
        }
    }

    /// The version shown of the page `page`: the one picked, else the
    /// current, with its number from 1.
    fn version_shown<'a>(&self, page: &'a Bead) -> Option<(usize, &'a BeadNote)> {
        let all = versions(page);
        let n = self
            .pages
            .version
            .filter(|n| (1..=all.len()).contains(n))
            .unwrap_or(all.len());
        all.get(n.checked_sub(1)?).map(|note| (n, *note))
    }

    /// Shows the version `n` of the shown page.
    pub(crate) fn pick_version(&mut self, n: usize, cx: &mut Context<Self>) {
        self.pages.version = Some(n);
        self.pages.stayed.version = false;
        self.page_pictures(cx);
        cx.notify();
    }

    /// Asks the yard for the images of the version shown it was not asked
    /// for yet, as a note's are, and the web view whether it answers, which
    /// a file's Open goes by.
    fn page_pictures(&mut self, cx: &mut Context<Self>) {
        let hashes: Vec<String> = self
            .page_read()
            .and_then(|page| self.version_shown(page))
            .map(|(_, note)| {
                note.files
                    .iter()
                    .filter(|file| model::is_image(file) && file.not_taken.is_empty())
                    .map(|file| file.hash.clone())
                    .filter(|hash| !self.images.contains_key(hash))
                    .collect()
            })
            .unwrap_or_default();
        for hash in hashes {
            self.fetch_picture(hash, PICTURE_ASKS, cx);
        }
        self.view_probe(cx);
    }

    /// Asks the web view at the shown yard's base address who it acts as,
    /// once for each address. Off the window's thread, as a call; where the
    /// yard has no view nothing is asked.
    pub(crate) fn ask_view_as(&mut self, cx: &mut Context<Self>) {
        let Some(base) = self.view_base() else {
            return;
        };
        match &self.pages.view_as {
            ViewAs::Asking(at) | ViewAs::Read(at, _) if at == &base => return,
            _ => {}
        }
        // The shots pose a view that acts as the window's own user, or as
        // the user the shot names, with no view to ask. A debug build's alone.
        #[cfg(debug_assertions)]
        if let Some(acts_as) = shot_view_as() {
            self.pages.view_as = ViewAs::Read(base, Some(acts_as));
            return;
        }
        self.pages.view_as = ViewAs::Asking(base.clone());
        cx.spawn(async move |this, cx| {
            let asked = base.clone();
            let acts_as = cx
                .background_executor()
                .spawn(async move { super::rail::acts_as(&Address::parse_view(&asked).ok()?) })
                .await;
            this.update(cx, |this, cx| {
                if matches!(&this.pages.view_as, ViewAs::Asking(at) if at == &base) {
                    this.pages.view_as = ViewAs::Read(base, acts_as);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Whether a page opens now, and else the line that says how it would:
    /// none while the view is asked.
    pub(crate) fn page_gate(&self) -> Option<Result<(), String>> {
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let Some(base) = self.view_base() else {
            return Some(open_gate(None, me));
        };
        match &self.pages.view_as {
            ViewAs::Read(at, acts_as) if at == &base => Some(open_gate(acts_as.as_deref(), me)),
            _ => None,
        }
    }

    /// The browser's URL for the page file `hash` on the web view: the
    /// inert page at `/blobs/<hash>`, never the run base's. None where the
    /// gate holds it, and for a hash that is no hex.
    pub(crate) fn page_open_url(&self, hash: &str) -> Option<String> {
        self.page_gate()?.ok()?;
        Address::parse_view(&self.view_base()?).ok()?.page_url(hash)
    }

    /// The address of the page `id` at its host under the edge, where its
    /// row has one.
    pub(crate) fn page_host_url(&self, id: &str) -> Option<String> {
        match &self.pages.list {
            Listed::Rows(rows) => host_url(rows.iter().find(|row| row.id == id)?.host.as_deref()),
            _ => None,
        }
    }

    /// Opens the selected page at its edge host, where its Pages row has one.
    pub(crate) fn open_page_host(&self, cx: &mut Context<Self>) {
        let Some(id) = self.page_shown() else {
            return;
        };
        let Some(url) = self.page_host_url(&id) else {
            return;
        };
        (self.means.open)(&url, cx);
    }

    /// Keeps the "Comment on" list in step with the page file shown, at the
    /// start of each frame: the whole page, then the file's slides or
    /// frames. A choice made on another version goes back to the whole
    /// page, since the same id may name something else there.
    pub(crate) fn sync_comment_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.choosing = false;
        if !self.pages_shown() || self.page_read().is_none() {
            return;
        }
        let shown = self.page_file();
        let key = shown.as_ref().map(|(key, _)| key);
        if let Some(page) = self.page_shown() {
            (self.pages.comment_on).retain(|at, (on, _)| at != &page || Some(&*on) == key);
        }
        let Some((_, file)) = shown.filter(|(_, file)| !file.anchors.is_empty()) else {
            self.pages.comment_on_picker = None;
            return;
        };
        #[cfg(debug_assertions)]
        self.shot_comment_on();
        let whole = Choice::new("", "The Whole Page", "page on the whole page");
        let items: Vec<Choice> = std::iter::once(whole)
            .chain(file.anchors.iter().map(|PageAnchor { id, heading }| {
                Choice::new(id, anchor_words(id, heading), format!("page on {id}"))
            }))
            .collect();
        let chosen = (self.page_shown())
            .and_then(|page| self.pages.comment_on.get(&page))
            .map(|(_, id)| id.clone())
            .unwrap_or_default();
        let make = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            let picker = Picker::new(
                searchable,
                |this, id, window, cx| this.pick_comment_on(id, window, cx),
                window,
                cx,
            );
            picker.on_open(|_, cx| cx.notify(), cx);
            picker
        };
        let mut picker = (self.pages.comment_on_picker.take())
            .unwrap_or_else(|| make(items.len() > SEARCH_AT, window, cx));
        picker.sync(items, &chosen, make, window, cx);
        // The shot holds the list open so it shows how the choices float
        // over a native page. The same key and the same Select open it.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("pages-comment-on")
            && self.pages.shot_posed == 1
        {
            picker.open_later(window, cx);
            self.pages.shot_posed = 2;
        }
        self.pages.choosing = picker.is_open(cx);
        self.pages.comment_on_picker = Some(picker);
    }

    /// Points the next comment at the slide or frame `id` of the version
    /// shown, or at the whole page where it is empty, and gives the note box
    /// the keys, since the words come next.
    fn pick_comment_on(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((key, _)) = self.page_file() {
            let page = key.page.clone();
            match id.is_empty() {
                true => self.pages.comment_on.remove(&page),
                false => self.pages.comment_on.insert(page, (key, id)),
            };
        }
        if let Some(field) = &self.pages.comment {
            window.focus(&field.focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// What the "Comment on" field shows chosen, by its id, empty for the
    /// whole page; none where there is no field.
    #[cfg(test)]
    pub(crate) fn comment_on_shown(&self, cx: &App) -> Option<String> {
        let picker = self.pages.comment_on_picker.as_ref()?;
        picker.state.read(cx).selected_value().cloned()
    }

    /// Opens the "Comment on" list, where one stands (`a`).
    pub(crate) fn open_comment_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(picker) = self.pages.comment_on_picker.as_ref()
            && self.pages_shown()
        {
            picker.open_later(window, cx);
        }
    }

    /// The comment-on shot stands with the comments open and a frame
    /// chosen, as a person leaves it before typing. Once. A debug build's
    /// alone.
    #[cfg(debug_assertions)]
    fn shot_comment_on(&mut self) {
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("pages-comment-on")
            && self.pages.shot_posed == 0
        {
            self.pages.shot_posed = 1;
            self.pages.comments_open = true;
            if let Some((key, file)) = self.page_file()
                && let Some(frame) = file.anchors.get(1)
            {
                (self.pages.comment_on).insert(key.page.clone(), (key, frame.id.clone()));
            }
        }
    }

    /// Sends what the note box holds as a comment on the page shown: one
    /// note with no files, or on the slide or frame chosen in "Comment on".
    /// The yard takes it to whoever published the page. What it refuses stays
    /// in that page's box, with its words under it and the choice kept, and
    /// is told of in the toast where the person has gone on to another page,
    /// place or yard.
    /// What it took leaves the box where it still stands there: words typed
    /// since, on this page or another, stay.
    pub(crate) fn send_comment(&mut self, cx: &mut Context<Self>) {
        let Some(field) = self.pages.comment.clone() else {
            return;
        };
        let words = field.read(cx).value().trim().to_string();
        let Some((id, title)) = self
            .page_read()
            .map(|page| (page.id.clone(), page.title.clone()))
        else {
            return;
        };
        if words.is_empty() || self.pages.sending {
            return;
        }
        self.pages.sending = true;
        self.pages.said.remove(&id);
        let (bead, text) = (id.clone(), words.clone());
        let on = self.pages.comment_on.get(&id).cloned();
        let sent_on = on.clone();
        let (opening, session) = (self.opening, self.session);
        self.ask_in(
            session,
            cx,
            move |client, me| match &on {
                Some((at, anchor)) => client.comment_page(&bead, &text, &at.hash, anchor, me),
                None => client.add_note(&bead, &text, me, &[]),
            },
            move |this, answer, cx| {
                // Another yard was opened since: this one's pages were let go
                // of with it, and what it refused is told of in the toast.
                let here = this.opening == opening;
                let unseen =
                    !here || !this.pages.open || this.page_shown().as_deref() != Some(id.as_str());
                if unseen && let Err(err) = &answer {
                    let said = format!("Your comment on {title} was not sent: {err}");
                    this.notice_in(session, said, cx);
                }
                // Another yard is open: the comment that went does not come
                // back as one not sent, and one refused is kept.
                if this.session != session {
                    let held = (this.held.iter_mut()).find(|(_, held)| held.session == session);
                    let Some((yard, held)) = held else {
                        return;
                    };
                    held.commenting = false;
                    if answer.is_ok()
                        && let Some(on) = this.kept_comment_on.get_mut(yard)
                        && on.get(&id) == sent_on.as_ref()
                    {
                        on.remove(&id);
                    }
                    if answer.is_ok()
                        && let Some(kept) = this.kept_page_drafts.get_mut(yard)
                    {
                        kept.retain(|at, text| at != &id || text.trim() != words);
                        if kept.is_empty() {
                            this.kept_page_drafts.remove(yard);
                        }
                    }
                    return;
                }
                this.pages.sending = false;
                match answer {
                    Ok(()) => {
                        // Another choice made since is for the next comment.
                        if this.pages.comment_on.get(&id) == sent_on.as_ref() {
                            this.pages.comment_on.remove(&id);
                        }
                        match (this.pages.drafted == Some(id.clone()), &this.pages.comment) {
                            (true, Some(field)) => {
                                if field.read(cx).value().trim() == words {
                                    let field = field.clone();
                                    set_textarea_value(this.handle, &field, String::new(), cx);
                                }
                            }
                            _ => {
                                (this.pages.drafts)
                                    .retain(|at, text| at != &id || text.trim() != words);
                            }
                        }
                        if this.page_shown().as_ref() == Some(&id) {
                            this.read_page(id, true, cx);
                        }
                    }
                    Err(err) => {
                        this.pages.said.insert(id, format!("not sent: {err}"));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// The page file of the version shown, where it has one the yard took.
    fn page_file(&self) -> Option<(ViewKey, BlobRef)> {
        let page = self.page_read()?;
        let (_, note) = self.version_shown(page)?;
        let file = note
            .files
            .iter()
            .find(|file| model::is_page(file) && file.not_taken.is_empty())
            .cloned()?;
        Some((
            ViewKey {
                page: page.id.clone(),
                note: note.seq,
                hash: file.hash.clone(),
            },
            file,
        ))
    }

    /// Whether a layer of the window's stands where the page would draw:
    /// a native view stands over everything gpui draws in its rectangle,
    /// so the page is hidden under any of them.
    fn page_layer(&self) -> bool {
        self.switching.is_some()
            || self.going.is_some()
            || self.image_open.is_some()
            || self.picture_menu.is_some()
            || self.screen_open.is_some()
            || self.show_keys
            || self.about.is_some()
            || self.form_over()
            || self.feedback.is_some()
            || self.search.is_some()
            || self
                .dialog_left
                .upgrade()
                .is_some_and(|left| left.borrow().is_some())
            || self.providers_menu.is_some()
            || self.open_menu.is_some()
            || self.usage_shown()
            || self.app_menu.is_open()
            || self.pages.choosing
    }

    /// Keeps the web view in step with the pane, at the start of each
    /// frame: a page or version other than the one it draws takes it away,
    /// the version's page file is read where it was not, and the view is
    /// hidden while the sheet or window is hidden, a layer stands over a
    /// native view, or the page stopped, and shown again after. What a view
    /// tells is waited on from when it stands.
    pub(crate) fn sync_page_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for image in retired_images() {
            let _ = window.drop_image(image);
        }
        self.pages.window_hidden = !window.is_visible();
        let engine = (self.means.web)();
        if !engine.settled() && self.pages_shown() && !self.pages.rechecking {
            self.pages.rechecking = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(RECHECK).await;
                this.update(cx, |view, cx| {
                    view.pages.rechecking = false;
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        if !matches!(engine, Engine::Proved(_)) {
            return;
        }
        let chosen = self.page_file().map(|(key, _)| key);
        let live = (self.pages.web.borrow().as_ref()).map(|live| live.key.clone());
        if live.is_some() && live != chosen {
            self.drop_page_view();
        }
        if let Some(hash) = chosen.as_ref().map(|key| key.hash.clone())
            && self.pages.bytes.as_ref().is_none_or(|(at, _)| at != &hash)
        {
            self.read_page_bytes(hash, cx);
        }
        // The address must stand in the visible head for a second. A page
        // may ask while a sheet, layer or hidden window hides that head;
        // start the hold when it comes back, and restart it when interrupted.
        let head_visible = self.pages_shown() && !self.page_layer() && !self.pages.window_hidden;
        let mut start_hold = false;
        if let Some((_, since)) = &mut self.pages.asked {
            if head_visible {
                if since.is_none() {
                    *since = Some((self.means.now)());
                    start_hold = true;
                }
            } else {
                *since = None;
            }
        }
        if start_hold {
            self.page_asked_timer(cx);
        }
        #[cfg(debug_assertions)]
        self.shot_preedit(window, cx);
        self.pages.hidden = self.page_hidden();
        let mut web = self.pages.web.borrow_mut();
        let Some(live) = web.as_mut() else {
            return;
        };
        let Ok(view) = &live.view else {
            return;
        };
        view.hide(self.pages.hidden);
        if !live.heard {
            live.heard = true;
            let (events, key, instance) = (view.events(), live.key.clone(), live.instance.clone());
            cx.spawn(async move |this, cx| {
                while let Ok((_, event)) = events.recv().await {
                    let told =
                        this.update(cx, |this, cx| this.page_told(&key, &instance, event, cx));
                    if told.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    /// The preedit shot poses what a person typing through an input method
    /// leaves: the painted page given the keys, as a press in it gives them,
    /// then, once the page has said where its field's caret stands, a text
    /// in progress handed to the page's input handler as gpui hands it, its
    /// last syllable the part the input method selects. Once. A debug
    /// build's alone.
    #[cfg(debug_assertions)]
    fn shot_preedit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::env::var("FOOTPLATE_SHOT").as_deref() != Ok("pages-preedit") {
            return;
        }
        let (painted, caret) = match self.pages.web.borrow().as_ref() {
            Some(Live { view: Ok(view), .. }) => (view.painted(), view.caret().is_some()),
            _ => return,
        };
        let (Some(focus), Some(text)) = (self.pages.focus.clone(), self.pages.text.clone()) else {
            return;
        };
        match self.pages.shot_posed {
            0 if painted => {
                window.focus(&focus, cx);
                self.pages.shot_posed = 1;
            }
            1 if caret => {
                text.update(cx, |text, cx| {
                    text.replace_and_mark_text_in_range(None, "nǐhǎo", Some(2..5), window, cx)
                });
                self.pages.shot_posed = 2;
            }
            _ => {}
        }
    }

    /// Takes the web view away, with what its page asked and whether it
    /// stopped.
    pub(super) fn drop_page_view(&mut self) {
        self.pages.web.borrow_mut().take();
        self.pages.asked = None;
        self.pages.stopped = false;
    }

    /// Reads the page file `hash` for the web view, as any file is read.
    fn read_page_bytes(&mut self, hash: String, cx: &mut Context<Self>) {
        self.pages.bytes = Some((hash.clone(), Bytes::Asking));
        let asked = hash.clone();
        self.ask(
            cx,
            move |client, _| client.blob(&asked),
            move |this, answer, cx| {
                if this.pages.bytes.as_ref().is_none_or(|(at, _)| at != &hash) {
                    return;
                }
                let bytes = match answer {
                    Ok(Some(bytes)) => Bytes::Here(Rc::new(bytes)),
                    Ok(None) => Bytes::Failed(PAGE_GONE.to_string()),
                    Err(err) => Bytes::Failed(err.to_string()),
                };
                this.pages.bytes = Some((hash, bytes));
                cx.notify();
            },
        );
    }

    /// What the web view for `key` told, where that page and version still
    /// stand: an address the page asked to open stands in the head from
    /// now, replacing any before it, and the button that opens it takes a
    /// press once it has stood `ASK_HOLD`; the page stopped; or the cage
    /// could not be set up, and nothing was loaded.
    fn page_told(
        &mut self,
        key: &ViewKey,
        instance: &Rc<()>,
        event: Event,
        cx: &mut Context<Self>,
    ) {
        let head_visible = self.pages_shown() && !self.page_layer() && !self.pages.window_hidden;
        let now = (self.means.now)();
        let mut web = self.pages.web.borrow_mut();
        let Some(live) = web
            .as_mut()
            .filter(|live| &live.key == key && Rc::ptr_eq(&live.instance, instance))
        else {
            return;
        };
        let mut start_hold = false;
        match event {
            Event::Asked(address) => {
                let shown_at = head_visible.then_some(now);
                self.pages.asked = Some((address, shown_at));
                start_hold = shown_at.is_some();
            }
            Event::Stopped => self.pages.stopped = true,
            Event::Failed(why) => live.view = Err(why),
        }
        drop(web);
        if start_hold {
            self.page_asked_timer(cx);
        }
        cx.notify();
    }

    /// Redraws the Open in browser button once the address has stood for a
    /// second in the head.
    fn page_asked_timer(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ASK_HOLD).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
    }

    /// Open in browser: hands the system the address the head shows, once
    /// it has stood `ASK_HOLD`, and only then. The one way a page's address
    /// leaves the web view.
    pub(crate) fn open_asked(&mut self, cx: &mut Context<Self>) {
        let Some((address, Some(at))) = self.pages.asked.clone() else {
            return;
        };
        if !ask_ready(at, (self.means.now)()) {
            return;
        }
        self.pages.asked = None;
        (self.means.open)(&address, cx);
        cx.notify();
    }

    /// Dismiss: the address asked for goes, unopened.
    pub(crate) fn dismiss_asked(&mut self, cx: &mut Context<Self>) {
        if self.pages.asked.take().is_some() {
            cx.notify();
        }
    }

    /// Whether the page shown stopped, or could not be drawn or read: it
    /// can be drawn again.
    pub(crate) fn page_broken(&self) -> bool {
        self.pages.stopped
            || matches!(self.pages.web.borrow().as_ref(), Some(live) if live.view.is_err())
            || self.page_unread()
    }

    /// Whether the file of the version shown could not be read.
    fn page_unread(&self) -> bool {
        match &self.pages.bytes {
            Some((at, Bytes::Failed(_))) => {
                (self.page_file()).is_some_and(|(key, _)| &key.hash == at)
            }
            _ => false,
        }
    }

    /// Reload: the page drawn again in a new web view, where it stopped or
    /// could not be drawn, or its file read again where it could not be.
    pub(crate) fn reload_page(&mut self, cx: &mut Context<Self>) {
        if self.page_broken() {
            if self.page_unread() {
                self.pages.bytes = None;
            }
            self.drop_page_view();
            cx.notify();
        }
    }

    /// Hands the keyboard back to the window from the page, on a press
    /// anywhere gpui draws: a press in the page is the web view's own.
    pub(crate) fn page_keys_back(&self) {
        if let Some(Live { view: Ok(view), .. }) = self.pages.web.borrow().as_ref() {
            view.keys_back();
        }
    }

    /// Walks the Pages sheet's list (`by` -1 for the row above, 1 for the
    /// row below) and opens the reached page, stopping at either end.
    pub(crate) fn step_pages(&mut self, by: isize, cx: &mut Context<Self>) {
        if !self.pages_shown() {
            return;
        }
        let Listed::Rows(rows) = &self.pages.list else {
            return;
        };
        if let Some(id) = step_page(rows, self.page_shown().as_deref(), by) {
            self.open_page(id, cx);
            self.row_to.set(true);
        }
    }

    /// Shows the version before the shown one (`by` -1) or after it (1),
    /// where the Pages sheet is shown and the page has more than one
    /// version, stopping at either end.
    pub(crate) fn step_version(&mut self, by: isize, cx: &mut Context<Self>) {
        if !self.pages_shown() {
            return;
        }
        let Some(page) = self.page_read() else {
            return;
        };
        let count = versions(page).len();
        if count <= 1 {
            return;
        }
        let Some((n, _)) = self.version_shown(page) else {
            return;
        };
        let to = n as isize + by;
        if (1..=count as isize).contains(&to) {
            self.pick_version(to as usize, cx);
        }
    }

    /// Opens or shuts a fold of the foot: the comments (`c`), the version's
    /// words and files (`f`), or every version ("older…").
    pub(crate) fn fold_comments(&mut self, cx: &mut Context<Self>) {
        self.pages.comments_open = !self.pages.comments_open;
        cx.notify();
    }

    pub(crate) fn fold_files(&mut self, cx: &mut Context<Self>) {
        self.pages.files_open = !self.pages.files_open;
        cx.notify();
    }

    pub(crate) fn fold_versions(&mut self, cx: &mut Context<Self>) {
        self.pages.versions_open = !self.pages.versions_open;
        cx.notify();
    }

    /// The rail's Pages, over the Yard: its word alone, as the Yard's is,
    /// for a window whose yard answers.
    pub(crate) fn pages_tile(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let live = self.pages_open_here();
        let tip = tip_of("Pages", Some(spell("secondary-shift-p", MAC)));
        rail_tile(
            "pages tile",
            file_glyph(RAIL_GLYPH, tile_ink(live, palette)).into_any_element(),
            "Pages",
            self.pages_shown(),
            live,
            None,
            match live {
                true => tip,
                false => tip.help(RAIL_AWAY),
            },
            palette,
        )
        .when(live, |tile| {
            tile.on_click(cx.listener(|this, _, window, cx| this.toggle_pages(window, cx)))
        })
    }

    /// Whether the Pages can be opened: a yard answers, and its first run is
    /// over.
    pub(crate) fn pages_open_here(&self) -> bool {
        self.model.is_some() && self.down.is_none() && self.first_run.is_none()
    }

    /// The sheet: the list column, and the page shown beside it.
    pub(crate) fn pages_view(
        &self,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        vec![
            self.pages_column(palette, top, window, cx),
            self.page_pane(palette, window, cx).into_any_element(),
        ]
    }

    /// The sheet's list column alone.
    pub(crate) fn pages_column(
        &self,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = self.pages_list(palette, cx);
        self.column_sized(AGENTS_LIST, list, palette, top, window, cx)
            .into_any_element()
    }

    /// The list column's body: a row for each page, newest first, its title
    /// over who published it and when, `shared` between them where it is;
    /// the page shown filled. A list with no pages is the pane's to say.
    fn pages_list(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let shown = self.page_shown();
        // What stands in the rows' place starts where their words do.
        let said = |line: Div| {
            div()
                .mx(px(LIST_INSET))
                .px_3()
                .py_2()
                .text_size(rems(TYPE_BODY))
                .child(line)
        };
        let body = div()
            .id("pages rows")
            .debug_selector(|| "pages rows".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.pages.rows)
            .py_1();
        let body = match &self.pages.list {
            Listed::Asking => body.child(said(words(
                "pages asking",
                "Reading the pages…".to_string(),
                palette,
            ))),
            Listed::Failed(why) => body.child(said(read_failed(
                "pages failed",
                "The pages could not be read.",
                why,
                button_bezel("pages again", "Try Again").on_click(cx.listener(|this, _, _, cx| {
                    this.read_pages(cx);
                    cx.notify();
                })),
                palette,
            ))),
            Listed::Rows(rows) => {
                let now = chrono::Local::now();
                body.children(rows.iter().enumerate().map(|(at, row)| {
                    let id = row.id.clone();
                    let selector = format!("page row {}", row.id);
                    let chosen = shown.as_ref() == Some(&row.id);
                    tipped_row(
                        row_shell(selector.clone(), chosen, palette),
                        &selector,
                        tip_words(row.title.clone())
                            .help(version_words(&row.author, &row.published_at)),
                    )
                    .min_h(px(ROW_TWO))
                    .children(self.row_in_view_of(&self.pages.rows, chosen, at == 0))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_page(id.clone(), cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(rems(TYPE_LABEL))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .min_w_0()
                                    .truncate()
                                    .child(row.title.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                meta_line(row.author.clone(), palette)
                                                    .min_w_0()
                                                    .truncate(),
                                            )
                                            .when(row.shared, |el| {
                                                let id = row.id.clone();
                                                el.child(
                                                    meta_line("· shared".to_string(), palette)
                                                        .debug_selector(move || {
                                                            format!("page shared {id}")
                                                        })
                                                        .flex_none(),
                                                )
                                            }),
                                    )
                                    .child(
                                        meta_line(since(&row.published_at, &now), palette)
                                            .flex_none(),
                                    ),
                            ),
                    )
                }))
            }
        };
        scrolls(body, &self.pages.rows)
    }

    /// The page shown: its head, whom it is for and where it came from, its
    /// versions, one of them open with its words and files, the comments and
    /// the note box. Where the web view draws pages the page itself fills
    /// the pane ([`Footplate::page_drawn`]).
    fn page_pane(&self, palette: Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        let engine = (self.means.web)();
        let frame = div()
            .debug_selector(|| "pages content".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col();
        let body = |rows: Div| {
            div()
                .id("page body")
                .debug_selector(|| "page body".to_string())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(PANE_SIDE))
                .py_5()
                .child(measure(READING_WIDTH, false, rows))
        };
        let Some(id) = self.page_shown() else {
            return match &self.pages.list {
                Listed::Rows(_) => frame.child(pane_head("page", "Pages", palette)).child(
                    div().flex_1().min_h_0().child(empty_state(
                        "pages empty",
                        file_glyph(32., palette.faint).into_any_element(),
                        "No Pages Yet",
                        EMPTY,
                        None,
                        palette,
                    )),
                ),
                _ => frame.child(pane_head("page", "Pages", palette)),
            };
        };
        let row = match &self.pages.list {
            Listed::Rows(rows) => rows.iter().find(|row| row.id == id),
            _ => None,
        };
        let read = match &self.pages.page {
            Some((at, read)) if at == &id => Some(read),
            _ => None,
        };
        // Until the page is read its row says what it is called.
        let named = (row.map(|row| row.title.clone()))
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| id.clone());
        let said = match read {
            Some(Read::Here(page)) => {
                return match engine {
                    Engine::Proved(draws) => {
                        self.page_drawn(page, draws, frame, palette, window, cx)
                    }
                    engine => frame
                        .child(pane_head("page", page_title(page), palette))
                        .child(body(self.page_versions(page, row, &engine, palette, cx))),
                };
            }
            Some(Read::Missing) => words("page missing", MISSING.to_string(), palette),
            Some(Read::Failed(why)) => read_failed(
                "page failed",
                "The page could not be read.",
                why,
                button_bezel("page again", "Try Again").on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.read_page(id.clone(), false, cx);
                        cx.notify();
                    },
                )),
                palette,
            ),
            Some(Read::Asking) | None => {
                words("page asking", "Reading the page…".to_string(), palette)
            }
        };
        frame
            .child(pane_head("page", named, palette))
            .child(body(said))
    }

    /// Whom a page is for, whether it is shared, and the bead it came from,
    /// which opens in the browser where the yard's web view is known: one
    /// quiet line.
    fn page_about(&self, page: &Bead, row: Option<&PageRow>, palette: Palette) -> Div {
        let originator = row.map(|row| row.originator.as_str()).unwrap_or_default();
        let mut about = div()
            .debug_selector(|| "page about".to_string())
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(
                div()
                    .debug_selector(|| "page for".to_string())
                    .child(for_words(originator)),
            );
        if row.is_some_and(|row| row.shared) {
            about = about.child("·").child("shared");
        }
        if !page.page_from.is_empty() {
            about = about.child("·").child("from");
            let url = self
                .view_base()
                .and_then(|base| Address::parse_view(&base).ok())
                .and_then(|view| view.bead_url(&page.page_from));
            about = match url {
                Some(url) => {
                    let open = self.means.open.clone();
                    about.child(
                        kit_link("page from".to_string(), page.page_from.clone())
                            .text_size(rems(TYPE_META))
                            .on_click(move |_, _, cx| (open)(&url, cx)),
                    )
                }
                None => about.child(
                    div()
                        .debug_selector(|| "page from".to_string())
                        .child(page.page_from.clone()),
                ),
            };
        }
        about
    }

    /// A page where no web view draws it: every version in one group, newest
    /// first, the picked one open with its words and its files, then the
    /// comments, oldest first, and the note box.
    fn page_versions(
        &self,
        page: &Bead,
        row: Option<&PageRow>,
        engine: &Engine,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let all = versions(page);
        let shown = self.version_shown(page).map(|(n, _)| n);
        let body = div()
            .flex()
            .flex_col()
            .child(self.page_about(page, row, palette));
        let body = match shown {
            None => body.child(
                words(
                    "page no version",
                    "No version is published yet.".to_string(),
                    palette,
                )
                .pt_4(),
            ),
            Some(shown) => {
                let mut list = group("page version list", palette);
                for (i, note) in all.iter().enumerate().rev() {
                    let n = i + 1;
                    list = list.child(self.version_row(
                        n,
                        note,
                        n == all.len(),
                        (all.len() > 1).then_some(shown == n),
                        palette,
                        cx,
                    ));
                    if shown == n {
                        list = list.child(self.version_open(page, n, note, engine, palette, cx));
                    }
                }
                body.child(section_label("page versions", "Versions", palette))
                    .child(list)
            }
        };
        body.child(section_label("page comments", "Comments", palette))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(comment_rows(page, palette))
                    .children(self.note_box(palette, cx)),
            )
    }

    /// One version of a page in a group: its number, who published it and
    /// when. A press shows it where the page has others to choose from;
    /// `open` says whether it is the one shown.
    fn version_row(
        &self,
        n: usize,
        note: &BeadNote,
        newest: bool,
        open: Option<bool>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        group_row(format!("page pick {n}"), newest, palette)
            .when_some(open, |row, open| {
                row.hover(move |style| style.bg(palette.under_pointer(false)))
                    .active(move |style| style.bg(palette.open))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_version(n, cx)))
                    .child(
                        Icon::new(match open {
                            true => IconName::ChevronDown,
                            false => IconName::ChevronRight,
                        })
                        .size(rems(TYPE_LABEL))
                        .flex_none()
                        .text_color(palette.faint),
                    )
            })
            .child(
                div()
                    .flex_none()
                    .text_size(rems(TYPE_LABEL))
                    .font_weight(match open {
                        Some(false) => FontWeight::NORMAL,
                        _ => FontWeight::SEMIBOLD,
                    })
                    .child(format!("Version {n}")),
            )
            .child(
                meta_line(version_words(&note.author, &note.at), palette)
                    .flex_1()
                    .min_w_0()
                    .text_right()
                    .truncate(),
            )
    }

    /// The version shown, under its row: its words, then its files: the page
    /// with Open in Browser, its images drawn, its other files with theirs.
    fn version_open(
        &self,
        page: &Bead,
        n: usize,
        note: &BeadNote,
        engine: &Engine,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut files = div()
            .debug_selector(move || format!("page version {n}"))
            .px_4()
            .pb_4()
            .flex()
            .flex_col()
            .gap_3();
        if !note.text.trim().is_empty() {
            files = files.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .child(note.text.trim().to_string()),
            );
        }
        for file in &note.files {
            files = files.child(match page_file(file) {
                true => self
                    .page_open_row(file, engine, self.page_host_url(&page.id), palette, cx)
                    .into_any_element(),
                false => self
                    .picture(file, false, false, palette, cx)
                    .into_any_element(),
            });
        }
        files
    }

    /// The page drawn in the web view (design footplate-yk75, section 3.5):
    /// the head (the title, the versions and Open in Browser), the line of an
    /// address the page asked to open where it asked, the page filling the
    /// pane, and the foot: the comments and the version's words and files
    /// folded, whom the page is for, the note box, and the keys.
    fn page_drawn(
        &self,
        page: &Bead,
        draws: Draws,
        frame: Div,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let row = match &self.pages.list {
            Listed::Rows(rows) => rows.iter().find(|row| row.id == page.id),
            _ => None,
        };
        let all = versions(page);
        let shown = self.version_shown(page);
        let picked = shown.map(|(n, _)| n);
        let rem = f32::from(window.rem_size());
        let pane = pane_width_at(AGENTS_LIST, window.viewport_size().width, rem);
        // The page at its host, where its row has one.
        let host = host_url(row.and_then(|row| row.host.as_deref()));
        let (fit, older) = head_versions(pane, rem, all.len(), host.is_some());
        let mut head = pane_head("page", page_title(page), palette);
        // The newest versions as segments, the shown one picked; past them
        // "Older…", picked where the version shown is older than they. A page
        // of one version has none to choose from.
        if all.len() > 1 {
            let first = all.len() + 1 - fit.min(all.len()).max(1);
            let mut names: Vec<(String, String)> = (first..=all.len())
                .map(|n| (format!("page version button {n}"), format!("v{n}")))
                .collect();
            if older {
                names.push(("page older".into(), "Older…".into()));
            }
            let segments: Vec<_> = (names.iter())
                .map(|(selector, label)| (selector.as_str(), label.as_str(), None))
                .collect();
            let last = segments.len() - 1;
            let chosen = match picked {
                Some(n) if n >= first => n - first,
                _ => last,
            };
            let count = all.len();
            head = head.trail(div().debug_selector(|| "page versions".to_string()).child(
                segmented(
                    "page versions bar",
                    &segments,
                    chosen,
                    cx.listener(move |this, at: &usize, _, cx| match first + at {
                        n if n <= count => this.pick_version(n, cx),
                        _ => this.fold_versions(cx),
                    }),
                ),
            ));
        }
        if let Some(url) = host {
            let open = self.means.open.clone();
            let button = match open_worded(pane, rem) {
                true => tipped(
                    button_bezel("page open host", OPEN_IN_BROWSER),
                    "page open host",
                    tip_of(OPEN_IN_BROWSER, Some(spell(OPEN_HOST_KEY, MAC))),
                ),
                false => button_symbol(
                    "page open host",
                    IconName::ExternalLink,
                    tip_of(OPEN_IN_BROWSER, Some(spell(OPEN_HOST_KEY, MAC))),
                ),
            };
            head = head.trail(
                button
                    .tab_stop(false)
                    .on_click(move |_, _, cx| (open)(&url, cx)),
            );
        }

        let hints = self.hints();
        // The address the page asked to open, outside the page: only a
        // press here opens it, once it has stood a second.
        let asked = self.pages.asked.as_ref().map(|(address, at)| {
            let ready = at.is_some_and(|at| ask_ready(at, (self.means.now)()));
            div()
                .debug_selector(|| "page asked".to_string())
                .flex_none()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .px(px(PANE_SIDE))
                .py_2()
                .border_b_1()
                .border_color(palette.line)
                .bg(palette.side)
                .child(
                    div()
                        .debug_selector(|| "page asked address".to_string())
                        .flex_1()
                        // Under this the buttons go to a line of their own,
                        // so that the address keeps whole words.
                        .min_w(rems(ASKED_LEAST / 16.))
                        .text_size(rems(TYPE_BODY))
                        .child(format!("This page wants to open {address}")),
                )
                .child(
                    keyed(
                        button_plain("page asked dismiss", "Dismiss"),
                        "page asked dismiss",
                        "Dismiss",
                        "x",
                        hints,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_asked(cx))),
                )
                .child(
                    keyed(
                        button_bezel("page asked open", "Open Address"),
                        "page asked open",
                        "Open Address",
                        "o",
                        hints,
                    )
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _, _, cx| this.open_asked(cx))),
                )
        });

        // The page itself, or what stands in its place.
        let file = shown.and_then(|(_, note)| note.files.iter().find(|file| page_file(file)));
        let place = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_start()
            .px(px(PANE_SIDE))
            .py_5()
            .gap_3();
        let reload = || {
            keyed(
                button_bezel("page reload", "Reload"),
                "page reload",
                "Reload",
                "r",
                hints,
            )
            .on_click(cx.listener(|this, _, _, cx| this.reload_page(cx)))
        };
        let key = shown.and_then(|(_, note)| {
            Some(ViewKey {
                page: page.id.clone(),
                note: note.seq,
                hash: file?.hash.clone(),
            })
        });
        let made = self.pages.web.borrow().as_ref().and_then(|live| {
            let here = key.as_ref() == Some(&live.key);
            live.view.as_ref().err().filter(|_| here).cloned()
        });
        let body = match (file, key, &self.pages.bytes) {
            (None, _, _) if shown.is_none() => place.child(words(
                "page no version",
                "No version is published yet.".to_string(),
                palette,
            )),
            (None, _, _) => place.child(words(
                "page no page",
                "This version has no page. Its files are below.".to_string(),
                palette,
            )),
            (_, _, _) if self.pages.stopped => place
                .debug_selector(|| "page stopped".to_string())
                .child(fault_line("page stopped words", STOPPED, palette))
                .child(reload()),
            (_, _, _) if made.is_some() => place
                .child(fault_line(
                    "page web failed",
                    made.unwrap_or_default(),
                    palette,
                ))
                .child(reload()),
            (Some(_), Some(key), Some((at, Bytes::Here(document)))) if at == &key.hash => {
                self.page_web(key, document.clone(), draws, palette)
            }
            (Some(file), _, Some((at, Bytes::Failed(why)))) if at == &file.hash => {
                place.child(read_failed(
                    "page bytes failed",
                    "The page could not be read.",
                    why,
                    reload(),
                    palette,
                ))
            }
            _ => place.child(words(
                "page reading",
                "Reading the page…".to_string(),
                palette,
            )),
        };

        // The toast stands clear of the foot, but where the page is a view
        // of the system's own: that one draws over the window, and would
        // cover the toast above the foot.
        let native = !self.pages.hidden
            && (self.pages.web.borrow().as_ref())
                .is_some_and(|live| live.view.as_ref().is_ok_and(|view| !view.painted()));
        let foot = self.page_foot(page, row, shown, palette, cx);
        let foot = match native {
            true => foot,
            false => self.foot_clear(foot),
        };

        frame.child(head).children(asked).child(body).child(foot)
    }

    /// The web view's place: an element whose bounds, at each frame, are
    /// where the view stands. The view is made at the first frame that
    /// draws it, over the window, with the document. A painted page draws
    /// here too, and takes its input here: the pointer and the wheel over
    /// it, the keys while its element holds the focus (a press in it gives
    /// it that), and committed text through its input handler.
    fn page_web(&self, key: ViewKey, document: Rc<Vec<u8>>, draws: Draws, palette: Palette) -> Div {
        let web = self.pages.web.clone();
        let painting = web.clone();
        let hidden = self.pages.hidden;
        let instance = Rc::new(());
        let focus = self.pages.focus.clone();
        let text = self.pages.text.clone();
        let pressed = self.pages.pressed.clone();
        let painted = |web: &Rc<RefCell<Option<Live>>>, input: crate::wpe::Input| {
            if let Some(Live { view: Ok(view), .. }) = web.borrow().as_ref()
                && view.painted()
            {
                view.input(input);
                return true;
            }
            false
        };
        let (down, up) = (web.clone(), web.clone());
        let element = div()
            .debug_selector(|| "page web".to_string())
            .flex_1()
            .min_h_0()
            .relative()
            .when_some(focus.clone(), |element, focus| element.track_focus(&focus))
            // Footplate's own bindings answer first; what is left goes to
            // the page, and no further. A paste key takes the system
            // clipboard's text into the page's own clipboard just before it,
            // and only then: the page reads none at any other time.
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let Some(input) = super::painted::key(&event.keystroke, true) else {
                    return;
                };
                let painting = (down.borrow().as_ref())
                    .is_some_and(|live| live.view.as_ref().is_ok_and(|view| view.painted()));
                if let crate::wpe::Input::Key {
                    keysym, modifiers, ..
                } = input
                    && painting
                    && crate::wpe::clip_key(keysym, modifiers) == Some(crate::wpe::ClipKey::Paste)
                {
                    let text = cx.read_from_clipboard().and_then(|item| item.text());
                    painted(&down, crate::wpe::Input::Clipboard(text));
                }
                if painted(&down, input) {
                    cx.stop_propagation();
                }
            })
            .on_key_up(move |event: &KeyUpEvent, _, cx| {
                if let Some(input) = super::painted::key(&event.keystroke, false)
                    && painted(&up, input)
                {
                    cx.stop_propagation();
                }
            });
        element.child(
            canvas(
                move |bounds, window, cx| {
                    let rect = Rect {
                        x: f64::from(f32::from(bounds.origin.x)),
                        y: f64::from(f32::from(bounds.origin.y)),
                        width: f64::from(f32::from(bounds.size.width)),
                        height: f64::from(f32::from(bounds.size.height)),
                    };
                    let mut web = web.borrow_mut();
                    match web.as_ref() {
                        Some(live) if live.key == key => {
                            if let Ok(view) = &live.view {
                                view.place(rect);
                                view.hide(hidden);
                            }
                        }
                        _ => {
                            let view = draws(window, cx, rect, document.to_vec());
                            if let Ok(view) = &view {
                                view.hide(hidden);
                            }
                            *web = Some(Live {
                                key,
                                instance,
                                view,
                                heard: false,
                            });
                            // What it tells is waited on from the next
                            // frame's start.
                            window.refresh();
                        }
                    }
                    drop(web);
                    (
                        window.insert_hitbox(bounds, HitboxBehavior::Normal),
                        painting.clone(),
                    )
                },
                move |bounds, (hitbox, web), window, cx| {
                    let view = web.borrow();
                    let Some(Live { view: Ok(view), .. }) = view.as_ref() else {
                        return;
                    };
                    if !view.painted() {
                        return;
                    }
                    view.paint(bounds, palette, window);
                    if let Some(cursor) = view.cursor() {
                        window.set_cursor_style(cursor, &hitbox);
                    }
                    if let (Some(focus), Some(text)) = (&focus, &text) {
                        window.handle_input(
                            focus,
                            ElementInputHandler::new(bounds, text.clone()),
                            cx,
                        );
                    }
                    page_pointer(&web, &hitbox, bounds, focus.clone(), &pressed, window);
                },
            )
            .absolute()
            .inset_0(),
        )
    }

    /// The foot of a page drawn in the web view: what its folds open, over
    /// the folds (the comments with their count, and the version's words and
    /// files), whom the page is for at their right, the note box, and the
    /// keys that act on the page now. An opened fold pushes the page up,
    /// never over it.
    fn page_foot(
        &self,
        page: &Bead,
        row: Option<&PageRow>,
        shown: Option<(usize, &BeadNote)>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let all = versions(page);
        let said = comment_rows(page, palette);
        let count = said.len();
        let (note, files) = match shown {
            Some((_, note)) => {
                let files: Vec<BlobRef> = (note.files.iter())
                    .filter(|file| !page_file(file))
                    .cloned()
                    .collect();
                (note.text.trim().to_string(), files)
            }
            None => (String::new(), Vec::new()),
        };
        let has_files = !note.is_empty() || !files.is_empty();
        let opened = |id: &'static str| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .max_h(px(FOOT_OPEN))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_3()
        };
        let mut open = Vec::new();
        if self.pages.versions_open && all.len() > 1 {
            let at = shown.map(|(at, _)| at);
            let mut list = opened("page versions open").gap_0();
            for (i, note) in all.iter().enumerate().rev() {
                let n = i + 1;
                list = list.child(
                    row_shell(format!("page pick {n}"), at == Some(n), palette)
                        .mx_0()
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_version(n, cx)))
                        .child(
                            div()
                                .flex_none()
                                .text_size(rems(TYPE_LABEL))
                                .child(format!("Version {n}")),
                        )
                        .child(
                            meta_line(version_words(&note.author, &note.at), palette)
                                .min_w_0()
                                .truncate(),
                        ),
                );
            }
            open.push(list);
        }
        if self.pages.comments_open && count > 0 {
            open.push(opened("page comments open").children(said));
        }
        if self.pages.files_open && has_files {
            let mut list = opened("page files open").gap_2();
            if !note.is_empty() {
                list = list.child(div().text_size(rems(TYPE_BODY)).child(note.clone()));
            }
            for file in &files {
                list = list.child(self.picture(file, false, false, palette, cx));
            }
            open.push(list);
        }
        let hints = self.hints();
        let fold = |id: &'static str, label: String, what: &'static str, key: &str, open: bool| {
            keyed(button_plain(id, label), id, what, key, hints).icon(match open {
                true => IconName::ChevronDown,
                false => IconName::ChevronRight,
            })
        };
        let folds = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            // A plain button's words, not its room, start where the pane's do.
            .ml(rems(-0.75))
            .child(
                fold(
                    "page comments",
                    match count {
                        0 => "Comments".to_string(),
                        count => format!("Comments {count}"),
                    },
                    "Comments",
                    "c",
                    self.pages.comments_open && count > 0,
                )
                .disabled(count == 0)
                .on_click(cx.listener(|this, _, _, cx| this.fold_comments(cx))),
            )
            .when(has_files, |el| {
                el.child(
                    fold(
                        "page files",
                        files_words(!note.is_empty(), files.len()),
                        "Files",
                        "f",
                        self.pages.files_open,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.fold_files(cx))),
                )
            });
        let mut keys: Vec<Row> = Vec::new();
        if self.page_host_url(&page.id).is_some() {
            keys.push(super::keys::row(OPEN_HOST_KEY, "open host", MAC));
        }
        if all.len() > 1 {
            keys.push(super::keys::row("[ ]", "version", MAC));
        }
        keys.push(super::keys::row("c", "comments", MAC));
        if has_files {
            keys.push(super::keys::row("f", "files", MAC));
        }
        if self.pages.comment_on_picker.is_some() {
            keys.push(super::keys::row("a", "comment on", MAC));
        }
        if self.pages.asked.is_some() {
            keys.push(super::keys::row("o", "open address", MAC));
            keys.push(super::keys::row("x", "dismiss", MAC));
        }
        if self.page_broken() {
            keys.push(super::keys::row("r", "reload", MAC));
        }
        div()
            .debug_selector(|| "page foot".to_string())
            .flex_none()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(palette.line)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px(px(PANE_SIDE))
                    .pt_2()
                    .pb_3()
                    .children(open)
                    // Whom the page is for stands at the folds' right, and on
                    // a line of its own where the pane has no room beside.
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_x_3()
                            .child(folds)
                            .child(self.page_about(page, row, palette).flex_none().max_w_full()),
                    )
                    .children(self.note_box(palette, cx)),
            )
            // The key hint bar, while the window draws its key hints:
            // where it draws none the page has the bar's height.
            .children(hints.then(|| key_bar_fitted("page", &keys, palette)))
    }

    /// "Comment on" over the note box: the list of the shown file's slides
    /// or frames, and how many it lists where the file has more. Nothing on
    /// a page with none.
    fn comment_on_row(&self, palette: Palette) -> Option<Div> {
        let picker = self.pages.comment_on_picker.as_ref()?;
        let (_, file) = self.page_file()?;
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(meta_line("Comment on".to_string(), palette).flex_none())
                .child(
                    div()
                        .debug_selector(|| "page comment on".to_string())
                        .flex_1()
                        .min_w(rems(COMMENT_ON_LEAST))
                        .max_w(rems(COMMENT_ON))
                        .child(kit_select(picker)),
                )
                .children(first_words(&file).map(|words| {
                    meta_line(words, palette)
                        .debug_selector(|| "page comment on first".to_string())
                        .flex_none()
                })),
        )
    }

    /// The note box under a page, with "Comment on" over it: one frame round
    /// the field and Comment, as the composer's, and under it what the yard
    /// said of the last comment that did not go. Comment is filled once there
    /// is something to send.
    fn note_box(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let field = self.pages.comment.as_ref()?;
        let typed = !field.read(cx).value().trim().is_empty();
        let ready = typed && !self.pages.sending;
        let focus = field.focus_handle(cx);
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .children(self.comment_on_row(palette))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap_2()
                        .p_1()
                        .rounded(px(RADIUS_CARD))
                        .border_1()
                        .border_color(palette.line)
                        .bg(palette.raised)
                        // A press anywhere in the frame is for the field.
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            window.focus(&focus, cx);
                            window.prevent_default();
                        })
                        .child(
                            div()
                                .debug_selector(|| "page comment box".to_string())
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                // `TextareaState::submit_on_enter` propagates
                                // `Enter` after `PressEnter`: eaten here, so no
                                // line break is typed.
                                .on_action(|_: &Enter, _, _| {})
                                // The kit's field keeps its words high of
                                // its middle: down to the button's own line.
                                .relative()
                                .top(px(3.))
                                .child(kit_textarea(field).appearance(false)),
                        )
                        .child(
                            match ready {
                                true => button_filled("page comment send", "Comment"),
                                false => {
                                    button_plain("page comment send", "Comment").disabled(true)
                                }
                            }
                            .tab_stop(false)
                            .on_click(cx.listener(|this, _, _, cx| this.send_comment(cx))),
                        ),
                )
                .children(
                    (self.pages.drafted.as_ref())
                        .and_then(|id| self.pages.said.get(id))
                        .map(|why| words("page comment said", why.clone(), palette)),
                ),
        )
    }

    /// The version's page: its name and size, and Open in Browser, which
    /// hands the browser the inert page on the web view where the view acts
    /// as the window's own user. Anywhere else the button stands disabled,
    /// with the line that says how it would open; where it opens, the help
    /// line under it says what a browser without the view's cookie needs.
    /// While the view is asked it stands disabled with no line, and where the
    /// yard has no web view set, Set Web Address… stands under the line.
    ///
    /// Where the system's web view is held back (a Mac's or Windows'
    /// build not proved, Linux's WPE missing, old, unsandboxed or not
    /// proved) the sentence that says so stands under it; for a window not
    /// the operator's, where the page has no address of its own, a sentence stands alone, since such a window has no
    /// way to the page in a browser.
    ///
    /// Where the page's row has a host (`host`, its address), Open in Browser
    /// goes there, in any window, with no line: the view is not needed. The
    /// sentence under it still says why the page is not drawn here.
    ///
    /// A deck has Present after it: the same address at its first slide, so
    /// that the two never disagree about where the page opens.
    fn page_open_row(
        &self,
        file: &BlobRef,
        engine: &Engine,
        host: Option<String>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let hash = file.hash.clone();
        let named = |id: &str| format!("{id} {hash}");
        let build = match engine {
            Engine::Held(held) => Some(held),
            _ => None,
        };
        let row = div()
            .debug_selector({
                let selector = named("page file");
                move || selector.clone()
            })
            .flex()
            .flex_col()
            .gap_1();
        let operator = self.model.as_ref().is_some_and(Model::is_operator);
        if let Some(build) = build.filter(|_| host.is_none() && !operator) {
            return row.child(setting_note(
                &named("page no fallback"),
                no_fallback(build),
                palette,
            ));
        }
        let gate = match host {
            Some(_) => None,
            None => self.page_gate(),
        };
        let unset = host.is_none() && self.view_base().is_none();
        let url = host.or_else(|| self.page_open_url(&hash));
        let present = is_deck(file).then(|| url.as_ref().map(|url| format!("{url}#s1")));
        // What a person would else run for it on the yard's machine.
        let mend = match (&gate, &self.pages.view_as) {
            (Some(Ok(())), _) => self.mend_button(
                named("page let in"),
                "Let This Browser In",
                super::mend::Mend::Browser,
                cx,
            ),
            // One that answers as nobody's runs already.
            (Some(Err(_)), ViewAs::Read(_, None)) => self.mend_button(
                named("page start view"),
                "Start",
                super::mend::Mend::WebView,
                cx,
            ),
            _ => None,
        };
        let line = match (&gate, mend.is_some()) {
            (Some(Ok(())), true) => Some((named("page first time"), FIRST_TIME_HERE.to_string())),
            (Some(Ok(())), false) => Some((named("page first time"), FIRST_TIME.to_string())),
            (Some(Err(_)), true) => Some((named("page held"), VIEW_DOWN.to_string())),
            (Some(Err(why)), false) => Some((named("page held"), why.clone())),
            (None, _) => None,
        };
        let (name, said) = file_words(file);
        let button = |id: &str, label: &'static str, url: Option<String>| {
            let open = self.means.open.clone();
            button_bezel(named(id), label)
                .tab_stop(false)
                .disabled(url.is_none())
                .on_click(move |_, _, cx| {
                    if let Some(url) = &url {
                        (open)(url, cx)
                    }
                })
        };
        row.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(rems(TYPE_BODY))
                                .child(name),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(text_measured(&named("page words"), said)),
                        ),
                )
                .child(button("page open", OPEN_IN_BROWSER, url))
                .children(present.map(|url| button("page present", "Present", url))),
        )
        .children(
            build.map(|build| setting_note(&named("page held back"), held_back(build), palette)),
        )
        .children(line.map(|(selector, line)| setting_note(&selector, line, palette)))
        .children(mend.map(|button| div().flex().child(in_row(button))))
        .when(unset, |el| {
            el.child(div().ml(rems(-0.5)).child(
                in_row(button_plain(named("page set address"), "Set Web Address…")).on_click(
                    |_, window, cx| window.dispatch_action(Box::new(super::OpenConnection), cx),
                ),
            ))
        })
    }
}

/// What opens a page in the system's browser.
const OPEN_IN_BROWSER: &str = "Open in Browser";

/// The least an asked address keeps beside its two buttons, in pixels at the
/// usual text size; under it they go to a line of their own.
const ASKED_LEAST: f32 = 260.;

/// `button` with its key: on a cap beside its words while the window draws
/// its key hints, and under the pointer after `what` it does where it draws
/// none. It takes no Tab, as nothing of the page's own does.
fn keyed(button: Button, id: &str, what: &'static str, key: &str, hints: bool) -> Button {
    let key = spell(key, MAC);
    let button = button.tab_stop(false);
    match hints {
        true => button.child(gpui_kit::component::kbd::Kbd::label(key)),
        false => tipped(button, id, tip_of(what, Some(key))),
    }
}

/// What the pane says where it has nothing else to show, or what the yard
/// answered: quiet, whole, at the size of what is read.
fn words(selector: &str, words: String, palette: Palette) -> Div {
    setting_note(selector, words, palette)
}

/// What a page is called: its title, or its id where it has none.
fn page_title(page: &Bead) -> String {
    match page.title.is_empty() {
        true => page.id.clone(),
        false => page.title.clone(),
    }
}

/// Whether a version's file is its page, which the yard has.
fn page_file(file: &BlobRef) -> bool {
    model::is_page(file) && file.not_taken.is_empty()
}

/// Passes the pointer and the wheel to a painted page, in its element's own
/// pixels: a move or the wheel over it (no layer over it, its hitbox
/// hovered), a press in it, which gives its element the keys, and the moves
/// and the release of a press begun there, wherever they are.
fn page_pointer(
    web: &Rc<RefCell<Option<Live>>>,
    hitbox: &Hitbox,
    bounds: Bounds<Pixels>,
    focus: Option<FocusHandle>,
    pressed: &Rc<RefCell<Vec<u32>>>,
    window: &mut Window,
) {
    use super::painted::{button, modifiers, page_point};
    use crate::wpe::Input;
    let send = |web: &Rc<RefCell<Option<Live>>>, input: Input| {
        if let Some(Live { view: Ok(view), .. }) = web.borrow().as_ref() {
            view.input(input);
        }
    };
    let (moved, hover, held) = (web.clone(), hitbox.clone(), pressed.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
        let holding = held.borrow();
        if phase != DispatchPhase::Bubble || !(hover.is_hovered(window) || !holding.is_empty()) {
            return;
        }
        let (x, y) = page_point(event.position, &bounds);
        let modifiers = modifiers(&event.modifiers) | button_modifiers(holding.as_slice());
        send(&moved, Input::Move { x, y, modifiers });
    });
    let (pushed, hover, held) = (web.clone(), hitbox.clone(), pressed.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        let Some(button) = button(event.button) else {
            return;
        };
        if phase != DispatchPhase::Bubble || !hover.is_hovered(window) {
            return;
        }
        if let Some(focus) = &focus {
            window.focus(focus, cx);
        }
        let modifiers = {
            let mut held = held.borrow_mut();
            if !held.contains(&button) {
                held.push(button);
            }
            modifiers(&event.modifiers) | button_modifiers(held.as_slice())
        };
        let (x, y) = page_point(event.position, &bounds);
        send(
            &pushed,
            Input::Button {
                down: true,
                button,
                x,
                y,
                modifiers,
            },
        );
    });
    let (released, held) = (web.clone(), pressed.clone());
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, _| {
        let Some(button) = button(event.button) else {
            return;
        };
        if phase != DispatchPhase::Bubble {
            return;
        }
        let modifiers = {
            let mut held = held.borrow_mut();
            if !held.contains(&button) {
                return;
            }
            let modifiers = modifiers(&event.modifiers) | button_modifiers(held.as_slice());
            held.retain(|pressed| *pressed != button);
            modifiers
        };
        let (x, y) = page_point(event.position, &bounds);
        send(
            &released,
            Input::Button {
                down: false,
                button,
                x,
                y,
                modifiers,
            },
        );
    });
    let (wheeled, hover) = (web.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, _| {
        if phase != DispatchPhase::Bubble || !hover.is_hovered(window) {
            return;
        }
        let (pixels, dx, dy) = match event.delta {
            ScrollDelta::Pixels(delta) => (true, f32::from(delta.x), f32::from(delta.y)),
            ScrollDelta::Lines(delta) => (false, delta.x, delta.y),
        };
        let (dx, dy, precise) = crate::wpe::scroll(pixels, f64::from(dx), f64::from(dy));
        let (x, y) = page_point(event.position, &bounds);
        send(
            &wheeled,
            Input::Scroll {
                dx,
                dy,
                precise,
                x,
                y,
                modifiers: modifiers(&event.modifiers),
            },
        );
    });
}

/// WPE's pointer-button modifiers for every button still down.
fn button_modifiers(buttons: &[u32]) -> u32 {
    buttons.iter().fold(0, |bits, button| {
        bits | crate::wpe::button_modifier(*button)
    })
}

/// A page's comments, oldest first: who and when over the words.
fn comment_rows(page: &Bead, palette: Palette) -> Vec<Div> {
    comments(page)
        .into_iter()
        .map(|note| {
            let seq = note.seq;
            let who = version_words(&note.author, &note.at);
            div()
                .debug_selector(move || format!("page comment {seq}"))
                .flex()
                .flex_col()
                .gap_0p5()
                .child(meta_line(who, palette))
                .children(note.on.as_ref().map(|on| {
                    let name = format!("page comment on {seq}");
                    let words = text_measured(&name, on_words(on));
                    div()
                        .debug_selector(move || name.clone())
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(words)
                }))
                .child(
                    div()
                        .text_size(rems(TYPE_BODY))
                        .child(note.text.trim().to_string()),
                )
        })
        .collect()
}

/// What the Pages shots pose the engine as, on any system: a Mac's WebKit
/// not proved for the deck's row, and for Linux's own check the build being
/// checked, or a check that could not run until the computer restarts.
/// None for any other shot. A debug build's
/// alone.
#[cfg(debug_assertions)]
pub(crate) fn shot_engine() -> Option<Engine> {
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        // A proved system draws the page in the pane, with no file row.
        Ok("pages-deck") => Some(Engine::Held(Held::WebKit("20622.1.3".into()))),
        Ok("pages-checking") => Some(Engine::Held(Held::Checking("2.54.6".into()))),
        Ok("pages-check-failed") => Some(Engine::Held(Held::CheckBlocked(
            "2.54.6".into(),
            crate::wpe::Blocked::Restart,
        ))),
        _ => None,
    }
}

/// The user the Pages shots pose the web view as acting as: the shot's
/// window user, or another where the shot is of Open held. None for any
/// other shot, and where no shot runs.
#[cfg(debug_assertions)]
fn shot_view_as() -> Option<String> {
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok(
            "pages" | "pages-crew" | "pages-deck" | "pages-comment-on" | "pages-preedit"
            | "pages-checking" | "pages-check-failed",
        ) => Some("jo".to_string()),
        Ok("pages-held") => Some("mckean".to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, at: &str) -> PageRow {
        PageRow {
            id: id.into(),
            published_at: at.into(),
            ..PageRow::default()
        }
    }

    #[test]
    fn linux_says_in_one_sentence_why_the_page_opens_in_the_browser() {
        use crate::wpe::{Found, ProvedWpe};
        let proved = [ProvedWpe {
            build: "ab12",
            label: "arch wpewebkit 2.54.5-2",
            bead: "footplate-tqr5",
            link_connections: 0,
            link_proxy_connects: 0,
        }];
        let arch = Found {
            version: "2.54.5".into(),
            platform: true,
            os: "arch".into(),
            sandbox_off: false,
            inspector: false,
            hash: Some("ab12".into()),
        };
        let debian = Found {
            version: "2.48.3".into(),
            platform: false,
            os: "debian".into(),
            hash: Some("cd34".into()),
            ..arch.clone()
        };
        let rebuilt = Found {
            version: "2.54.6".into(),
            hash: Some("ef56".into()),
            ..arch.clone()
        };
        let unhashed = Found {
            hash: None,
            ..rebuilt.clone()
        };
        let unsandboxed = Found {
            sandbox_off: true,
            ..arch.clone()
        };
        let inspected = Found {
            inspector: true,
            ..arch.clone()
        };
        let mut old_unsandboxed = unsandboxed.clone();
        old_unsandboxed.platform = false;
        let not_yet = "has not yet been checked to keep a page off the network";
        let operator_only =
            "and only the yard's operator can open a page in a browser, so it cannot be shown here";
        // (found, the sandbox check failed, held, the operator's sentence,
        // another window's).
        type Row<'a> = (Option<&'a Found>, bool, Option<Held>, String, String);
        let rows: Vec<Row> = vec![
            (
                None,
                false,
                Some(Held::NoWpe),
                "This system has no WPE WebKit, so the page opens in your browser.".into(),
                format!("This system has no WPE WebKit, {operator_only}."),
            ),
            (
                Some(&debian),
                false,
                Some(Held::WpeTooOld("2.48.3".into())),
                "This system's WPE WebKit (2.48.3) is too old to draw a page here, so the page opens in your browser.".into(),
                format!("This system's WPE WebKit (2.48.3) is too old to draw a page here, {operator_only}."),
            ),
            // What is missing is said before the sandbox.
            (
                Some(&old_unsandboxed),
                true,
                Some(Held::WpeTooOld("2.54.5".into())),
                "This system's WPE WebKit (2.54.5) is too old to draw a page here, so the page opens in your browser.".into(),
                format!("This system's WPE WebKit (2.54.5) is too old to draw a page here, {operator_only}."),
            ),
            (
                Some(&rebuilt),
                false,
                Some(Held::Wpe("2.54.6".into())),
                format!("This system's WebKit build (WPE 2.54.6) {not_yet}, so the page opens in your browser. A footplate update may add it."),
                format!("This system's WebKit build (WPE 2.54.6) {not_yet}, {operator_only} until a footplate update adds it."),
            ),
            (
                Some(&unhashed),
                false,
                Some(Held::Wpe("2.54.6".into())),
                format!("This system's WebKit build (WPE 2.54.6) {not_yet}, so the page opens in your browser. A footplate update may add it."),
                format!("This system's WebKit build (WPE 2.54.6) {not_yet}, {operator_only} until a footplate update adds it."),
            ),
            (
                Some(&arch),
                true,
                Some(Held::SandboxFailed),
                "WebKit could not start its sandbox on this system, so the page opens in your browser.".into(),
                format!("WebKit could not start its sandbox on this system, {operator_only}."),
            ),
            (
                Some(&unsandboxed),
                false,
                Some(Held::SandboxOff),
                "WebKit's sandbox is turned off where footplate runs, so the page opens in your browser.".into(),
                format!("WebKit's sandbox is turned off where footplate runs, {operator_only}."),
            ),
            (
                Some(&inspected),
                false,
                Some(Held::InspectorOn),
                "WebKit's remote inspector is turned on where footplate runs, so the page opens in your browser.".into(),
                format!("WebKit's remote inspector is turned on where footplate runs, {operator_only}."),
            ),
            // The variable is said before a check, which it would pass.
            (
                Some(&unsandboxed),
                true,
                Some(Held::SandboxOff),
                "WebKit's sandbox is turned off where footplate runs, so the page opens in your browser.".into(),
                format!("WebKit's sandbox is turned off where footplate runs, {operator_only}."),
            ),
        ];
        let proof = "e".repeat(64);
        for (found, failed, held, operator, other) in rows {
            let got = linux_held(found, failed, &proved, &[], &proof);
            assert_eq!(got, held, "{found:?} {failed}");
            let held = got.unwrap();
            assert_eq!(held_back(&held), operator);
            assert_eq!(no_fallback(&held), other);
        }
        // A proved build is held by nothing; the list footplate carries
        // proves none.
        assert_eq!(linux_held(Some(&arch), false, &proved, &[], &proof), None);
        assert_eq!(
            linux_held(Some(&arch), false, crate::wpe::PROVED_WPE, &[], &proof),
            Some(Held::Wpe("2.54.5".into()))
        );
        // A pass this machine kept lets its build draw, under the proof that
        // runs now alone; the sandbox and the rest are still said first.
        let kept = [crate::wpe::Kept {
            build: "ef56".into(),
            proof: proof.clone(),
            date: "2026-12-16".into(),
            link_connections: 0,
            link_proxy_connects: 5,
            label: "arch x86_64: wpewebkit 2.54.6-1".into(),
        }];
        assert_eq!(
            linux_held(Some(&rebuilt), false, &proved, &kept, &proof),
            None
        );
        assert_eq!(
            linux_held(Some(&rebuilt), false, &proved, &kept, &"f".repeat(64)),
            Some(Held::Wpe("2.54.6".into()))
        );
        assert_eq!(
            linux_held(Some(&rebuilt), true, &proved, &kept, &proof),
            Some(Held::SandboxFailed)
        );
        assert_eq!(
            linux_held(Some(&unhashed), false, &proved, &kept, &proof),
            Some(Held::Wpe("2.54.6".into()))
        );
    }

    #[test]
    fn linux_says_where_its_own_check_of_a_build_stands() {
        use crate::wpe::{Blocked, ProofEnd, Proving};
        let operator_only =
            "and only the yard's operator can open a page in a browser, so it cannot be shown here";
        let could_not = "footplate could not check this system's WebKit build (WPE 2.54.6)";
        // (where the check stands, held, the operator's sentence, another
        // window's).
        let rows: Vec<(Proving, Option<Held>, String, String)> = vec![
            (
                Proving::Running,
                Some(Held::Checking("2.54.6".into())),
                "footplate is checking that this system's WebKit build (WPE 2.54.6) keeps a page off the network; until it has, the page opens in your browser.".into(),
                format!("footplate is checking that this system's WebKit build (WPE 2.54.6) keeps a page off the network, {operator_only} until the check passes."),
            ),
            (
                Proving::Ended(ProofEnd::Blocked(Blocked::TunClosed)),
                Some(Held::CheckBlocked("2.54.6".into(), Blocked::TunClosed)),
                format!("{could_not}: /dev/net/tun is not open to you, so the page opens in your browser."),
                format!("{could_not}: /dev/net/tun is not open to you, {operator_only}."),
            ),
            (
                Proving::Ended(ProofEnd::Blocked(Blocked::Restart)),
                Some(Held::CheckBlocked("2.54.6".into(), Blocked::Restart)),
                format!("{could_not}: the computer needs a restart to finish a system update, so the page opens in your browser."),
                format!("{could_not}: the computer needs a restart to finish a system update, {operator_only}."),
            ),
            (
                Proving::Ended(ProofEnd::Blocked(Blocked::UsernsOff)),
                Some(Held::CheckBlocked("2.54.6".into(), Blocked::UsernsOff)),
                format!("{could_not}: the kernel allows no user namespace (kernel.unprivileged_userns_clone or user.max_user_namespaces is 0), so the page opens in your browser."),
                format!("{could_not}: the kernel allows no user namespace (kernel.unprivileged_userns_clone or user.max_user_namespaces is 0), {operator_only}."),
            ),
            (
                Proving::Ended(ProofEnd::Blocked(Blocked::AppArmorUserns)),
                Some(Held::CheckBlocked("2.54.6".into(), Blocked::AppArmorUserns)),
                format!("{could_not}: AppArmor gives footplate no user namespace it can use (kernel.apparmor_restrict_unprivileged_userns is 1), so the page opens in your browser."),
                format!("{could_not}: AppArmor gives footplate no user namespace it can use (kernel.apparmor_restrict_unprivileged_userns is 1), {operator_only}."),
            ),
            (
                Proving::Ended(ProofEnd::Failed("count  sink: 2 packets bound off the machine".into())),
                Some(Held::CheckFailed("2.54.6".into(), "count  sink: 2 packets bound off the machine".into())),
                "This system's WebKit build (WPE 2.54.6) did not pass footplate's check to keep a page off the network (count  sink: 2 packets bound off the machine), so the page opens in your browser.".into(),
                format!("This system's WebKit build (WPE 2.54.6) did not pass footplate's check to keep a page off the network (count  sink: 2 packets bound off the machine), {operator_only}."),
            ),
        ];
        for (proving, held, operator, other) in rows {
            let got = proving_held("2.54.6", true, &proving);
            assert_eq!(got, held, "{proving:?}");
            let held = got.unwrap();
            assert_eq!(held_back(&held), operator);
            assert_eq!(no_fallback(&held), other);
        }
        // A pass leaves it to the kept file, read again; a build with no
        // hash has nothing to prove.
        assert_eq!(
            proving_held("2.54.6", true, &Proving::Ended(ProofEnd::Passed)),
            None
        );
        assert_eq!(
            proving_held("2.54.6", false, &Proving::Running),
            Some(Held::Wpe("2.54.6".into()))
        );
        // A build being checked is asked again; any other answer stands.
        assert!(!Engine::Held(Held::Checking("2.54.6".into())).settled());
        assert!(Engine::Held(Held::CheckFailed("2.54.6".into(), "x".into())).settled());
        assert!(Engine::None.settled());
    }

    #[test]
    fn a_page_opens_only_for_the_view_s_own_user() {
        assert_eq!(open_gate(Some("jo"), "jo"), Ok(()));
        assert_eq!(
            open_gate(Some("mckean"), "jo"),
            Err("Open this as mckean in the yard's view".to_string())
        );
        let start = Err("Start the view with yardr web serve --as jo to open pages".to_string());
        // A view of logins says no `as`, and no view says nothing.
        assert_eq!(open_gate(Some(""), "jo"), start);
        assert_eq!(open_gate(None, "jo"), start);
        // A window that knows no user of its own opens nothing.
        assert!(open_gate(Some("jo"), "").is_err());
    }

    #[test]
    fn a_page_s_host_is_its_address_and_nothing_else() {
        assert_eq!(
            host_url(Some("p-41.yardr.page")),
            Some("https://p-41.yardr.page/".to_string())
        );
        // No host, an empty one, and anything that is no plain host name.
        for host in [
            None,
            Some(""),
            Some("p-41.yardr.page/x"),
            Some("evil.example@p-41.yardr.page"),
            Some("p-41.yardr.page:8443"),
            Some("javascript:alert(1)"),
            Some("p-41 .yardr.page"),
        ] {
            assert_eq!(host_url(host), None, "{host:?}");
        }
    }

    #[test]
    fn the_list_stands_newest_first() {
        let rows = vec![
            row("old", "2026-10-08T09:30:00Z"),
            row("new", "2026-12-01T09:30:00Z"),
            row("mid", "2026-11-08T09:30:00+01:00"),
        ];
        let ordered = newest_first(rows);
        let ids: Vec<String> = ordered.iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, ["new", "mid", "old"]);
        // Walking the list: down from no page opens the first row, up does
        // nothing, and both directions stop at the ends.
        assert_eq!(step_page(&ordered, None, 1).as_deref(), Some("new"));
        assert_eq!(step_page(&ordered, None, -1), None);
        assert_eq!(
            step_page(&ordered, Some("missing"), 1).as_deref(),
            Some("new")
        );
        assert_eq!(step_page(&ordered, Some("missing"), -1), None);
        assert_eq!(step_page(&ordered, Some("new"), -1), None);
        assert_eq!(step_page(&ordered, Some("new"), 1).as_deref(), Some("mid"));
        assert_eq!(step_page(&ordered, Some("mid"), 1).as_deref(), Some("old"));
        assert_eq!(step_page(&ordered, Some("old"), 1), None);
        assert_eq!(step_page(&ordered, Some("old"), -1).as_deref(), Some("mid"));
        assert_eq!(step_page(&ordered, Some("mid"), -1).as_deref(), Some("new"));
        assert_eq!(step_page(&[], None, 1), None);
    }

    #[test]
    fn a_page_s_words_name_a_deck_and_no_other_kind() {
        let words = |name: &str, kind: &str| {
            let (name, said) = file_words(&BlobRef {
                name: name.into(),
                bytes: 2048,
                page_kind: kind.into(),
                ..BlobRef::default()
            });
            format!("{name}, {said}")
        };
        let size = model::size(2048);
        for kind in ["", "board"] {
            assert_eq!(words("", kind), format!("Page, {size}"));
            assert_eq!(words("week.html", kind), format!("week.html, {size}"));
        }
        assert_eq!(words("", "deck"), format!("Deck, {size}"));
        assert_eq!(
            words("week.html", "deck"),
            format!("week.html, Deck · {size}")
        );
    }

    #[test]
    fn a_comment_s_place_and_a_long_list_are_said_in_words() {
        let on = |heading: &str| PageAt {
            id: "signup-b".into(),
            heading: heading.into(),
            version: 3,
        };
        assert_eq!(on_words(&on("B: two steps")), "On B: two steps, version 3");
        assert_eq!(on_words(&on("")), "On signup-b, version 3");
        let file = |total: usize| BlobRef {
            anchors: vec![PageAnchor::default(); 200],
            anchors_total: total,
            ..BlobRef::default()
        };
        assert_eq!(first_words(&file(205)).as_deref(), Some("First 200 of 205"));
        assert_eq!(first_words(&file(0)), None);
    }

    #[test]
    fn versions_carry_files_and_comments_carry_none() {
        let file = BlobRef {
            hash: "ab".repeat(32),
            kind: "text/html; charset=utf-8".into(),
            ..BlobRef::default()
        };
        let note = |seq: u64, text: &str, files: Vec<BlobRef>| BeadNote {
            seq,
            kind: "note".into(),
            text: text.into(),
            files,
            ..BeadNote::default()
        };
        let page = Bead {
            notes: vec![
                note(1, "first", vec![file.clone()]),
                note(2, "looks right", vec![]),
                note(3, "second", vec![file]),
                note(4, " ", vec![]),
            ],
            ..Bead::default()
        };
        let seqs = |notes: Vec<&BeadNote>| notes.iter().map(|n| n.seq).collect::<Vec<_>>();
        assert_eq!(seqs(versions(&page)), [1, 3]);
        assert_eq!(seqs(comments(&page)), [2]);
    }

    #[test]
    fn the_head_holds_the_newest_versions_that_fit() {
        // The narrowest pane, at the window's floor and the usual text: the
        // list beside it is the narrow one.
        assert_eq!(head_versions(340., 16., 8, false), (3, true));
        assert_eq!(head_versions(340., 16., 3, false), (3, false));
        // A wide pane holds six, and "Older…" past them.
        assert_eq!(head_versions(996., 16., 8, false), (6, true));
        assert_eq!(head_versions(996., 16., 6, false), (6, false));
        assert_eq!(head_versions(996., 16., 3, false), (3, false));
        // Larger text takes more of the pane; never none of a page with one.
        assert_eq!(head_versions(340., 24., 8, false), (1, true));
        assert_eq!(head_versions(120., 16., 8, false), (1, true));
        assert_eq!(head_versions(996., 16., 0, false), (0, false));
        // Open in Browser takes its width first, in words where the pane has
        // the room for them and as its glyph alone where it has not.
        assert!(!open_worded(340., 16.) && open_worded(480., 16.));
        assert!(open_worded(996., 16.) && !open_worded(480., 20.));
        assert_eq!(head_versions(340., 16., 8, true), (1, true));
        assert_eq!(head_versions(996., 16., 8, true), (6, true));
        assert_eq!(head_versions(480., 16., 8, true), (3, true));
        assert_eq!(head_versions(480., 16., 8, false), (6, true));
        // A fold says no count of nothing.
        assert_eq!(files_words(true, 2), "Note and Files 2");
        assert_eq!(files_words(false, 3), "Files 3");
        assert_eq!(files_words(true, 0), "Note");
    }

    #[test]
    fn a_page_s_head_says_whom_it_is_for() {
        assert_eq!(for_words("jo"), "for jo");
        assert_eq!(for_words(""), "for the yard's operator");
        assert_eq!(version_words("yardmaster", ""), "yardmaster");
        // Its row has the room of a day or a time, never both.
        let now = chrono::Local::now();
        let ago = |hours| (now - chrono::Duration::hours(hours)).to_rfc3339();
        assert_eq!(
            since(&now.to_rfc3339(), &now),
            now.format("%H:%M").to_string()
        );
        assert_eq!(since(&ago(24), &now), "Yesterday");
        assert!(!since(&ago(24 * 9), &now).contains(':'));
        assert_eq!(since("", &now), "");
    }
}
