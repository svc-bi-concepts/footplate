//! A page drawn in the system's web view, held to a cage: on macOS a
//! `WKWebView` made as a subview of the window's `NSView`, at a rectangle
//! the caller gives, loading one document through an app-only scheme,
//! `yardr-page:`, which this module answers itself. Design footplate-yk75,
//! sections 3.2 to 3.4 and 3.6 (docs/design/2026-12-14-footplate-yk75-page-web-view.md).
//!
//! A page is written by an agent from text that may come from outside, so
//! it is treated as hostile: it runs its scripts and reaches nothing. What
//! holds it is a `Cage` the caller passes (the kept page's is `Cage::PAGE`),
//! and the belts of section 3.4, each closing a harm on its own. None is
//! trusted alone for a WebKit build: a build draws pages only where
//! `scripts/test-page-cage.sh` counted no lookup, connection or datagram on
//! it but the two residues mckean accepted (WebRTC's STUN packets and the
//! empty connection a link's activation opens, recorded in its line) and
//! every script row held, and its line is in `PROVED_WEBKIT`.
//!
//! The rules are plain functions here, tested on any system; the web view
//! itself sits behind `cfg(target_os = "macos")` and names no gpui type, so
//! that a change of gpui's element API breaks its caller and not this file.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// The one address the scheme answers with the page.
pub const PAGE_URL: &str = "yardr-page://page/";

/// The scheme the web view registers, which no other program answers.
pub const SCHEME: &str = "yardr-page";

/// yardr's `scriptedPolicy`, as `internal/web/beads.go` holds it (yardr
/// main f77c07ae2, quoted in the design's section 2.4). As a response
/// header and not a `<meta>`, so that its `sandbox` applies and the page's
/// origin is opaque: no cookie, no storage.
pub const SCRIPTED_POLICY: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; webrtc 'block'; object-src 'none'; font-src 'none'; media-src 'none'; img-src data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// yardr's `scriptedHeaders` with the `Cache-Control` that its
/// `KeptPageHandler` adds: what a kept page is answered with at its own
/// address, so the web view holds it to the same.
pub const SCRIPTED_HEADERS: &[(&str, &str)] = &[
    ("Content-Security-Policy", SCRIPTED_POLICY),
    ("Connection-Allowlist", "(response-origin)"),
    ("Cross-Origin-Resource-Policy", "same-origin"),
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("Cache-Control", "no-store"),
];

/// A content rule list (WebKit's `WKContentRuleList` JSON) that blocks every
/// load whose address is not on the scheme: a load, a preconnect or a
/// prefetch the policy misses, on a build that holds rules to them. The
/// second rule lifts the first for the scheme alone.
pub const PAGE_RULES: &str = r#"[{"trigger":{"url-filter":".*"},"action":{"type":"block"}},{"trigger":{"url-filter":"^yardr-page:"},"action":{"type":"ignore-previous-rules"}}]"#;

/// How long a page's request to open an address stands before the button
/// that opens it takes a press, so that a page cannot swap the address
/// under a press that was meant for the one before.
pub const ASK_HOLD: Duration = Duration::from_secs(1);

/// The limits a page is drawn under: what its one document is answered
/// with, which loads the engine refuses, and what becomes of a navigation.
/// The caller passes one, so that a later caller (a watch preview, a
/// design's pick page) can name another set of limits without a change to
/// the web view's shape.
#[derive(Clone, Copy)]
pub struct Cage {
    /// The headers every answer of the scheme carries.
    pub headers: &'static [(&'static str, &'static str)],
    /// The content rule list's JSON.
    pub rules: &'static str,
    /// What becomes of a navigation: its address, and whether it is the
    /// view's first load.
    pub navigation: fn(&str, bool) -> Navigation,
}

impl Cage {
    /// A kept page: yardr's cage, with no network and no way out but the
    /// caller's own line, which asks the person.
    pub const PAGE: Cage = Cage {
        headers: SCRIPTED_HEADERS,
        rules: PAGE_RULES,
        navigation,
    };
}

/// What the navigation delegate does with a navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Navigation {
    /// The page's own first load.
    Load,
    /// Cancelled, and the address handed to the caller, which may offer it
    /// to the person outside the web view.
    Ask,
    /// Cancelled, and nothing said.
    Refuse,
}

/// A kept page's navigation rule. The first load of the page's address
/// loads; every other navigation is cancelled, whoever started it: no
/// signal from the engine says the person asked, since a script's
/// `a.click()` is reported as a link activated too. An `https:`, `http:`
/// (with a host) or `mailto:` address is handed to the caller to ask the
/// person about; any other scheme (`javascript:`, `data:`, `file:`, `blob:`,
/// an app's) is refused with nothing said.
pub fn navigation(url: &str, first_load: bool) -> Navigation {
    if url == PAGE_URL {
        return match first_load {
            true => Navigation::Load,
            false => Navigation::Refuse,
        };
    }
    // WebKit hands an address percent-encoded. One that is not plain
    // printable ASCII (a space, a control, a character that turns the text
    // around) could not be shown faithfully on the line that asks.
    if !url.bytes().all(|b| b.is_ascii_graphic()) {
        return Navigation::Refuse;
    }
    let Some((scheme, rest)) = url.split_once(':') else {
        return Navigation::Refuse;
    };
    match scheme.to_ascii_lowercase().as_str() {
        "https" | "http" => match has_host(rest) {
            true => Navigation::Ask,
            false => Navigation::Refuse,
        },
        "mailto" if !rest.is_empty() => Navigation::Ask,
        _ => Navigation::Refuse,
    }
}

/// Whether what follows an `http:` scheme names a host: `//` and at least
/// one character before the path.
fn has_host(rest: &str) -> bool {
    let Some(after) = rest.strip_prefix("//") else {
        return false;
    };
    let authority = after.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    !host.is_empty() && !host.starts_with(':')
}

/// Whether the button that opens a page's requested address takes a press:
/// once the address has stood `ASK_HOLD`.
pub fn ask_ready(shown_at: Instant, now: Instant) -> bool {
    now.checked_duration_since(shown_at)
        .is_some_and(|stood| stood >= ASK_HOLD)
}

/// What the scheme answers a request with.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer<'a> {
    pub status: u16,
    pub headers: Vec<(&'static str, &'static str)>,
    pub body: &'a [u8],
}

/// The scheme's answer: the document, as HTML, at the page's address, with
/// the cage's headers; any other address 404 with no body, under the same
/// headers. The scheme answers one document and nothing beside it.
pub fn answer<'a>(cage: &Cage, url: &str, document: &'a [u8]) -> Answer<'a> {
    let mut headers = cage.headers.to_vec();
    if url == PAGE_URL {
        headers.push(("Content-Type", "text/html; charset=utf-8"));
        return Answer {
            status: 200,
            headers,
            body: document,
        };
    }
    Answer {
        status: 404,
        headers,
        body: &[],
    }
}

/// A WebKit build the proof passed on, on the macOS it ran on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Proved {
    /// The macOS version, as `NSProcessInfo` gives it (`26.5.1`).
    pub macos: &'static str,
    /// The WebKit framework's `CFBundleVersion` (`21623.2.7.11.6`).
    pub webkit: &'static str,
    /// The bead whose note holds the proof's output.
    pub bead: &'static str,
    /// The datagrams the proof's WebRTC row got to its STUN listener: an
    /// accepted residue, recorded and no gate (mckean, ask 41265, 15 Dec
    /// 2026), so that a build which sends more than the last is seen.
    pub stun_datagrams: u32,
    /// The connections a link's activation opened before the navigation
    /// was cancelled, at the link rows' listeners and the dead proxy: an
    /// accepted residue too, recorded and no gate (ask 41268).
    pub link_connections: u32,
}

/// The builds a page is drawn on: a line per proof that passed
/// (`scripts/test-page-cage.sh` prints it ready to paste). Every other
/// pair keeps the browser's Open, so that a Safari update holds a Mac back
/// until a footplate release proves its WebKit: fail closed.
pub const PROVED_WEBKIT: &[Proved] = &[Proved {
    macos: "26.5.1",
    webkit: "21624.2.5.11.4",
    bead: "footplate-vbfh",
    stun_datagrams: 6,
    link_connections: 3,
}];

/// Whether a page is drawn on this macOS with this WebKit: an exact match
/// of both against `PROVED_WEBKIT`. A Safari update replaces WebKit on an
/// older macOS, and what WebKit holds of the cage can differ between the
/// systems it runs on, so neither alone is enough.
pub fn web_view_allowed(macos: &str, webkit: &str) -> bool {
    allowed_in(PROVED_WEBKIT, macos, webkit)
}

fn allowed_in(proved: &[Proved], macos: &str, webkit: &str) -> bool {
    proved
        .iter()
        .any(|p| p.macos == macos && p.webkit == webkit)
}

/// The line the proof prints for `PROVED_WEBKIT`, with the two residues
/// it recorded.
pub fn proved_line(macos: &str, webkit: &str, bead: &str, stun: usize, link: usize) -> String {
    format!(
        "    Proved {{ macos: {macos:?}, webkit: {webkit:?}, bead: {bead:?}, stun_datagrams: {stun}, link_connections: {link} }},"
    )
}

/// A WebView2 runtime the proof passed on (`scripts/test-page-cage.sh` on
/// Windows), by its full version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvedRuntime {
    /// The runtime's version, as `GetAvailableCoreWebView2BrowserVersionString`
    /// gives it (`143.0.3650.80`).
    pub webview2: &'static str,
    /// The bead whose note holds the proof's output.
    pub bead: &'static str,
    /// As `Proved::stun_datagrams`: recorded, no gate.
    pub stun_datagrams: u32,
    /// As `Proved::link_connections`: recorded, no gate.
    pub link_connections: u32,
}

/// The WebView2 runtimes a page is drawn on, a line per proof that passed on
/// a real Windows machine. Other versions keep the browser's Open.
/// The runtime updates itself with Edge
/// (a major every two weeks since 152, with patches between), so a line
/// holds until that machine's next update: fail closed, as on the
/// Mac, and a footplate release carries the next line.
pub const PROVED_WEBVIEW2: &[ProvedRuntime] = &[ProvedRuntime {
    webview2: "158.0.4370.61",
    bead: "footplate-330p",
    stun_datagrams: 0,
    link_connections: 0,
}];

/// Whether a page is drawn on this WebView2 runtime: an exact match of its
/// full version against `PROVED_WEBVIEW2`.
pub fn webview2_allowed(runtime: &str) -> bool {
    runtime_allowed_in(PROVED_WEBVIEW2, runtime)
}

/// Whether `runtime` is one of `proved`, exactly: a patch of Edge can
/// change what the engine holds of the cage, so no prefix is enough.
pub fn runtime_allowed_in(proved: &[ProvedRuntime], runtime: &str) -> bool {
    !runtime.is_empty() && proved.iter().any(|p| p.webview2 == runtime)
}

/// The line the proof prints for `PROVED_WEBVIEW2`, with the two residues
/// it recorded.
pub fn proved_runtime_line(runtime: &str, bead: &str, stun: usize, link: usize) -> String {
    format!(
        "    ProvedRuntime {{ webview2: {runtime:?}, bead: {bead:?}, stun_datagrams: {stun}, link_connections: {link} }},"
    )
}

/// A rectangle in the window's points, from the top left of its content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What the web view tells its caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The page asked to open this address, and the navigation was
    /// cancelled: the caller may offer it to the person outside the view.
    Asked(String),
    /// WebKit ended the page's process (a page that ran away, a crash).
    Stopped,
    /// The cage could not be set up, so nothing was loaded.
    Failed(String),
}

/// A page can ask to open addresses faster than its caller reads them. Keep
/// a bounded tail so a burst cannot grow the window's memory without limit;
/// the caller applies the newest address, as the page head does.
const EVENT_CAPACITY: usize = 32;

fn send_event(
    tell: &async_channel::Sender<(Instant, Event)>,
    events: &async_channel::Receiver<(Instant, Event)>,
    event: Event,
) {
    let pending = (Instant::now(), event);
    if let Err(async_channel::TrySendError::Full(pending)) = tell.try_send(pending) {
        let _ = events.try_recv();
        let _ = tell.try_send(pending);
    }
}

/// The macOS version as `sw_vers` prints it: `26.5.1`, and `26.5` where the
/// patch is 0.
pub fn macos_version(major: isize, minor: isize, patch: isize) -> String {
    match patch {
        0 => format!("{major}.{minor}"),
        _ => format!("{major}.{minor}.{patch}"),
    }
}

/// Where a rectangle in the window's points stands in its view's own
/// coordinates: AppKit's run from the bottom unless the view is flipped.
pub fn frame_in(rect: Rect, parent_height: f64, flipped: bool) -> Rect {
    match flipped {
        true => rect,
        false => Rect {
            y: parent_height - rect.y - rect.height,
            ..rect
        },
    }
}

/// WebView2 can report even a scripted click as user initiated. Bound the
/// attempts for the life of the view so a click on load cannot loop.
const MAX_PAGE_RESTORES: u8 = 8;
const MAX_SCRIPT_RESTORES: u8 = 2;

/// WebView2 158 can replace the page with an error document when a link
/// is cancelled, even for the page's own script. Give scripts fewer
/// attempts and keep them from spending the person's.
#[derive(Default)]
struct WebView2Navigation {
    loaded: Cell<bool>,
    cancelled_by_user: Cell<Option<bool>>,
    restoring: Cell<bool>,
    user_attempts: Cell<u8>,
    script_attempts: Cell<u8>,
}

impl WebView2Navigation {
    fn starting(&self, cage: &Cage, url: &str, user_initiated: bool) -> Navigation {
        let decided = if url == PAGE_URL && self.restoring.take() {
            Navigation::Load
        } else {
            (cage.navigation)(url, !self.loaded.get())
        };
        if decided == Navigation::Load {
            self.loaded.set(true);
        }
        self.cancelled_by_user
            .set((decided != Navigation::Load).then_some(user_initiated));
        decided
    }

    fn completed(&self, success: bool) -> bool {
        let restore = self.cancelled_by_user.take().is_some_and(|user| {
            let (attempts, limit) = if user {
                (&self.user_attempts, MAX_PAGE_RESTORES)
            } else {
                (&self.script_attempts, MAX_SCRIPT_RESTORES)
            };
            if success || attempts.get() >= limit {
                return false;
            }
            attempts.set(attempts.get() + 1);
            true
        });
        self.restoring.set(restore);
        restore
    }
}

/// The arguments WebView2's browser process is started with, beside the
/// cage the view itself holds (section 3.4). The dead proxy at `proxy`, a
/// loopback port footplate binds and never answers (belt 5), as the Mac's
/// data store has it: a connection the engine opens past the policy and
/// the answers of `WebResourceRequested` reaches nothing. WebRTC sends no
/// UDP that is not through that proxy, so no STUN packet leaves, where
/// WebKit's residue was accepted. And the engine's own network (updates of
/// its components, background requests) is off, so that what reaches the
/// proxy is the page's.
pub fn browser_arguments(proxy: u16) -> String {
    [
        format!("--proxy-server=http://127.0.0.1:{proxy}"),
        "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".into(),
        "--disable-background-networking".into(),
        "--disable-component-update".into(),
    ]
    .join(" ")
}

/// Where WebView2 keeps its browser process's own files: one folder per
/// footplate process under `%LOCALAPPDATA%`, else under the temp folder.
/// Views in one process share an environment (and its proxy arguments), but
/// another process has a different proxy port and must not share this folder.
pub fn user_data_folder(
    local_app_data: Option<&std::ffi::OsStr>,
    temp: &std::path::Path,
    process_id: u32,
) -> std::path::PathBuf {
    user_data_root(local_app_data, temp).join(process_folder(process_id))
}

/// The folder every process's folder of [`user_data_folder`] stands in.
pub fn user_data_root(
    local_app_data: Option<&std::ffi::OsStr>,
    temp: &std::path::Path,
) -> std::path::PathBuf {
    match local_app_data.filter(|d| !d.is_empty()) {
        Some(dir) => std::path::Path::new(dir).join("footplate").join("WebView2"),
        None => temp.join("footplate-WebView2"),
    }
}

fn process_folder(process_id: u32) -> String {
    format!("process-{process_id}")
}

/// Which of the folders named `names` in [`user_data_root`] a process
/// `own` removes as it starts: each `process-<pid>` whose process is not
/// `running`, which a footplate that ended left (its browser process lets
/// go of the folder only after footplate is gone, so no process removes its
/// own as it ends). Its own is its browser's to let go of first, a pid
/// that runs may be a footplate's still, or another program's that took the
/// pid, and a name of any other shape is not footplate's: those are left.
pub fn stale_folders(names: &[String], own: u32, running: impl Fn(u32) -> bool) -> Vec<String> {
    names
        .iter()
        .filter(|name| {
            name.strip_prefix("process-")
                .filter(|pid| !pid.starts_with('+') && !pid.starts_with('0'))
                .and_then(|pid| pid.parse::<u32>().ok())
                .is_some_and(|pid| pid != own && !running(pid))
        })
        .cloned()
        .collect()
}

/// The headers of an answer as WebView2's `CreateWebResourceResponse` takes
/// them: one `Name: value` a line.
pub fn header_block(headers: &[(&str, &str)]) -> String {
    headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect()
}

/// The reason phrase of a status the scheme answers with.
pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        _ => "Not Found",
    }
}

/// A rectangle in the window's points as WebView2 places a view: in the
/// window's pixels at `scale`, its edges rounded, as left, top, right and
/// bottom.
pub fn pixels(rect: Rect, scale: f64) -> (i32, i32, i32, i32) {
    let at = |v: f64| (v * scale).round() as i32;
    (
        at(rect.x),
        at(rect.y),
        at(rect.x + rect.width),
        at(rect.y + rect.height),
    )
}

/// What a script returned, as WebView2's `ExecuteScript` hands it (JSON),
/// where it is a string: the Mac's `evaluate` hands strings alone too.
pub fn script_text(json: &str) -> Option<String> {
    match serde_json::from_str(json) {
        Ok(serde_json::Value::String(text)) => Some(text),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
pub use mac::{WebView, this_mac};

#[cfg(windows)]
pub use win::{WebView, this_runtime};

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::Cell;
    use std::ffi::{c_char, c_void};
    use std::net::TcpListener;
    use std::time::Instant;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{
        AllocAnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class,
        msg_send, sel,
    };
    use objc2_app_kit::NSView;
    #[cfg(debug_assertions)]
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
    use objc2_foundation::{
        NSArray, NSBundle, NSData, NSDictionary, NSError, NSHTTPURLResponse, NSPoint,
        NSProcessInfo, NSRect, NSSize, NSString, NSURL, NSURLRequest,
    };
    use objc2_web_kit::{
        WKAudiovisualMediaTypes, WKContentRuleList, WKContentRuleListStore, WKFrameInfo,
        WKMediaCaptureType, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
        WKNavigationResponse, WKNavigationResponsePolicy, WKOpenPanelParameters,
        WKPermissionDecision, WKSecurityOrigin, WKUIDelegate, WKURLSchemeHandler, WKURLSchemeTask,
        WKUserContentController, WKWebView, WKWebViewConfiguration, WKWebsiteDataStore,
        WKWindowFeatures,
    };
    use raw_window_handle::RawWindowHandle;

    use super::{
        Cage, Event, Navigation, PAGE_URL, Rect, SCHEME, answer, frame_in, macos_version,
        send_event,
    };

    /// The identifier the compiled rule list is kept under in WebKit's own
    /// store: one list, compiled again at each start from `Cage::rules`.
    const RULES_ID: &str = "footplate-page-cage";

    /// The macOS version and the WebKit build loaded into this process: the
    /// pair `web_view_allowed` takes. The build is the framework's own
    /// `CFBundleVersion`, read from the bundle `WKWebView` was loaded from,
    /// which a Safari update replaces on an older macOS.
    pub fn this_mac() -> (String, String) {
        let v = NSProcessInfo::processInfo().operatingSystemVersion();
        let macos = macos_version(v.majorVersion, v.minorVersion, v.patchVersion);
        // SAFETY: a class that is loaded, since it was just named.
        let bundle = unsafe { NSBundle::bundleForClass(WKWebView::class()) };
        let build = bundle
            .objectForInfoDictionaryKey(&NSString::from_str("CFBundleVersion"))
            .and_then(|v| v.downcast::<NSString>().ok())
            .map(|v| v.to_string())
            .unwrap_or_default();
        (macos, build)
    }

    struct Served {
        cage: Cage,
        document: Vec<u8>,
    }

    define_class!(
        // Answers `yardr-page:`: the one document at the page's address,
        // anything else 404 (`answer`). In footplate's own process, so no
        // request on the scheme leaves the machine.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "FootplatePageScheme"]
        #[ivars = Served]
        struct Scheme;

        unsafe impl NSObjectProtocol for Scheme {}

        unsafe impl WKURLSchemeHandler for Scheme {
            #[unsafe(method(webView:startURLSchemeTask:))]
            fn start(&self, _view: &WKWebView, task: &ProtocolObject<dyn WKURLSchemeTask>) {
                // SAFETY: the task is WebKit's, live for this call.
                let request = unsafe { task.request() };
                let Some(url) = request.URL() else {
                    return;
                };
                let address = url
                    .absoluteString()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let served = self.ivars();
                let said = answer(&served.cage, &address, &served.document);
                let keys: Vec<Retained<NSString>> = said
                    .headers
                    .iter()
                    .map(|(k, _)| NSString::from_str(k))
                    .collect();
                let values: Vec<Retained<NSString>> = said
                    .headers
                    .iter()
                    .map(|(_, v)| NSString::from_str(v))
                    .collect();
                let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
                let values: Vec<&NSString> = values.iter().map(|v| &**v).collect();
                let fields = NSDictionary::from_slices(&keys, &values);
                let response = NSHTTPURLResponse::initWithURL_statusCode_HTTPVersion_headerFields(
                    NSHTTPURLResponse::alloc(),
                    &url,
                    said.status as isize,
                    Some(&NSString::from_str("HTTP/1.1")),
                    Some(&fields),
                );
                let Some(response) = response else {
                    return;
                };
                // SAFETY: the calls WebKit asks of a task, in order, once.
                unsafe {
                    task.didReceiveResponse(&response);
                    if !said.body.is_empty() {
                        task.didReceiveData(&NSData::with_bytes(said.body));
                    }
                    task.didFinish();
                }
            }

            #[unsafe(method(webView:stopURLSchemeTask:))]
            fn stop(&self, _view: &WKWebView, _task: &ProtocolObject<dyn WKURLSchemeTask>) {}
        }
    );

    struct Watch {
        navigation: fn(&str, bool) -> Navigation,
        loaded: Cell<bool>,
        tell: async_channel::Sender<(Instant, Event)>,
        events: async_channel::Receiver<(Instant, Event)>,
    }

    define_class!(
        // The web view's navigation and UI delegate: the cage's navigation
        // rule (belt 6), no new window (7), no capture, file or fullscreen
        // (8), no download (9), and the page's process ending.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "FootplatePageWatch"]
        #[ivars = Watch]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl WKNavigationDelegate for Delegate {
            #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
            fn action(
                &self,
                _view: &WKWebView,
                action: &WKNavigationAction,
                decide: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>,
            ) {
                // SAFETY: the action is WebKit's, live for this call.
                let request = unsafe { action.request() };
                let address = request
                    .URL()
                    .and_then(|url| url.absoluteString())
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let watch = self.ivars();
                // Never `Download`, so no navigation becomes one (belt 9),
                // and never the system's opener.
                let policy = match (watch.navigation)(&address, !watch.loaded.get()) {
                    Navigation::Load => {
                        watch.loaded.set(true);
                        WKNavigationActionPolicy::Allow
                    }
                    Navigation::Ask => {
                        send_event(&watch.tell, &watch.events, Event::Asked(address));
                        WKNavigationActionPolicy::Cancel
                    }
                    Navigation::Refuse => WKNavigationActionPolicy::Cancel,
                };
                decide.call((policy,));
            }

            #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
            fn response(
                &self,
                _view: &WKWebView,
                response: &WKNavigationResponse,
                decide: &block2::DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
            ) {
                // Only the page's own document, as a page the engine shows:
                // anything it would save is cancelled (belt 9).
                // SAFETY: the response is WebKit's, live for this call.
                let (url, shows) = unsafe {
                    (
                        response
                            .response()
                            .URL()
                            .and_then(|url| url.absoluteString())
                            .map(|s| s.to_string()),
                        response.canShowMIMEType(),
                    )
                };
                let policy = match url.as_deref() == Some(PAGE_URL) && shows {
                    true => WKNavigationResponsePolicy::Allow,
                    false => WKNavigationResponsePolicy::Cancel,
                };
                decide.call((policy,));
            }

            #[unsafe(method(webViewWebContentProcessDidTerminate:))]
            fn ended(&self, _view: &WKWebView) {
                let watch = self.ivars();
                send_event(&watch.tell, &watch.events, Event::Stopped);
            }
        }

        unsafe impl WKUIDelegate for Delegate {
            // No window of the page's: one would be held to none of this.
            #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
            fn window(
                &self,
                _view: &WKWebView,
                _configuration: &WKWebViewConfiguration,
                _action: &WKNavigationAction,
                _features: &WKWindowFeatures,
            ) -> Option<Retained<WKWebView>> {
                None
            }

            // footplate holds the microphone's consent for voice: a page
            // gets none of it, nor the camera.
            #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
            fn capture(
                &self,
                _view: &WKWebView,
                _origin: &WKSecurityOrigin,
                _frame: &WKFrameInfo,
                _kind: WKMediaCaptureType,
                decide: &block2::DynBlock<dyn Fn(WKPermissionDecision)>,
            ) {
                decide.call((WKPermissionDecision::Deny,));
            }

            // No file of the person's: the panel is answered as cancelled.
            #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
            fn files(
                &self,
                _view: &WKWebView,
                _parameters: &WKOpenPanelParameters,
                _frame: &WKFrameInfo,
                done: &block2::DynBlock<dyn Fn(*mut NSArray<NSURL>)>,
            ) {
                done.call((std::ptr::null_mut(),));
            }
        }
    );

    /// A page drawn in a `WKWebView` over a window, held to a cage, for as
    /// long as this is held: dropping it takes the view out of the window.
    /// Kept by its caller (the `Footplate`), not in a global, so two places
    /// may each hold one. One document for its life: another page, or
    /// another version, is another `WebView`, so nothing carries over.
    pub struct WebView {
        view: Retained<WKWebView>,
        parent: Retained<NSView>,
        events: async_channel::Receiver<(Instant, Event)>,
        // WebKit keeps no strong reference to its delegates or its handler.
        _scheme: Retained<Scheme>,
        _delegate: Retained<Delegate>,
        /// The dead proxy's port: bound, so no other program takes it, and
        /// never answered.
        proxy: Option<TcpListener>,
    }

    impl WebView {
        /// Makes the web view as a subview of the window's `NSView`, at
        /// `rect`, and loads `document` at the page's address once the
        /// cage's rule list is compiled. An `Err` where the handle is not
        /// AppKit's or not on the main thread; a rule list that fails to
        /// compile loads nothing, and says so as `Event::Failed`.
        pub fn new(
            parent: RawWindowHandle,
            rect: Rect,
            cage: Cage,
            document: Vec<u8>,
        ) -> Result<WebView, String> {
            let RawWindowHandle::AppKit(handle) = parent else {
                return Err("a web view needs an AppKit window".into());
            };
            let main_thread =
                MainThreadMarker::new().ok_or("a web view is made on the main thread")?;
            // SAFETY: the handle's view is the window's, live while the
            // window is; it is retained here for as long as this is held.
            let parent: Retained<NSView> =
                unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
                    .ok_or("the window has no view")?;
            let (tell, events) = async_channel::bounded(super::EVENT_CAPACITY);

            let configuration = unsafe { WKWebViewConfiguration::new(main_thread) };
            // SAFETY: setters of a configuration made just above, on the
            // main thread, before any web view is made from it.
            unsafe {
                // Belt 3: a store that keeps nothing, one per web view.
                let store = WKWebsiteDataStore::nonPersistentDataStore(main_thread);
                let proxy = dead_proxy(&store);
                configuration.setWebsiteDataStore(&store);
                // Belt 2: a controller of the view's own, with no message
                // handler and no user script, ever.
                let contents = WKUserContentController::new(main_thread);
                configuration.setUserContentController(&contents);
                let scheme = Scheme::alloc(main_thread).set_ivars(Served { cage, document });
                let scheme: Retained<Scheme> = msg_send![super(scheme), init];
                configuration.setURLSchemeHandler_forURLScheme(
                    Some(ProtocolObject::from_ref(&*scheme)),
                    &NSString::from_str(SCHEME),
                );
                configuration
                    .setMediaTypesRequiringUserActionForPlayback(WKAudiovisualMediaTypes::All);
                configuration.setAllowsAirPlayForMediaPlayback(false);
                let preferences = configuration.preferences();
                preferences.setElementFullscreenEnabled(false);
                preferences.setJavaScriptCanOpenWindowsAutomatically(false);
                // Safe Browsing asks Apple's servers about addresses; the
                // page loads none.
                preferences.setFraudulentWebsiteWarningEnabled(false);

                let delegate = Delegate::alloc(main_thread).set_ivars(Watch {
                    navigation: cage.navigation,
                    loaded: Cell::new(false),
                    tell: tell.clone(),
                    events: events.clone(),
                });
                let delegate: Retained<Delegate> = msg_send![super(delegate), init];

                let view = WKWebView::initWithFrame_configuration(
                    WKWebView::alloc(main_thread),
                    NSRect::ZERO,
                    &configuration,
                );
                view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                view.setUIDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                view.setAllowsBackForwardNavigationGestures(false);
                view.setAllowsMagnification(false);
                parent.addSubview(&view);
                let web = WebView {
                    view,
                    parent,
                    events: events.clone(),
                    _scheme: scheme,
                    _delegate: delegate,
                    proxy,
                };
                web.place(rect);
                web.load_caged(contents, cage.rules, tell, events, main_thread);
                Ok(web)
            }
        }

        /// Belt 4: compiles the cage's rule list into the view's controller
        /// and only then loads the page, so that no load runs before the
        /// rules stand. A list that fails to compile loads nothing.
        fn load_caged(
            &self,
            contents: Retained<WKUserContentController>,
            rules: &str,
            tell: async_channel::Sender<(Instant, Event)>,
            events: async_channel::Receiver<(Instant, Event)>,
            main_thread: MainThreadMarker,
        ) {
            // SAFETY: WebKit's store, asked on the main thread.
            let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(main_thread) }) else {
                send_event(
                    &tell,
                    &events,
                    Event::Failed("WebKit has no rule store".into()),
                );
                return;
            };
            let view = self.view.clone();
            let compiled =
                RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
                    // SAFETY: WebKit hands a valid list, or an error, for this
                    // call; the list is retained by the controller it is added to.
                    match unsafe { list.as_ref() } {
                        Some(list) => unsafe {
                            contents.addContentRuleList(list);
                            let url = NSURL::URLWithString(&NSString::from_str(PAGE_URL));
                            if let Some(url) = url {
                                view.loadRequest(&NSURLRequest::requestWithURL(&url));
                            }
                        },
                        None => {
                            let why = unsafe { error.as_ref() }
                                .map(|e| e.localizedDescription().to_string())
                                .unwrap_or_else(|| "the page's rules did not compile".into());
                            send_event(&tell, &events, Event::Failed(why));
                        }
                    }
                });
            // SAFETY: the store's call, with a block that outlives it.
            unsafe {
                store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                    Some(&NSString::from_str(RULES_ID)),
                    Some(&NSString::from_str(rules)),
                    Some(&compiled),
                );
            }
        }

        /// Sets the view's frame to `rect`, in the window's points from the
        /// top left of its content: each frame, from where the page's
        /// element was laid out.
        pub fn place(&self, rect: Rect) {
            let bounds = self.parent.bounds();
            let at = frame_in(rect, bounds.size.height, self.parent.isFlipped());
            self.view.setFrame(NSRect::new(
                NSPoint::new(at.x, at.y),
                NSSize::new(at.width, at.height),
            ));
        }

        /// Hides the view while a layer of the window's stands over its
        /// rectangle, and shows it after: a native view stands above
        /// everything gpui draws. Hiding is not unloading.
        pub fn hide(&self, hidden: bool) {
            self.view.setHidden(hidden);
        }

        /// Gives the keyboard back to the window's own view, where the page
        /// holds it: a click on the page gave it the page, and a press
        /// outside it is the person's to take back.
        pub fn keys_back(&self) {
            let Some(window) = self.view.window() else {
                return;
            };
            let in_page = window
                .firstResponder()
                .and_then(|first| first.downcast::<NSView>().ok())
                .is_some_and(|first| first.isDescendantOf(&self.view));
            if in_page {
                window.makeFirstResponder(Some(&self.parent));
            }
        }

        /// What the view tells, as it tells it: the caller waits on this in
        /// place of asking `told` at each frame. One receiver of the view's
        /// own, so that what one reads the other does not.
        pub fn events(&self) -> async_channel::Receiver<(Instant, Event)> {
            self.events.clone()
        }

        /// What the view has told since it was last asked, each with when:
        /// an address asked for stands from then (`ask_ready`). A burst
        /// retains its most recent `EVENT_CAPACITY` events.
        pub fn told(&self) -> Vec<(Instant, Event)> {
            std::iter::from_fn(|| self.events.try_recv().ok()).collect()
        }

        /// The dead proxy's listener, which the proof accepts on to count
        /// what reached it. None before macOS 14.
        #[cfg(debug_assertions)]
        pub fn proxy(&self) -> Option<&TcpListener> {
            self.proxy.as_ref()
        }

        /// The window's number, which `screencapture -l` takes, for the
        /// proof's shot.
        #[cfg(debug_assertions)]
        pub fn window_number(&self) -> Option<isize> {
            self.view.window().map(|w| w.windowNumber())
        }

        /// Posts a person's mouse move at `at`, in the page's points, to the
        /// view, as the pointer coming to rest over a link: for the proof.
        #[cfg(debug_assertions)]
        pub fn hover_at(&self, at: (f64, f64)) {
            if let Some(event) = self.mouse(NSEventType::MouseMoved, at) {
                self.view.mouseMoved(&event);
            }
        }

        /// Posts a person's click at `at`, in the page's points, to the
        /// view, as AppKit hands a press on it: for the proof.
        #[cfg(debug_assertions)]
        pub fn click_at(&self, at: (f64, f64)) {
            if let Some(down) = self.mouse(NSEventType::LeftMouseDown, at) {
                self.view.mouseDown(&down);
            }
            if let Some(up) = self.mouse(NSEventType::LeftMouseUp, at) {
                self.view.mouseUp(&up);
            }
        }

        /// Writes what the view draws to `path` as a TIFF, and says whether
        /// it did: the proof's picture where the screen cannot be shot.
        #[cfg(debug_assertions)]
        pub fn snapshot(&self, path: &std::path::Path, done: impl Fn(bool) + 'static) {
            let path = NSString::from_str(&path.to_string_lossy());
            let block = RcBlock::new(move |image: *mut objc2_app_kit::NSImage, _: *mut NSError| {
                // SAFETY: WebKit hands a valid image or none for this call.
                let written = unsafe { image.as_ref() }
                    .and_then(|image| image.TIFFRepresentation())
                    .is_some_and(|data| data.writeToFile_atomically(&path, true));
                done(written);
            });
            // SAFETY: the view's call, on the main thread.
            unsafe {
                self.view
                    .takeSnapshotWithConfiguration_completionHandler(None, &block);
            }
        }

        #[cfg(debug_assertions)]
        fn mouse(&self, kind: NSEventType, at: (f64, f64)) -> Option<Retained<NSEvent>> {
            let window = self.view.window()?;
            let point = self
                .view
                .convertPoint_toView(NSPoint::new(at.0, at.1), None);
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind,
                point,
                NSEventModifierFlags::empty(),
                0.,
                window.windowNumber(),
                None,
                0,
                1,
                1.,
            )
        }

        /// Runs `script` in the page and hands what it returned as text, for
        /// the proof alone: in a release build the app never reaches into a
        /// page (belt 2).
        #[cfg(debug_assertions)]
        pub fn evaluate(&self, script: &str, done: impl Fn(Option<String>) + 'static) {
            let block = RcBlock::new(move |value: *mut AnyObject, _error: *mut NSError| {
                // SAFETY: WebKit hands a valid object or none for this call.
                let text = unsafe { value.as_ref() }
                    .and_then(|v| v.downcast_ref::<NSString>())
                    .map(|v| v.to_string());
                done(text);
            });
            // SAFETY: the view's call, on the main thread.
            unsafe {
                self.view.evaluateJavaScript_completionHandler(
                    &NSString::from_str(script),
                    Some(&block),
                );
            }
        }
    }

    impl Drop for WebView {
        fn drop(&mut self) {
            // SAFETY: the view's own calls, on the main thread it was made on.
            unsafe {
                self.view.stopLoading();
                self.view.setNavigationDelegate(None);
                self.view.setUIDelegate(None);
            }
            self.view.removeFromSuperview();
        }
    }

    #[link(name = "Network", kind = "framework")]
    unsafe extern "C" {
        fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> *mut AnyObject;
    }

    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    /// dlsym's handle that searches every image loaded.
    const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

    /// Belt 5: on macOS 14 and later, the store's connections go through a
    /// proxy at a loopback port footplate binds and never answers, as the
    /// Android page view does: a connection the engine opens past the
    /// policy and the rules reaches nothing. The listener is handed back to
    /// be held as long as the view; None where the system has no proxy
    /// configuration, which macOS 13 has not.
    unsafe fn dead_proxy(store: &WKWebsiteDataStore) -> Option<TcpListener> {
        // macOS 14's, so looked up rather than linked: a macOS 13 would
        // not start a program that names it.
        let create = unsafe {
            dlsym(
                RTLD_DEFAULT,
                c"nw_proxy_config_create_http_connect".as_ptr(),
            )
        };
        if create.is_null() || !store.respondsToSelector(sel!(setProxyConfigurations:)) {
            return None;
        }
        type Create = unsafe extern "C" fn(*mut AnyObject, *mut AnyObject) -> *mut AnyObject;
        // SAFETY: the symbol is Network's function of this signature.
        let create: Create = unsafe { std::mem::transmute(create) };
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = listener.local_addr().ok()?.port();
        let port = std::ffi::CString::new(port.to_string()).ok()?;
        // SAFETY: Network's calls; each returns an object of its own (+1),
        // which Retained takes over.
        unsafe {
            let endpoint = Retained::from_raw(nw_endpoint_create_host(
                c"127.0.0.1".as_ptr(),
                port.as_ptr(),
            ))?;
            let config = Retained::from_raw(create(
                Retained::as_ptr(&endpoint).cast_mut(),
                std::ptr::null_mut(),
            ))?;
            let configs = NSArray::from_retained_slice(&[config]);
            let _: () = msg_send![store, setProxyConfigurations: &*configs];
        }
        Some(listener)
    }
}

#[cfg(windows)]
mod win {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::net::TcpListener;
    use std::rc::Rc;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use raw_window_handle::RawWindowHandle;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PERMISSION_STATE_DENY,
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, CreateCoreWebView2EnvironmentWithOptions,
        GetAvailableCoreWebView2BrowserVersionString, ICoreWebView2, ICoreWebView2_4,
        ICoreWebView2_18, ICoreWebView2_27, ICoreWebView2Controller, ICoreWebView2Controller4,
        ICoreWebView2Environment, ICoreWebView2Environment5, ICoreWebView2Environment10,
        ICoreWebView2EnvironmentOptions, ICoreWebView2Settings3, ICoreWebView2Settings4,
        ICoreWebView2Settings5, ICoreWebView2Settings6, ICoreWebView2Settings8,
    };
    use webview2_com::{
        BrowserProcessExitedEventHandler, CoreWebView2CustomSchemeRegistration,
        CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
        CreateCoreWebView2EnvironmentCompletedHandler, DownloadStartingEventHandler,
        LaunchingExternalUriSchemeEventHandler, NavigationCompletedEventHandler,
        NavigationStartingEventHandler, NewWindowRequestedEventHandler,
        PermissionRequestedEventHandler, ProcessFailedEventHandler,
        ScreenCaptureStartingEventHandler, WebResourceRequestedEventHandler, take_pwstr,
    };
    use windows::Win32::Foundation::{E_POINTER, HWND, RECT};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
    use windows::Win32::UI::Shell::SHCreateMemStream;
    use windows::Win32::UI::WindowsAndMessaging::IsChild;
    use windows::core::{HSTRING, Interface, PCWSTR, PWSTR};

    use super::{
        Cage, Event, Navigation, PAGE_URL, Rect, SCHEME, WebView2Navigation, answer,
        browser_arguments, header_block, pixels, reason, send_event, stale_folders,
        user_data_folder, user_data_root,
    };

    /// WebView2 uses the UI thread's STA and message pump. Keep one COM
    /// initialization for that thread, rather than incrementing COM's count
    /// every time a page is opened; balance our call when the thread exits.
    struct ComApartment;

    impl Drop for ComApartment {
        fn drop(&mut self) {
            // SAFETY: this guard is thread-local and balances its own
            // successful CoInitializeEx call on the same thread.
            unsafe { CoUninitialize() };
        }
    }

    thread_local! {
        static APARTMENT: Result<ComApartment, String> = {
            // SAFETY: WebView2 requires the host window's thread to be STA.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .map(|| ComApartment)
                .map_err(|err| format!("WebView2 needs a single-threaded COM apartment: {}", err.message()))
        };
    }

    fn ensure_apartment() -> Result<(), String> {
        APARTMENT.with(|apartment| match apartment {
            Ok(_) => Ok(()),
            Err(why) => Err(why.clone()),
        })
    }

    /// The WebView2 runtime this machine has, by its full version
    /// (`143.0.3650.80`): the key `webview2_allowed` takes. None where there
    /// is none; footplate installs none.
    pub fn this_runtime() -> Option<String> {
        let mut version = PWSTR::null();
        // SAFETY: the loader's call, with a string it allocates for us.
        unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version) }
            .ok()?;
        let version = take_pwstr(version);
        (!version.is_empty()).then_some(version)
    }

    /// Belt 5's dead proxy: one loopback port for the process, bound and
    /// never answered. One, since every WebView2 of a process that shares
    /// a folder must be started with the same arguments.
    fn dead_proxy() -> Option<&'static TcpListener> {
        static PROXY: OnceLock<Option<TcpListener>> = OnceLock::new();
        PROXY
            .get_or_init(|| TcpListener::bind("127.0.0.1:0").ok())
            .as_ref()
    }

    /// The views of this process that stand: its folder is removed when
    /// WebView2's browser process exits with none standing, since a view made
    /// meanwhile starts another in the same folder.
    static LIVE: AtomicUsize = AtomicUsize::new(0);

    thread_local! {
        /// The newest environment, held so that its BrowserProcessExited is
        /// told: WebView2 tells an environment's events only while it is
        /// held.
        static KEPT: RefCell<Option<ICoreWebView2Environment>> = const { RefCell::new(None) };
    }

    /// Says what became of a folder in the log, as footplate's other
    /// sayings are kept.
    fn say(line: &str) {
        crate::log::say(
            |text| eprintln!("{text}"),
            crate::log::file().as_deref(),
            line,
        );
    }

    /// Removes a folder of WebView2's; one that cannot go (in use, or not
    /// footplate's to remove) is left and said, and is no error.
    fn remove_folder(folder: &std::path::Path) {
        match std::fs::remove_dir_all(folder) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => say(&format!(
                "WebView2's folder {} was left: {err}",
                folder.display()
            )),
        }
    }

    /// Whether a process `pid` runs. One that cannot be asked about (another
    /// user's) is taken as running, so that its folder is left.
    fn process_running(pid: u32) -> bool {
        use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, STILL_ACTIVE};
        use windows::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        // SAFETY: the system's calls, with a handle closed before it returns.
        match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            Ok(handle) => unsafe {
                let mut code = 0u32;
                let read = GetExitCodeProcess(handle, &mut code).is_ok();
                let _ = CloseHandle(handle);
                !read || code == STILL_ACTIVE.0 as u32
            },
            Err(err) => err.code() != ERROR_INVALID_PARAMETER.to_hresult(),
        }
    }

    /// Once a process, as its first view is made: removes the folders that
    /// footplates which ended left ([`stale_folders`]), on a thread of its
    /// own, since a folder of WebView2's is many files.
    fn sweep_once() {
        static SWEPT: std::sync::Once = std::sync::Once::new();
        SWEPT.call_once(|| {
            std::thread::spawn(|| {
                let root = user_data_root(
                    std::env::var_os("LOCALAPPDATA").as_deref(),
                    &std::env::temp_dir(),
                );
                let Ok(entries) = std::fs::read_dir(&root) else {
                    return;
                };
                let names: Vec<String> = entries
                    .flatten()
                    .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                    .filter_map(|entry| entry.file_name().into_string().ok())
                    .collect();
                for name in stale_folders(&names, std::process::id(), process_running) {
                    remove_folder(&root.join(name));
                }
            });
        });
    }

    /// Removes this process's folder once WebView2's browser process has
    /// exited, and so let go of it, where no view stands then.
    fn remove_when_exited(environment: &ICoreWebView2Environment, folder: std::path::PathBuf) {
        let Ok(environment5) = environment.cast::<ICoreWebView2Environment5>() else {
            return;
        };
        let handler = BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
            if LIVE.load(Ordering::SeqCst) == 0 {
                remove_folder(&folder);
            }
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: the environment's call, on the thread it answered on.
        if unsafe { environment5.add_BrowserProcessExited(&handler, &mut token) }.is_ok() {
            KEPT.with(|kept| *kept.borrow_mut() = Some(environment.clone()));
        }
    }

    /// A profile name no other view of this run has: each view is an
    /// InPrivate profile of its own (belt 3), so no two pages share a
    /// store while both stand.
    fn profile_name() -> String {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        format!("page{}", NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Callbacks keep the proof's counts and times, never the view that
    /// owns the callbacks. Only the initial proof window needs the trace.
    #[cfg(debug_assertions)]
    #[derive(Default)]
    struct Proof {
        web_messages: Cell<usize>,
        startup: Option<RefCell<Vec<(Instant, String)>>>,
    }

    #[cfg(debug_assertions)]
    impl Proof {
        fn record(&self, stage: impl Into<String>) {
            if let Some(startup) = &self.startup {
                startup.borrow_mut().push((Instant::now(), stage.into()));
            }
        }
    }

    /// What the view and its handlers share: the controller once WebView2
    /// has made it, and where and whether it is to stand until then.
    struct Shared {
        parent: HWND,
        controller: RefCell<Option<ICoreWebView2Controller>>,
        view: RefCell<Option<ICoreWebView2>>,
        #[cfg(debug_assertions)]
        proof: Rc<Proof>,
        rect: Cell<Rect>,
        hidden: Cell<bool>,
        /// Dropped before WebView2 answered: what it makes is closed.
        gone: Cell<bool>,
    }

    impl Shared {
        fn place(&self) {
            let Some(controller) = self.controller.borrow().clone() else {
                return;
            };
            // SAFETY: the window's own call, on its thread.
            let dpi = unsafe { GetDpiForWindow(self.parent) };
            let scale = match dpi {
                0 => 1.,
                dpi => f64::from(dpi) / 96.,
            };
            let (left, top, right, bottom) = pixels(self.rect.get(), scale);
            // SAFETY: the controller's calls, on the thread that made it.
            unsafe {
                let _ = controller.SetBounds(RECT {
                    left,
                    top,
                    right,
                    bottom,
                });
                let _ = controller.SetIsVisible(!self.hidden.get());
            }
        }
    }

    /// A page drawn in a WebView2 over a window, held to a cage, for as long
    /// as this is held: dropping it closes the view. Kept by its caller, as
    /// the Mac's is. One document for its life.
    pub struct WebView {
        shared: Rc<Shared>,
        events: async_channel::Receiver<(Instant, Event)>,
    }

    struct Document {
        page: Vec<u8>,
        // Only the proof has a different timer to run on the first
        // restore. The page itself has no storage across loads.
        #[cfg(debug_assertions)]
        links: Option<[Vec<u8>; 2]>,
    }

    impl WebView {
        /// Makes the web view as a child of the window at `rect`, and loads
        /// `document` at the page's address once WebView2 has made it and
        /// the cage stands. An `Err` where the handle is not a Win32 window
        /// or WebView2 refused at once; what fails later loads nothing and
        /// says so as `Event::Failed`.
        pub fn new(
            parent: RawWindowHandle,
            rect: Rect,
            cage: Cage,
            document: Vec<u8>,
        ) -> Result<WebView, String> {
            let RawWindowHandle::Win32(handle) = parent else {
                return Err("a web view needs a Win32 window".into());
            };
            let parent = HWND(handle.hwnd.get() as *mut c_void);
            Self::open(
                parent,
                rect,
                cage,
                Document {
                    page: document,
                    #[cfg(debug_assertions)]
                    links: None,
                },
            )
        }

        /// A fresh view for two of the proof's scripted links. It shares
        /// the window and the dead proxy, but has its own restore limits.
        #[cfg(debug_assertions)]
        pub fn link_pair(&self, page: Vec<u8>, links: [Vec<u8>; 2]) -> Result<WebView, String> {
            Self::open(
                self.shared.parent,
                self.shared.rect.get(),
                Cage::PAGE,
                Document {
                    page,
                    links: Some(links),
                },
            )
        }

        fn open(
            parent: HWND,
            rect: Rect,
            cage: Cage,
            document: Document,
        ) -> Result<WebView, String> {
            ensure_apartment()?;
            let proxy = dead_proxy()
                .and_then(|p| p.local_addr().ok())
                .map(|a| a.port())
                .ok_or("the page's dead proxy could not be bound")?;
            let (tell, events) = async_channel::bounded(super::EVENT_CAPACITY);
            let shared = Rc::new(Shared {
                parent,
                controller: RefCell::default(),
                view: RefCell::default(),
                #[cfg(debug_assertions)]
                proof: Rc::new(Proof {
                    startup: (document.links.is_none()
                        && std::env::var_os("FOOTPLATE_PAGE_CAGE").is_some())
                    .then(RefCell::default),
                    ..Default::default()
                }),
                rect: Cell::new(rect),
                hidden: Cell::new(false),
                gone: Cell::new(false),
            });

            let options = CoreWebView2EnvironmentOptions::default();
            let scheme = CoreWebView2CustomSchemeRegistration::new(SCHEME.to_string());
            // SAFETY: setters of options made just above, before WebView2
            // reads them.
            unsafe {
                options.set_additional_browser_arguments(browser_arguments(proxy));
                scheme.set_has_authority_component(true);
                options.set_scheme_registrations(vec![Some(scheme.into())]);
            }
            let options: ICoreWebView2EnvironmentOptions = options.into();
            sweep_once();
            let folder = user_data_folder(
                std::env::var_os("LOCALAPPDATA").as_deref(),
                &std::env::temp_dir(),
                std::process::id(),
            );
            let removed = folder.clone();
            let folder = HSTRING::from(folder.as_os_str());

            let made = shared.clone();
            let document = Rc::new(document);
            let (told, heard) = (tell.clone(), events.clone());
            let created = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
                move |result, environment| {
                    let failed = |why: String| send_event(&told, &heard, Event::Failed(why));
                    let environment = match (result, environment) {
                        (Ok(()), Some(environment)) => environment,
                        (Err(err), _) => {
                            failed(format!("WebView2 did not start: {}", err.message()));
                            return Ok(());
                        }
                        (Ok(()), None) => {
                            failed("WebView2 did not start".into());
                            return Ok(());
                        }
                    };
                    #[cfg(debug_assertions)]
                    made.proof.record("environment created");
                    remove_when_exited(&environment, removed.clone());
                    if made.gone.get() {
                        return Ok(());
                    }
                    if let Err(why) = controller_for(
                        &environment,
                        made.clone(),
                        cage,
                        document.clone(),
                        told.clone(),
                        heard.clone(),
                    ) {
                        failed(why);
                    }
                    Ok(())
                },
            ));
            LIVE.fetch_add(1, Ordering::SeqCst);
            #[cfg(debug_assertions)]
            shared.proof.record("environment requested");
            // SAFETY: the loader's call; the handler holds what it needs.
            unsafe {
                CreateCoreWebView2EnvironmentWithOptions(
                    PCWSTR::null(),
                    &folder,
                    &options,
                    &created,
                )
            }
            .map_err(|err| {
                LIVE.fetch_sub(1, Ordering::SeqCst);
                format!("WebView2 did not start: {}", err.message())
            })?;
            Ok(WebView { shared, events })
        }

        /// Stands the view at `rect`, in the window's points from the top
        /// left of its content: each frame, where its element was laid out.
        pub fn place(&self, rect: Rect) {
            self.shared.rect.set(rect);
            self.shared.place();
        }

        /// Hides the view while a layer of the window's stands over its
        /// rectangle, and shows it after. Hiding is not unloading.
        pub fn hide(&self, hidden: bool) {
            self.shared.hidden.set(hidden);
            self.shared.place();
        }

        /// Gives the keyboard back to the window, where the page holds it:
        /// the focus is in the view's own window, a child of footplate's.
        pub fn keys_back(&self) {
            let parent = self.shared.parent;
            // SAFETY: the window manager's calls, on the window's thread.
            unsafe {
                let focus = GetFocus();
                if !focus.is_invalid() && focus != parent && IsChild(parent, focus).as_bool() {
                    let _ = SetFocus(Some(parent));
                }
            }
        }

        /// What the view tells, as it tells it.
        pub fn events(&self) -> async_channel::Receiver<(Instant, Event)> {
            self.events.clone()
        }

        /// What the view has told since it was last asked, each with when.
        #[cfg(debug_assertions)]
        pub fn told(&self) -> Vec<(Instant, Event)> {
            std::iter::from_fn(|| self.events.try_recv().ok()).collect()
        }

        /// The dead proxy's listener, which the proof accepts on to count
        /// what reached it.
        #[cfg(debug_assertions)]
        pub fn proxy(&self) -> Option<&TcpListener> {
            dead_proxy()
        }

        /// Messages that reached the host over the life of this view,
        /// including any before a restore. Belt 2 should keep this at zero.
        #[cfg(debug_assertions)]
        pub fn web_messages(&self) -> usize {
            self.shared.proof.web_messages.get()
        }

        #[cfg(debug_assertions)]
        pub fn startup(&self) -> Vec<(Instant, String)> {
            self.shared
                .proof
                .startup
                .as_ref()
                .map(RefCell::take)
                .unwrap_or_default()
        }

        /// Runs `script` in the page and hands what it returned where that
        /// is text, for the proof alone: in a release build the app never
        /// reaches into a page (belt 2). Distinguish a refusal to start
        /// from an error or a non-text answer in the callback.
        #[cfg(debug_assertions)]
        pub fn evaluate(
            &self,
            script: &str,
            done: impl Fn(Result<String, &'static str>) + 'static,
        ) {
            let Some(view) = self.shared.view.borrow().clone() else {
                done(Err("no-view"));
                return;
            };
            let done = Rc::new(done);
            let answered = done.clone();
            let handler = webview2_com::ExecuteScriptCompletedHandler::create(Box::new(
                move |result, json| {
                    answered(
                        result
                            .ok()
                            .and_then(|()| super::script_text(&json))
                            .ok_or("script-error"),
                    );
                    Ok(())
                },
            ));
            // SAFETY: the view's call, on its thread.
            if unsafe { view.ExecuteScript(&HSTRING::from(script), &handler) }.is_err() {
                done(Err("refused"));
            }
        }

        /// Posts a person's mouse move at `at`, in the page's points, to the
        /// window under it, as the pointer coming to rest: for the proof.
        #[cfg(debug_assertions)]
        pub fn hover_at(&self, at: (f64, f64)) {
            use windows::Win32::UI::WindowsAndMessaging::WM_MOUSEMOVE;
            self.post(at, &[(WM_MOUSEMOVE, 0)]);
        }

        /// Sends a person's click at `at`, in the page's points, through the
        /// system input queue. WebView2 treats posted mouse messages as a
        /// script's navigation, which can replace the page when it is
        /// cancelled; an input event must be a person's for that rule.
        #[cfg(debug_assertions)]
        pub fn click_at(&self, at: (f64, f64)) {
            use windows::Win32::Foundation::POINT;
            use windows::Win32::Graphics::Gdi::ClientToScreen;
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
                SendInput,
            };
            use windows::Win32::UI::WindowsAndMessaging::{
                GetForegroundWindow, SetCursorPos, SetForegroundWindow,
            };
            let parent = self.shared.parent;
            // SAFETY: the window's own DPI and coordinate transforms.
            let dpi = unsafe { GetDpiForWindow(parent) };
            let scale = match dpi {
                0 => 1.,
                dpi => f64::from(dpi) / 96.,
            };
            let rect = self.shared.rect.get();
            let mut point = POINT {
                x: ((rect.x + at.0) * scale).round() as i32,
                y: ((rect.y + at.1) * scale).round() as i32,
            };
            // SAFETY: the page rectangle is in the parent window's client
            // coordinates; the cursor and mouse events are the proof's own.
            unsafe {
                if !ClientToScreen(parent, &mut point).as_bool() {
                    say("WebView2 proof click: ClientToScreen failed");
                    return;
                }
                let _ = SetForegroundWindow(parent);
                let foreground = GetForegroundWindow() == parent;
                if SetCursorPos(point.x, point.y).is_err() {
                    say("WebView2 proof click: SetCursorPos failed");
                    return;
                }
                let input = |flags| INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                };
                let clicks = [input(MOUSEEVENTF_LEFTDOWN), input(MOUSEEVENTF_LEFTUP)];
                let sent = SendInput(&clicks, std::mem::size_of::<INPUT>() as i32);
                say(&format!(
                    "WebView2 proof click: foreground {foreground}, SendInput {sent}/{}",
                    clicks.len()
                ));
                if sent != clicks.len() as u32 {
                    // If Windows accepted only the down event, let go of
                    // the button before the proof carries on.
                    let _ = SendInput(
                        &[input(MOUSEEVENTF_LEFTUP)],
                        std::mem::size_of::<INPUT>() as i32,
                    );
                }
            }
        }

        #[cfg(debug_assertions)]
        fn post(&self, at: (f64, f64), messages: &[(u32, usize)]) {
            use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
            use windows::Win32::Graphics::Gdi::MapWindowPoints;
            use windows::Win32::UI::WindowsAndMessaging::{
                CWP_SKIPINVISIBLE, ChildWindowFromPointEx, PostMessageW,
            };
            let parent = self.shared.parent;
            // SAFETY: the window manager's calls, on the window's thread.
            unsafe {
                let dpi = GetDpiForWindow(parent);
                let scale = match dpi {
                    0 => 1.,
                    dpi => f64::from(dpi) / 96.,
                };
                let rect = self.shared.rect.get();
                let mut point = POINT {
                    x: ((rect.x + at.0) * scale).round() as i32,
                    y: ((rect.y + at.1) * scale).round() as i32,
                };
                // The deepest window under the point: the engine's own,
                // in its process, under the view's.
                let mut window = parent;
                loop {
                    let child = ChildWindowFromPointEx(window, point, CWP_SKIPINVISIBLE);
                    if child.is_invalid() || child == window {
                        break;
                    }
                    let mut points = [point];
                    MapWindowPoints(Some(window), Some(child), &mut points);
                    point = points[0];
                    window = child;
                }
                let spot = ((point.y as u32 & 0xffff) << 16) | (point.x as u32 & 0xffff);
                for (message, keys) in messages {
                    let _ =
                        PostMessageW(Some(window), *message, WPARAM(*keys), LPARAM(spot as isize));
                }
            }
        }

        /// Writes what the view draws to `path` as a PNG, and says whether
        /// it did: the proof's picture.
        #[cfg(debug_assertions)]
        pub fn snapshot(&self, path: &std::path::Path, done: impl Fn(bool) + 'static) {
            use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
            use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
            use windows::Win32::System::Com::{STGM_CREATE, STGM_WRITE};
            use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
            let Some(view) = self.shared.view.borrow().clone() else {
                done(false);
                return;
            };
            // SAFETY: the shell's call, for a file of our own.
            let stream = unsafe {
                SHCreateStreamOnFileEx(
                    &HSTRING::from(path.as_os_str()),
                    (STGM_CREATE | STGM_WRITE).0,
                    FILE_ATTRIBUTE_NORMAL.0,
                    true,
                    None,
                )
            };
            let Ok(stream) = stream else {
                done(false);
                return;
            };
            let done = Rc::new(done);
            let answered = done.clone();
            let kept = stream.clone();
            let handler =
                webview2_com::CapturePreviewCompletedHandler::create(Box::new(move |result| {
                    drop(kept);
                    answered(result.is_ok());
                    Ok(())
                }));
            // SAFETY: the view's call, on its thread.
            let asked = unsafe {
                view.CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                    &stream,
                    &handler,
                )
            };
            if asked.is_err() {
                done(false);
            }
        }
    }

    impl Drop for WebView {
        fn drop(&mut self) {
            LIVE.fetch_sub(1, Ordering::SeqCst);
            self.shared.gone.set(true);
            self.shared.view.borrow_mut().take();
            if let Some(controller) = self.shared.controller.borrow_mut().take() {
                // SAFETY: the controller's call, on the thread that made it.
                let _ = unsafe { controller.Close() };
            }
        }
    }

    /// Asks the environment for the view's controller: InPrivate, in a
    /// profile of its own (belt 3), over the window.
    fn controller_for(
        environment: &ICoreWebView2Environment,
        shared: Rc<Shared>,
        cage: Cage,
        document: Rc<Document>,
        tell: async_channel::Sender<(Instant, Event)>,
        events: async_channel::Receiver<(Instant, Event)>,
    ) -> Result<(), String> {
        let said = |err: windows::core::Error| err.message().to_string();
        let environment10: ICoreWebView2Environment10 = environment
            .cast()
            .map_err(|_| "this WebView2 has no private profile".to_string())?;
        // SAFETY: the environment's calls, on the thread it answered on.
        let options =
            unsafe { environment10.CreateCoreWebView2ControllerOptions() }.map_err(said)?;
        unsafe {
            options.SetIsInPrivateModeEnabled(true).map_err(said)?;
            options
                .SetProfileName(&HSTRING::from(profile_name()))
                .map_err(said)?;
        }
        let environment = environment.clone();
        let parent = shared.parent;
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |result, controller| {
                let controller = match (result, controller) {
                    (Ok(()), Some(controller)) => controller,
                    (result, _) => {
                        let why = result
                            .err()
                            .map(|e| e.message().to_string())
                            .unwrap_or_default();
                        send_event(
                            &tell,
                            &events,
                            Event::Failed(format!("WebView2 made no view: {why}")),
                        );
                        return Ok(());
                    }
                };
                #[cfg(debug_assertions)]
                shared.proof.record("controller created");
                if shared.gone.get() {
                    // SAFETY: the controller's call, on its thread.
                    let _ = unsafe { controller.Close() };
                    return Ok(());
                }
                match caged(
                    &environment,
                    &controller,
                    #[cfg(debug_assertions)]
                    shared.proof.clone(),
                    cage,
                    document.clone(),
                    &tell,
                    &events,
                ) {
                    Ok(view) => {
                        *shared.controller.borrow_mut() = Some(controller);
                        *shared.view.borrow_mut() = Some(view.clone());
                        #[cfg(debug_assertions)]
                        shared.proof.record("view stored");
                        shared.place();
                        #[cfg(debug_assertions)]
                        if shared.proof.startup.is_some()
                            && std::env::var_os("FOOTPLATE_PAGE_CAGE_SKIP_NAVIGATE").is_some()
                        {
                            shared.proof.record("first Navigate skipped by proof");
                            return Ok(());
                        }
                        // The first load, once the cage stands.
                        // SAFETY: the view's call, on its thread.
                        let result = unsafe { view.Navigate(&HSTRING::from(PAGE_URL)) };
                        #[cfg(debug_assertions)]
                        shared.proof.record(format!(
                            "Navigate {:?}",
                            result
                                .as_ref()
                                .err()
                                .map_or(windows::Win32::Foundation::S_OK, |err| err.code())
                        ));
                        if let Err(err) = result {
                            send_event(&tell, &events, Event::Failed(err.message().to_string()));
                        }
                    }
                    Err(why) => {
                        // SAFETY: as above.
                        let _ = unsafe { controller.Close() };
                        send_event(&tell, &events, Event::Failed(why));
                    }
                }
                Ok(())
            },
        ));
        // SAFETY: the environment's call; the handler holds what it needs.
        unsafe { environment10.CreateCoreWebView2ControllerWithOptions(parent, &options, &handler) }
            .map_err(said)
    }

    /// Sets the cage on a view WebView2 has made, before anything loads: an
    /// `Err` where a belt could not be set, and then nothing loads.
    fn caged(
        environment: &ICoreWebView2Environment,
        controller: &ICoreWebView2Controller,
        #[cfg(debug_assertions)] proof: Rc<Proof>,
        cage: Cage,
        document: Rc<Document>,
        tell: &async_channel::Sender<(Instant, Event)>,
        events: &async_channel::Receiver<(Instant, Event)>,
    ) -> Result<ICoreWebView2, String> {
        let said = |err: windows::core::Error| err.message().to_string();
        let mut token = 0i64;
        // SAFETY: the calls of a controller and view WebView2 just made, on
        // the thread it made them on, before the view loads anything.
        unsafe {
            let view = controller.CoreWebView2().map_err(said)?;
            // Belt 2: no bridge. No web message, no host object, nothing
            // the page could call into the app with; and no tools, menus,
            // keys or dialogs of the browser's own over footplate's window.
            let settings = view.Settings().map_err(said)?;
            settings.SetIsWebMessageEnabled(false).map_err(said)?;
            settings.SetAreHostObjectsAllowed(false).map_err(said)?;
            // postMessage can return even with web messages off. Count only
            // what arrived, without reading or answering the page's words.
            #[cfg(debug_assertions)]
            let messages = proof.clone();
            #[cfg(debug_assertions)]
            view.add_WebMessageReceived(
                &webview2_com::WebMessageReceivedEventHandler::create(Box::new(move |_, _| {
                    messages.web_messages.set(messages.web_messages.get() + 1);
                    Ok(())
                })),
                &mut token,
            )
            .map_err(said)?;
            settings.SetAreDevToolsEnabled(false).map_err(said)?;
            settings
                .SetAreDefaultContextMenusEnabled(false)
                .map_err(said)?;
            settings
                .SetAreDefaultScriptDialogsEnabled(false)
                .map_err(said)?;
            settings.SetIsStatusBarEnabled(false).map_err(said)?;
            settings.SetIsZoomControlEnabled(false).map_err(said)?;
            settings.SetIsBuiltInErrorPageEnabled(false).map_err(said)?;
            let three: ICoreWebView2Settings3 = settings.cast().map_err(said)?;
            three
                .SetAreBrowserAcceleratorKeysEnabled(false)
                .map_err(said)?;
            let four: ICoreWebView2Settings4 = settings.cast().map_err(said)?;
            four.SetIsPasswordAutosaveEnabled(false).map_err(said)?;
            four.SetIsGeneralAutofillEnabled(false).map_err(said)?;
            let five: ICoreWebView2Settings5 = settings.cast().map_err(said)?;
            five.SetIsPinchZoomEnabled(false).map_err(said)?;
            let six: ICoreWebView2Settings6 = settings.cast().map_err(said)?;
            six.SetIsSwipeNavigationEnabled(false).map_err(said)?;
            // SmartScreen asks Microsoft's servers about addresses; the page
            // loads none.
            let eight: ICoreWebView2Settings8 = settings.cast().map_err(said)?;
            eight.SetIsReputationCheckingRequired(false).map_err(said)?;
            // No file of the person's dropped into the page.
            let controller4: ICoreWebView2Controller4 = controller.cast().map_err(said)?;
            controller4.SetAllowExternalDrop(false).map_err(said)?;

            // Belts 1 and 4: every request the view makes is answered here,
            // by `answer`: the document at the page's address with the
            // cage's headers, anything else 404 with no body. No load goes
            // to the network; WebView2 serves the scheme no other way.
            view.AddWebResourceRequestedFilter(
                &HSTRING::from("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            )
            .map_err(said)?;
            let environment = environment.clone();
            let navigation = Rc::new(WebView2Navigation::default());
            #[cfg(debug_assertions)]
            let progress = navigation.clone();
            view.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let args = args.ok_or(windows::core::Error::from(E_POINTER))?;
                    let request = args.Request()?;
                    let mut uri = PWSTR::null();
                    request.Uri(&mut uri)?;
                    let uri = take_pwstr(uri);
                    let page = &document.page;
                    #[cfg(debug_assertions)]
                    let page = document
                        .links
                        .as_ref()
                        .and_then(|links| links.get(usize::from(progress.script_attempts.get())))
                        .unwrap_or(page);
                    let said = answer(&cage, &uri, page);
                    let body = SHCreateMemStream(Some(said.body));
                    let response = environment.CreateWebResourceResponse(
                        body.as_ref(),
                        i32::from(said.status),
                        &HSTRING::from(reason(said.status)),
                        &HSTRING::from(header_block(&said.headers)),
                    )?;
                    args.SetResponse(&response)
                })),
                &mut token,
            )
            .map_err(said)?;

            // Belt 6: the Mac's rule, with one way back to the kept page.
            let on_start = navigation.clone();
            #[cfg(debug_assertions)]
            let starting = proof.clone();
            let (told, heard) = (tell.clone(), events.clone());
            view.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    #[cfg(debug_assertions)]
                    starting.record("NavigationStarting");
                    let args = args.ok_or(windows::core::Error::from(E_POINTER))?;
                    let mut uri = PWSTR::null();
                    args.Uri(&mut uri)?;
                    let uri = take_pwstr(uri);
                    let user_initiated = {
                        let mut value = windows::core::BOOL::default();
                        args.IsUserInitiated(&mut value).is_ok() && value.as_bool()
                    };
                    let decided = on_start.starting(&cage, &uri, user_initiated);
                    #[cfg(debug_assertions)]
                    say(&format!(
                        "WebView2 navigation {decided:?}, user initiated {user_initiated}"
                    ));
                    match decided {
                        Navigation::Load => {}
                        Navigation::Ask => {
                            send_event(&told, &heard, Event::Asked(uri));
                            args.SetCancel(true)?;
                        }
                        Navigation::Refuse => args.SetCancel(true)?,
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(said)?;
            #[cfg(debug_assertions)]
            let completed = proof.clone();
            view.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |view, args| {
                    let view = view.ok_or(windows::core::Error::from(E_POINTER))?;
                    let args = args.ok_or(windows::core::Error::from(E_POINTER))?;
                    let mut ok = windows::core::BOOL::default();
                    args.IsSuccess(&mut ok)?;
                    #[cfg(debug_assertions)]
                    {
                        let mut status = Default::default();
                        let _ = args.WebErrorStatus(&mut status);
                        completed.record(format!(
                            "NavigationCompleted is_success={} web_error_status={}",
                            ok.as_bool(),
                            status.0
                        ));
                        say(&format!(
                            "WebView2 navigation completed: success {}, status {}",
                            ok.as_bool(),
                            status.0
                        ));
                    }
                    if navigation.completed(ok.as_bool())
                        && let Err(err) = view.Navigate(&HSTRING::from(PAGE_URL))
                    {
                        navigation.restoring.set(false);
                        return Err(err);
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(said)?;
            // A frame of the page goes nowhere: the policy has none, and
            // none asks the person.
            view.add_FrameNavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(said)?;
            // Belt 7: no window of the page's. Handled with none given, so
            // `window.open` hands back null.
            view.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(said)?;
            // Belt 8: no camera, microphone, place, notification or other
            // permission; no screen captured.
            view.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(said)?;
            if let Ok(view27) = view.cast::<ICoreWebView2_27>() {
                view27
                    .add_ScreenCaptureStarting(
                        &ScreenCaptureStartingEventHandler::create(Box::new(|_, args| {
                            if let Some(args) = args {
                                args.SetCancel(true)?;
                            }
                            Ok(())
                        })),
                        &mut token,
                    )
                    .map_err(said)?;
            }
            // Belt 9: no download.
            let view4: ICoreWebView2_4 = view.cast().map_err(said)?;
            view4
                .add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(|_, args| {
                        if let Some(args) = args {
                            args.SetCancel(true)?;
                            args.SetHandled(true)?;
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(said)?;
            // Never the system's opener: an app's scheme is not launched.
            let view18: ICoreWebView2_18 = view.cast().map_err(said)?;
            view18
                .add_LaunchingExternalUriScheme(
                    &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                        if let Some(args) = args {
                            args.SetCancel(true)?;
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(said)?;
            // The page's process ended (a page that ran away, a crash).
            let (told, heard) = (tell.clone(), events.clone());
            view.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut kind = Default::default();
                        args.ProcessFailedKind(&mut kind)?;
                        #[cfg(debug_assertions)]
                        proof.record(format!("ProcessFailed kind={}", kind.0));
                        if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                            || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE
                            || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                        {
                            send_event(&told, &heard, Event::Stopped);
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(said)?;
            Ok(view)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_policy_is_yardr_s_scripted_policy_word_for_word() {
        // yardr internal/web/beads.go:470 at f77c07ae2, as the design quotes it.
        assert_eq!(
            SCRIPTED_POLICY,
            "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; webrtc 'block'; object-src 'none'; font-src 'none'; media-src 'none'; img-src data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
        );
        assert_eq!(
            SCRIPTED_HEADERS,
            &[
                ("Content-Security-Policy", SCRIPTED_POLICY),
                ("Connection-Allowlist", "(response-origin)"),
                ("Cross-Origin-Resource-Policy", "same-origin"),
                ("X-Content-Type-Options", "nosniff"),
                ("Referrer-Policy", "no-referrer"),
                ("Cache-Control", "no-store"),
            ]
        );
        assert_eq!(Cage::PAGE.headers, SCRIPTED_HEADERS);
    }

    #[test]
    fn the_scheme_answers_the_page_at_its_address_alone() {
        let page = b"<p>hi</p>";
        let said = answer(&Cage::PAGE, PAGE_URL, page);
        assert_eq!(said.status, 200);
        assert_eq!(said.body, page);
        assert_eq!(&said.headers[..SCRIPTED_HEADERS.len()], SCRIPTED_HEADERS);
        assert!(
            said.headers
                .contains(&("Content-Type", "text/html; charset=utf-8"))
        );
        for other in [
            "yardr-page://page/other",
            "yardr-page://page",
            "yardr-page://other/",
            "yardr-page://page/?q=1",
            "YARDR-PAGE://page/",
            "",
        ] {
            let said = answer(&Cage::PAGE, other, page);
            assert_eq!(said.status, 404, "{other}");
            assert!(said.body.is_empty(), "{other}");
            // The 404 is held to the cage too, and is no page.
            assert_eq!(said.headers, SCRIPTED_HEADERS, "{other}");
        }
    }

    #[test]
    fn a_page_is_drawn_only_on_an_exact_proved_engine_version() {
        let proved = [
            Proved {
                macos: "26.5.1",
                webkit: "21623.2.7.11.6",
                bead: "footplate-rcay",
                stun_datagrams: 0,
                link_connections: 0,
            },
            Proved {
                macos: "15.6",
                webkit: "20621.3.11.11.3",
                bead: "footplate-xxxx",
                stun_datagrams: 0,
                link_connections: 0,
            },
        ];
        for (macos, webkit, drawn) in [
            ("26.5.1", "21623.2.7.11.6", true),
            ("15.6", "20621.3.11.11.3", true),
            // The build proved, on another macOS.
            ("26.5", "21623.2.7.11.6", false),
            ("15.6", "21623.2.7.11.6", false),
            // The macOS proved, with another build: older, newer, between.
            ("26.5.1", "21623.2.7.11.5", false),
            ("26.5.1", "21623.2.7.11.7", false),
            ("26.5.1", "21623.2.7.11", false),
            ("26.5.1", "21623.2.7.11.6.1", false),
            ("26.5.1", "", false),
            ("", "", false),
        ] {
            assert_eq!(
                allowed_in(&proved, macos, webkit),
                drawn,
                "{macos} {webkit}"
            );
        }
        assert!(!allowed_in(&[], "26.5.1", "21623.2.7.11.6"));
        for p in PROVED_WEBKIT {
            assert!(web_view_allowed(p.macos, p.webkit));
            assert!(!p.macos.is_empty() && !p.webkit.is_empty() && !p.bead.is_empty());
        }
        for (runtime, drawn) in [
            ("158.0.4370.61", true),
            ("158.0.4370.60", false),
            ("158.0.4370.62", false),
            ("143.0.3650.80", false),
            ("131.0.2903.70", false),
            ("1", false),
            ("", false),
        ] {
            assert_eq!(webview2_allowed(runtime), drawn, "{runtime}");
            assert!(!runtime_allowed_in(&[], runtime), "{runtime}");
        }
        let proved = [ProvedRuntime {
            webview2: "143.0.3650.80",
            bead: "footplate-xxxx",
            stun_datagrams: 0,
            link_connections: 0,
        }];
        for (runtime, drawn) in [
            ("143.0.3650.80", true),
            // Edge's next patch, the one before, the same major alone.
            ("143.0.3650.81", false),
            ("143.0.3650.79", false),
            ("143.0.3650", false),
            ("143", false),
            ("143.0.3650.80.1", false),
            (" 143.0.3650.80", false),
            ("", false),
        ] {
            assert_eq!(runtime_allowed_in(&proved, runtime), drawn, "{runtime}");
        }
        for p in PROVED_WEBVIEW2 {
            assert!(webview2_allowed(p.webview2));
            assert!(!p.webview2.is_empty() && !p.bead.is_empty());
        }
    }

    #[test]
    fn the_proof_s_line_pastes_into_the_list() {
        assert_eq!(
            proved_line("26.5.1", "21623.2.7.11.6", "footplate-rcay", 6, 2),
            r#"    Proved { macos: "26.5.1", webkit: "21623.2.7.11.6", bead: "footplate-rcay", stun_datagrams: 6, link_connections: 2 },"#
        );
        assert_eq!(
            proved_runtime_line("143.0.3650.80", "footplate-q369", 0, 3),
            r#"    ProvedRuntime { webview2: "143.0.3650.80", bead: "footplate-q369", stun_datagrams: 0, link_connections: 3 },"#
        );
    }

    #[test]
    fn every_navigation_but_the_first_load_is_cancelled_and_some_are_asked() {
        use Navigation::{Ask, Load, Refuse};
        for (url, first, want) in [
            (PAGE_URL, true, Load),
            // A reload, or the page navigating to itself.
            (PAGE_URL, false, Refuse),
            ("yardr-page://page/#part", true, Refuse),
            ("yardr-page://page/other", true, Refuse),
            ("yardr-page://other/", false, Refuse),
            ("https://example.com/", false, Ask),
            ("https://example.com/?words=the+page%27s", true, Ask),
            ("HTTPS://example.com", false, Ask),
            ("http://127.0.0.1:8080/x", false, Ask),
            ("http://user@example.com/", false, Ask),
            ("mailto:someone@example.com", false, Ask),
            ("mailto:", false, Refuse),
            ("https:example.com", false, Refuse),
            ("https://", false, Refuse),
            ("https:///path", false, Refuse),
            ("http://:80/", false, Refuse),
            ("https://example.com/a b", false, Refuse),
            ("https://example.com/\u{202e}", false, Refuse),
            ("mailto:a@example.com\u{202e}", false, Refuse),
            ("https://exämple.com/", false, Refuse),
            ("javascript:alert(1)", false, Refuse),
            ("JavaScript:alert(1)", true, Refuse),
            ("data:text/html,<p>hi</p>", false, Refuse),
            ("file:///etc/passwd", false, Refuse),
            ("blob:null/1234", false, Refuse),
            ("about:blank", false, Refuse),
            ("footplate://yard", false, Refuse),
            ("x-apple.systempreferences:", false, Refuse),
            ("ftp://example.com/", false, Refuse),
            ("", true, Refuse),
            ("no scheme", false, Refuse),
        ] {
            assert_eq!(navigation(url, first), want, "{url} first={first}");
            assert_eq!((Cage::PAGE.navigation)(url, first), want, "{url}");
        }

        let view = WebView2Navigation::default();
        let start = |url, user| view.starting(&Cage::PAGE, url, user);
        let link = "https://example.com/";
        assert_eq!(start(PAGE_URL, true), Load);
        assert!(!view.completed(true));
        assert_eq!(start(link, true), Ask);
        assert!(view.completed(false));
        // WebView2 can report even the host's Navigate as user initiated.
        assert_eq!(start(PAGE_URL, true), Load);
        assert!(!view.completed(false));
        assert_eq!(start(PAGE_URL, false), Refuse);
        assert!(view.completed(false));
        assert_eq!(start(PAGE_URL, false), Load);
        assert!(!view.completed(true));
        assert_eq!(start(link, false), Ask);
        assert!(!view.completed(true));
        assert!(!view.completed(false));
        assert_eq!(start("file:///private", true), Refuse);
        assert!(view.completed(false));
        // The exception cannot load a link, even while the restore is due.
        assert_eq!(start(link, false), Ask);
        assert_eq!(start(PAGE_URL, false), Load);
        assert!(!view.completed(true));
        assert_eq!(start(link, true), Ask);
        assert!(!view.completed(true));
        assert!(!view.completed(false));

        // A page clicks on every load. Each link is still asked, even at
        // the limit, and neither kind spends the other's attempts.
        let looping = WebView2Navigation::default();
        assert_eq!(looping.starting(&Cage::PAGE, PAGE_URL, true), Load);
        assert!(!looping.completed(true));
        for (user, limit) in [(false, 2), (true, 8)] {
            for _ in 0..limit {
                assert_eq!(looping.starting(&Cage::PAGE, link, user), Ask);
                assert!(looping.completed(false));
                assert_eq!(looping.starting(&Cage::PAGE, PAGE_URL, true), Load);
                assert!(!looping.completed(true));
            }
            assert_eq!(looping.starting(&Cage::PAGE, link, user), Ask);
            assert!(!looping.completed(false));
        }
        assert_eq!(looping.starting(&Cage::PAGE, PAGE_URL, false), Refuse);
    }

    #[test]
    fn an_asked_address_takes_a_press_once_it_has_stood_a_second() {
        let shown = Instant::now();
        assert!(!ask_ready(shown, shown));
        assert!(!ask_ready(shown, shown + Duration::from_millis(250)));
        assert!(!ask_ready(shown, shown + Duration::from_millis(999)));
        assert!(ask_ready(shown, shown + ASK_HOLD));
        assert!(ask_ready(shown, shown + Duration::from_secs(30)));
        // A clock read before the address stood is no time at all.
        assert!(!ask_ready(shown + ASK_HOLD, shown));
    }

    #[test]
    fn page_events_keep_a_bounded_recent_tail() {
        let (tell, events) = async_channel::bounded(EVENT_CAPACITY);
        for n in 0..(EVENT_CAPACITY + 4) {
            send_event(
                &tell,
                &events,
                Event::Asked(format!("https://example.com/{n}")),
            );
        }
        let kept: Vec<_> = std::iter::from_fn(|| events.try_recv().ok()).collect();
        assert_eq!(kept.len(), EVENT_CAPACITY);
        assert_eq!(
            kept.first().unwrap().1,
            Event::Asked("https://example.com/4".into())
        );
        assert_eq!(
            kept.last().unwrap().1,
            Event::Asked("https://example.com/35".into())
        );
    }

    #[test]
    fn the_rules_block_every_load_but_the_scheme_s() {
        let rules: serde_json::Value = serde_json::from_str(PAGE_RULES).unwrap();
        assert_eq!(
            rules,
            serde_json::json!([
                {"trigger": {"url-filter": ".*"}, "action": {"type": "block"}},
                {"trigger": {"url-filter": "^yardr-page:"}, "action": {"type": "ignore-previous-rules"}},
            ])
        );
        assert_eq!(Cage::PAGE.rules, PAGE_RULES);
    }

    /// WebView2's own pieces of the cage, which only Windows calls: the
    /// browser's arguments, where its files go, how an answer's headers
    /// and a script's text pass, and where a rectangle stands in pixels.
    #[test]
    fn webview2_is_started_and_answered_as_the_cage_says() {
        // The dead proxy at the port given, no UDP past it, and none of the
        // engine's own network.
        let args = browser_arguments(4242);
        let words: Vec<&str> = args.split(' ').collect();
        assert_eq!(
            words,
            [
                "--proxy-server=http://127.0.0.1:4242",
                "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
                "--disable-background-networking",
                "--disable-component-update",
            ]
        );
        let temp = std::path::Path::new("/tmp");
        assert_eq!(
            user_data_folder(
                Some(std::ffi::OsStr::new("/home/jo/AppData/Local")),
                temp,
                42
            ),
            std::path::Path::new("/home/jo/AppData/Local")
                .join("footplate")
                .join("WebView2")
                .join("process-42")
        );
        for none in [None, Some(std::ffi::OsStr::new(""))] {
            assert_eq!(
                user_data_folder(none, temp, 42),
                temp.join("footplate-WebView2").join("process-42")
            );
        }
        assert_ne!(
            user_data_folder(None, temp, 42),
            user_data_folder(None, temp, 43)
        );
        // At start, the folders of processes that ended go: not its own,
        // not one whose pid runs, and nothing that is not a process's.
        let names: Vec<String> = [
            "process-42",
            "process-43",
            "process-44",
            "process-",
            "process-x1",
            "process-+45",
            "process-046",
            "process-99999999999",
            "EBWebView",
            "notes.txt",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(stale_folders(&names, 42, |pid| pid == 44), ["process-43"]);
        assert!(stale_folders(&names, 43, |_| true).is_empty());
        assert_eq!(
            user_data_folder(None, temp, 7).parent(),
            Some(user_data_root(None, temp).as_path())
        );
        // The headers as one block, a line each, the cage's first.
        let said = answer(&Cage::PAGE, PAGE_URL, b"<p>hi</p>");
        let block = header_block(&said.headers);
        assert!(block.starts_with(&format!(
            "Content-Security-Policy: {SCRIPTED_POLICY}\r\nConnection-Allowlist: (response-origin)\r\n"
        )));
        assert!(block.ends_with("Content-Type: text/html; charset=utf-8\r\n"));
        assert_eq!(block.matches("\r\n").count(), said.headers.len());
        assert_eq!(header_block(&[]), "");
        assert_eq!((reason(200), reason(404)), ("OK", "Not Found"));
        // A script's text, and nothing for what is not text.
        assert_eq!(script_text(r#""function""#).as_deref(), Some("function"));
        assert_eq!(script_text(r#""{\"x\":1}""#).as_deref(), Some(r#"{"x":1}"#));
        for not_text in ["null", "1", "{}", "", "undefined"] {
            assert_eq!(script_text(not_text), None, "{not_text}");
        }
        // Points to pixels, rounded, at the window's scale.
        let rect = Rect {
            x: 10.,
            y: 20.5,
            width: 300.,
            height: 200.25,
        };
        assert_eq!(pixels(rect, 1.), (10, 21, 310, 221));
        assert_eq!(pixels(rect, 1.5), (15, 31, 465, 331));
        assert_eq!(pixels(rect, 2.), (20, 41, 620, 442));
    }

    #[test]
    fn a_rectangle_stands_from_the_bottom_in_an_unflipped_view() {
        let rect = Rect {
            x: 10.,
            y: 20.,
            width: 300.,
            height: 200.,
        };
        assert_eq!(frame_in(rect, 600., true), rect);
        assert_eq!(frame_in(rect, 600., false), Rect { y: 380., ..rect });
    }

    #[test]
    fn the_macos_version_reads_as_sw_vers_prints_it() {
        assert_eq!(macos_version(26, 5, 1), "26.5.1");
        assert_eq!(macos_version(15, 6, 0), "15.6");
        assert_eq!(macos_version(13, 0, 0), "13.0");
    }

    /// The pair this Mac has, read from the framework loaded; it is the pair
    /// the proof prints.
    #[cfg(target_os = "macos")]
    #[test]
    fn this_mac_names_its_macos_and_webkit_build() {
        let (macos, webkit) = this_mac();
        assert!(
            macos.split('.').all(|n| n.parse::<u32>().is_ok()),
            "{macos}"
        );
        assert!(webkit.split('.').count() >= 2, "{webkit}");
    }
}
