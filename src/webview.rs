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
    bead: "footplate-rcay",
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

#[cfg(target_os = "macos")]
pub use mac::{WebView, this_mac};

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
    fn a_page_is_drawn_only_on_a_proved_pair_of_macos_and_webkit() {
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
    }

    #[test]
    fn the_proof_s_line_pastes_into_the_list() {
        assert_eq!(
            proved_line("26.5.1", "21623.2.7.11.6", "footplate-rcay", 6, 2),
            r#"    Proved { macos: "26.5.1", webkit: "21623.2.7.11.6", bead: "footplate-rcay", stun_datagrams: 6, link_connections: 2 },"#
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
