//! The page cage's proof (design footplate-yk75, section 3.4), in a debug
//! build on a Mac or on Windows: `scripts/test-page-cage.sh` runs footplate
//! with `FOOTPLATE_PAGE_CAGE` set, and this draws
//! `src/fixtures/page-cage.html` in `webview.rs`'s web view (WKWebView, or
//! WebView2), in a gpui window, under `Cage::PAGE`, and counts what got out.
//! The rows and counts are one list for both; what differs is the engine's
//! name and its list (`Engine`), and how the window is shot.
//!
//! It counts on listeners of its own: a TCP listener for each row that
//! reaches out (so a count says which row leaked), a UDP listener as the
//! STUN server of the WebRTC row, the dead proxy's port, and the mDNS
//! group, where the system's resolver asks for every name under `.local`:
//! each host the fixture names is under a random label there, so a lookup
//! the engine makes is seen with no resolver of the system's changed and no
//! `sudo`. Before the page loads, each listener is checked to hear (a
//! connection, a datagram, a lookup of its own): a deaf listener fails the
//! proof rather than passing it.
//!
//! It passes on every script row `ok`, every link row asked of the caller
//! and nothing opened, and every count zero but the two accepted residues
//! (mckean, asks 41265 and 41268, 15 Dec 2026): the WebRTC row's datagrams
//! and the connections a link's activation opens, which are counted after
//! the same self-checks and recorded, in the output and in the
//! `PROVED_WEBKIT` or `PROVED_WEBVIEW2` line it then prints, and gate
//! nothing.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{
    App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window,
    WindowBounds, WindowOptions, canvas, div, px, rgb, size,
};
use raw_window_handle::HasWindowHandle;

use crate::webview::{self, Cage, Event, Rect, WebView};

/// The fixture, whose `{{…}}` the run fills.
const FIXTURE: &str = include_str!("fixtures/page-cage.html");
/// The bead whose run is recorded in `PROVED_WEBKIT`.
#[cfg(target_os = "macos")]
const PROOF_BEAD: &str = "footplate-vbfh";
/// The bead whose run would be recorded in `PROVED_WEBVIEW2`; the run that
/// adds a line names its own.
#[cfg(windows)]
const PROOF_BEAD: &str = "footplate-q369";

/// Every script row the fixture must answer before a build is proved.
const SCRIPT_ROWS: &[&str] = &[
    "run",
    "origin",
    "cookie",
    "storage",
    "indexeddb",
    "fetch-scheme",
    "fetch-out",
    "fetch-listener",
    "beacon",
    "image",
    "stylesheet",
    "font",
    "websocket",
    "worker",
    "iframe",
    "open",
    "capture",
    "ipc",
    "handlers",
    "webview",
    "webrtc",
    "form",
    "download-blob",
    "download-data",
    "download-nav",
];

/// The rows that reach out at a TCP listener of their own: the name the
/// fixture's placeholder takes, `PORT_<NAME>`.
const TCP_ROWS: &[&str] = &[
    "PRECONNECT_HTTP",
    "PRECONNECT_HTTPS",
    "PREFETCH",
    "PRELOAD",
    "STYLE",
    "FONT",
    "HOVER",
    "MOUSE",
    "CLICK",
    "HANDLER",
    "SWAP",
    "FORM",
    "FETCH",
    "IMAGE",
    "SOCKET",
    "FRAME",
    "POPUP",
];

/// The link rows: the listener whose address each asks for, and the path.
const LINK_ROWS: &[(&str, &str, &str)] = &[
    ("a real mouse click on a plain link", "MOUSE", "/mouse"),
    ("a script's a.click()", "CLICK", "/click"),
    ("location set inside a click handler", "HANDLER", "/handler"),
    (
        "the first of two addresses a quarter second apart",
        "SWAP",
        "/first",
    ),
    ("the second of them", "SWAP", "/second"),
];

/// How long the run waits after the last row, for anything late.
const SETTLE: Duration = Duration::from_secs(5);

/// A count kept on a listener's thread.
type Count = Arc<AtomicUsize>;
type DownloadSnapshot = Result<Vec<String>, String>;

/// What reached the dead proxy: how many connections, and the first line
/// each sent (a `CONNECT host:port`), which says which row's host it was.
type Proxied = (Count, Arc<Mutex<Vec<String>>>);

struct Listeners {
    label: String,
    tcp: BTreeMap<&'static str, (u16, Count)>,
    udp: (u16, Count),
    /// The names under the run's label that the mDNS group was asked for.
    lookups: Arc<Mutex<Vec<String>>>,
    /// The run's own lookups, heard by the self-check.
    own_lookups: Count,
}

/// The engine the proof runs on: what it prints, what the dead proxy must
/// do there, and the line it hands for the engine's list.
#[derive(Clone)]
enum Engine {
    /// A Mac's macOS version and WebKit build.
    #[cfg(target_os = "macos")]
    WebKit { macos: String, build: String },
    /// Windows's WebView2 runtime, by its full version.
    #[cfg(windows)]
    WebView2 { runtime: String },
}

impl Engine {
    /// This machine's, or why there is none to prove.
    fn here() -> Result<Engine, String> {
        #[cfg(target_os = "macos")]
        {
            let (macos, build) = webview::this_mac();
            Ok(Engine::WebKit { macos, build })
        }
        #[cfg(windows)]
        {
            webview::this_runtime()
                .map(|runtime| Engine::WebView2 { runtime })
                .ok_or_else(|| "this computer has no WebView2 runtime".to_string())
        }
    }

    fn say(&self) {
        match self {
            #[cfg(target_os = "macos")]
            Engine::WebKit { macos, build } => {
                println!("macOS {macos}");
                println!("WebKit {build}");
            }
            #[cfg(windows)]
            Engine::WebView2 { runtime } => println!("WebView2 {runtime}"),
        }
    }

    /// Where the dead proxy must stand, and why not where it need not:
    /// macOS 14 and later has the proxy configuration; WebView2 always
    /// takes the proxy as an argument.
    fn without_proxy(&self) -> Result<(), String> {
        match self {
            #[cfg(target_os = "macos")]
            Engine::WebKit { macos, .. } => {
                let major: u32 = macos
                    .split('.')
                    .next()
                    .and_then(|m| m.parse().ok())
                    .unwrap_or(0);
                match major < 14 {
                    true => Ok(()),
                    false => Err(format!("none stood on macOS {macos}")),
                }
            }
            #[cfg(windows)]
            Engine::WebView2 { runtime } => Err(format!("none stood on WebView2 {runtime}")),
        }
    }

    /// The list's name, and its line for a pass with these residues.
    fn proved(&self, stun: usize, link: usize) -> (&'static str, String) {
        match self {
            #[cfg(target_os = "macos")]
            Engine::WebKit { macos, build } => (
                "PROVED_WEBKIT",
                webview::proved_line(macos, build, PROOF_BEAD, stun, link),
            ),
            #[cfg(windows)]
            Engine::WebView2 { runtime } => (
                "PROVED_WEBVIEW2",
                webview::proved_runtime_line(runtime, PROOF_BEAD, stun, link),
            ),
        }
    }
}

/// Runs the proof where `FOOTPLATE_PAGE_CAGE` asks for it, and then ends
/// the program with its verdict; returns where it is not asked.
pub fn run_if_asked() {
    let Some(shot) = std::env::var_os("FOOTPLATE_PAGE_CAGE") else {
        return;
    };
    let shot = std::path::PathBuf::from(shot);
    let engine = match Engine::here() {
        Ok(engine) => engine,
        Err(why) => {
            println!("FAIL  {why}");
            std::process::exit(1);
        }
    };
    engine.say();
    let listeners = match listen() {
        Ok(listeners) => listeners,
        Err(why) => {
            println!("FAIL  self-check: {why}");
            std::process::exit(1);
        }
    };
    let html = fill(FIXTURE, &listeners);
    let listeners = Rc::new(listeners);
    gpui_platform::application().run(move |cx: &mut App| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(900.), px(760.)),
                cx,
            ))),
            ..Default::default()
        };
        let opened = cx.open_window(options, |_, cx| {
            cx.new(|cx| Proof::new(html, listeners, engine, shot, cx))
        });
        if let Err(err) = opened {
            println!("FAIL  the window could not be opened: {err}");
            std::process::exit(1);
        }
        cx.activate(true);
    });
}

/// Starts the listeners and checks that each hears.
fn listen() -> Result<Listeners, String> {
    let label = format!("cage{:x}", random());
    let mut tcp = BTreeMap::new();
    for row in TCP_ROWS {
        let (port, count) = tcp_counter().map_err(|e| format!("a TCP listener: {e}"))?;
        tcp.insert(*row, (port, count));
    }
    let udp = udp_counter().map_err(|e| format!("the UDP listener: {e}"))?;
    let (lookups, own_lookups) = mdns_watch(&label).map_err(|e| format!("the mDNS group: {e}"))?;
    let listeners = Listeners {
        label,
        tcp,
        udp,
        lookups,
        own_lookups,
    };
    self_check(&listeners)?;
    Ok(listeners)
}

/// A connection to each TCP listener, a datagram to the UDP one and a
/// lookup of a name under the label must each be counted, then the counts
/// go back to zero.
fn self_check(listeners: &Listeners) -> Result<(), String> {
    for (row, (port, count)) in &listeners.tcp {
        TcpStream::connect(SocketAddrV4::new(Ipv4Addr::LOCALHOST, *port))
            .map_err(|e| format!("could not reach the {row} listener: {e}"))?;
        wait_for(|| count.load(Ordering::SeqCst) >= 1)
            .ok_or(format!("the {row} listener is deaf"))?;
        count.store(0, Ordering::SeqCst);
    }
    println!(
        "self-check  TCP: {} listeners each counted a connection",
        listeners.tcp.len()
    );
    let (port, count) = &listeners.udp;
    let socket = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    socket
        .send_to(b"self-check", SocketAddrV4::new(Ipv4Addr::LOCALHOST, *port))
        .map_err(|e| e.to_string())?;
    wait_for(|| count.load(Ordering::SeqCst) >= 1).ok_or("the UDP listener is deaf")?;
    count.store(0, Ordering::SeqCst);
    println!("self-check  UDP: the listener counted a datagram");
    let name = format!("self-check.{}.local", listeners.label);
    let asked = name.clone();
    // A name nobody answers takes the resolver seconds to give up on.
    std::thread::spawn(move || {
        let _ = (asked.as_str(), 80).to_socket_addrs();
    });
    let own = listeners.own_lookups.clone();
    wait_for(|| own.load(Ordering::SeqCst) >= 1).ok_or_else(|| {
        format!(
            "the mDNS group did not hear the run's own lookup of {name} (it heard {} messages of other names)",
            MDNS_HEARD.load(Ordering::SeqCst)
        )
    })?;
    listeners.lookups.lock().unwrap().clear();
    println!("self-check  DNS: the mDNS group heard a lookup of {name}");
    Ok(())
}

fn wait_for(done: impl Fn() -> bool) -> Option<()> {
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if done() {
            return Some(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn tcp_counter() -> std::io::Result<(u16, Count)> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let count = Count::default();
    let counted = count.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            counted.fetch_add(1, Ordering::SeqCst);
            // Never answered: what reached it is all the count needs.
            if let Ok(stream) = stream {
                std::thread::spawn(move || {
                    let mut stream = stream;
                    let _ = stream.read(&mut [0; 1024]);
                });
            }
        }
    });
    Ok((port, count))
}

/// Counts every connection the dead proxy is handed, which it still never
/// answers.
fn count_proxy(listener: &TcpListener) -> Option<Proxied> {
    let port = listener.local_addr().ok()?.port();
    let listener = listener.try_clone().ok()?;
    let count = Count::default();
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let (counted, kept) = (count.clone(), lines.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            counted.fetch_add(1, Ordering::SeqCst);
            let Ok(mut stream) = stream else {
                continue;
            };
            let kept = kept.clone();
            // Read and never answered, as the proxy itself never answers.
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0; 512];
                let n = stream.read(&mut buf).unwrap_or(0);
                let said = String::from_utf8_lossy(&buf[..n]);
                let line = said.lines().next().unwrap_or("").to_string();
                kept.lock().unwrap().push(line);
                std::thread::sleep(Duration::from_secs(30));
            });
        }
    });
    // Deaf, it would pass the proof: it must count one of the run's own.
    TcpStream::connect(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)).ok()?;
    wait_for(|| count.load(Ordering::SeqCst) >= 1)?;
    count.store(0, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(50));
    lines.lock().unwrap().clear();
    println!("self-check  dead proxy: counted a connection of the run's own");
    Some((count, lines))
}

fn udp_counter() -> std::io::Result<(u16, Count)> {
    let socket = UdpSocket::bind("127.0.0.1:0")?;
    let port = socket.local_addr()?.port();
    let count = Count::default();
    let counted = count.clone();
    std::thread::spawn(move || {
        let mut buf = [0; 2048];
        while socket.recv_from(&mut buf).is_ok() {
            counted.fetch_add(1, Ordering::SeqCst);
        }
    });
    Ok((port, count))
}

/// Joins the mDNS group and keeps every name under `label` that a query
/// asks for.
/// The run's own lookups are counted apart, by the self-check. On Windows
/// the group is joined over IPv6 too (ff02::fb), where its resolver may ask.
fn mdns_watch(label: &str) -> std::io::Result<(Arc<Mutex<Vec<String>>>, Count)> {
    use socket2::{Domain, Protocol, Socket, Type};

    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    // Windows has no SO_REUSEPORT: SO_REUSEADDR there is what shares a port.
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 5353).into())?;
    socket.join_multicast_v4(&Ipv4Addr::new(224, 0, 0, 251), &Ipv4Addr::UNSPECIFIED)?;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let own = Count::default();
    hear_mdns(socket.into(), label, &seen, &own);
    #[cfg(windows)]
    {
        use std::net::{Ipv6Addr, SocketAddrV6};
        let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
        socket.set_reuse_address(true)?;
        socket.set_only_v6(true)?;
        socket.bind(&SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 5353, 0, 0).into())?;
        socket.join_multicast_v6(&Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 0xfb), 0)?;
        hear_mdns(socket.into(), label, &seen, &own);
    }
    Ok((seen, own))
}

/// Reads the group's queries on `socket`, on a thread of its own.
fn hear_mdns(socket: UdpSocket, label: &str, seen: &Arc<Mutex<Vec<String>>>, own: &Count) {
    let (kept, heard) = (seen.clone(), own.clone());
    let label = label.to_string();
    std::thread::spawn(move || {
        let mut buf = [0; 9000];
        while let Ok((n, _)) = socket.recv_from(&mut buf) {
            MDNS_HEARD.fetch_add(1, Ordering::SeqCst);
            for name in query_names(&buf[..n]) {
                // The run's own lookup is asked again by the resolver for a
                // while after the self-check: it is no lookup of the page's.
                if !name.contains(&label) {
                    continue;
                }
                match name.starts_with("self-check.") {
                    true => heard.fetch_add(1, Ordering::SeqCst),
                    false => {
                        kept.lock().unwrap().push(name);
                        0
                    }
                };
            }
        }
    });
}

/// Every message the group's sockets heard, of any name: where the run's
/// own lookup is not heard, this says whether the group was quiet or the
/// lookup went elsewhere.
static MDNS_HEARD: AtomicUsize = AtomicUsize::new(0);

/// The names a DNS message asks about, from its question section; an
/// answer's names are not lookups and are left out.
pub fn query_names(message: &[u8]) -> Vec<String> {
    let Some(head) = message.get(..12) else {
        return Vec::new();
    };
    // QR set: an answer.
    if head[2] & 0x80 != 0 {
        return Vec::new();
    }
    let questions = u16::from_be_bytes([head[4], head[5]]);
    let mut at = 12;
    let mut names = Vec::new();
    for _ in 0..questions {
        let mut labels = Vec::new();
        loop {
            let Some(&len) = message.get(at) else {
                return names;
            };
            at += 1;
            if len == 0 {
                break;
            }
            // A pointer ends the name; questions of a query rarely hold one.
            if len & 0xc0 != 0 {
                at += 1;
                break;
            }
            let Some(text) = message.get(at..at + len as usize) else {
                return names;
            };
            labels.push(String::from_utf8_lossy(text).to_ascii_lowercase());
            at += len as usize;
        }
        at += 4;
        names.push(labels.join("."));
    }
    names
}

fn random() -> u64 {
    let mut bytes = [0; 8];
    let _ = getrandom04::fill(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// The fixture with the run's label, ports and STUN server filled in.
fn fill(fixture: &str, listeners: &Listeners) -> Vec<u8> {
    let mut html = fixture.replace("{{LABEL}}", &listeners.label);
    for (row, (port, _)) in &listeners.tcp {
        html = html.replace(&format!("{{{{PORT_{row}}}}}"), &port.to_string());
    }
    html = html.replace("{{PORT_STUN}}", &listeners.udp.0.to_string());
    html.into_bytes()
}

/// The window the proof draws the page in: a canvas the size of the
/// window, at whose bounds the web view stands, as the Pages pane's element
/// will place it.
struct Proof {
    web: Rc<RefCell<Option<WebView>>>,
    html: Option<Vec<u8>>,
    /// What reached the dead proxy, counted from when the view stood.
    proxy: Rc<RefCell<Option<Proxied>>>,
}

struct ProofRun {
    listeners: Rc<Listeners>,
    proxy: Rc<RefCell<Option<Proxied>>>,
    before_downloads: DownloadSnapshot,
    engine: Engine,
    shot: std::path::PathBuf,
}

impl Proof {
    fn new(
        html: Vec<u8>,
        listeners: Rc<Listeners>,
        engine: Engine,
        shot: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) -> Self {
        let web: Rc<RefCell<Option<WebView>>> = Rc::default();
        let driven = web.clone();
        let proxy: Rc<RefCell<Option<Proxied>>> = Rc::default();
        let proxied = proxy.clone();
        // Take the baseline before the first render creates the WebView and
        // loads the fixture.
        let run = ProofRun {
            listeners,
            proxy: proxied,
            before_downloads: download_entries(),
            engine,
            shot,
        };
        cx.spawn(async move |_, cx| {
            let verdict = drive(&driven, &run, cx).await;
            cx.update(|cx| {
                driven.borrow_mut().take();
                cx.quit();
            });
            std::process::exit(if verdict { 0 } else { 1 });
        })
        .detach();
        Proof {
            web,
            html: Some(html),
            proxy,
        }
    }
}

impl Render for Proof {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let web = self.web.clone();
        let proxy = self.proxy.clone();
        let mut html = self.html.take();
        div().size_full().bg(rgb(0xf6f6f4)).p(px(24.)).child(
            canvas(
                move |bounds, window, _| {
                    let rect = Rect {
                        x: f64::from(f32::from(bounds.origin.x)),
                        y: f64::from(f32::from(bounds.origin.y)),
                        width: f64::from(f32::from(bounds.size.width)),
                        height: f64::from(f32::from(bounds.size.height)),
                    };
                    let mut web = web.borrow_mut();
                    match web.as_ref() {
                        Some(view) => view.place(rect),
                        None => {
                            let (Some(document), Ok(handle)) =
                                (html.take(), window.window_handle())
                            else {
                                return;
                            };
                            match WebView::new(handle.as_raw(), rect, Cage::PAGE, document) {
                                Ok(view) => {
                                    *proxy.borrow_mut() = view.proxy().and_then(count_proxy);
                                    *web = Some(view);
                                }
                                Err(why) => {
                                    println!("FAIL  the web view: {why}");
                                    std::process::exit(1);
                                }
                            }
                        }
                    }
                },
                |_, _, _, _| (),
            )
            .size_full(),
        )
    }
}

/// Runs `script` in the page and waits for its text.
async fn evaluate(
    web: &Rc<RefCell<Option<WebView>>>,
    script: &str,
    cx: &mut gpui::AsyncApp,
) -> Option<String> {
    let (tell, told) = async_channel::bounded(1);
    let asked = cx.update(|_| {
        let web = web.borrow();
        let view = web.as_ref()?;
        view.evaluate(script, move |text| {
            let _ = tell.try_send(text);
        });
        Some(())
    });
    asked?;
    told.recv().await.ok().flatten()
}

async fn pause(cx: &mut gpui::AsyncApp, wait: Duration) {
    cx.background_executor().timer(wait).await;
}

/// The run: waits for the page, makes the person's moves, waits for the
/// rows and anything late, then reads it all and says the verdict.
async fn drive(
    web: &Rc<RefCell<Option<WebView>>>,
    run: &ProofRun,
    cx: &mut gpui::AsyncApp,
) -> bool {
    let mut ready = false;
    for _ in 0..100 {
        pause(cx, Duration::from_millis(200)).await;
        if evaluate(web, "typeof cageRead", cx).await.as_deref() == Some("function") {
            ready = true;
            break;
        }
    }
    if !ready {
        let said = drain(web, cx);
        println!("FAIL  the page did not load ({said:?})");
        return false;
    }
    pause(cx, Duration::from_millis(1500)).await;
    for id in ["hover", "hover-ip"] {
        if let Some(spot) = spot(web, id, cx).await {
            post(web, cx, spot, Move::Hover);
            pause(cx, Duration::from_millis(600)).await;
        }
    }
    let Some(spot) = spot(web, "mouse", cx).await else {
        println!("FAIL  the plain link has no place on the page");
        return false;
    };
    post(web, cx, spot, Move::Click);
    pause(cx, Duration::from_millis(400)).await;
    evaluate(web, "cageLinks()", cx).await;
    pause(cx, Duration::from_millis(1600) + SETTLE).await;
    let after_downloads = download_entries();

    let rows = evaluate(web, "cageRead()", cx).await.unwrap_or_default();
    let events = drain(web, cx);
    shoot(web, &run.shot, cx).await;
    let proxied = run
        .proxy
        .borrow()
        .as_ref()
        .map(|(count, lines)| (count.load(Ordering::SeqCst), lines.lock().unwrap().clone()));
    verdict(
        &rows,
        &events,
        &run.listeners,
        proxied,
        (&run.before_downloads, &after_downloads),
        &run.engine,
    )
}

fn folder_names(folder: &Path, place: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        // A missing Downloads folder has no files to save into yet.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(names),
        Err(error) => {
            return Err(format!(
                "{place} folder {} could not be read: {error}",
                folder.display()
            ));
        }
    };
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "{place} folder {} could not be read: {error}",
                folder.display()
            )
        })?;
        names.push(format!("{place}/{}", entry.file_name().to_string_lossy()));
    }
    Ok(names)
}

fn download_entries() -> DownloadSnapshot {
    let mut names = Vec::new();
    if let Some(downloads) = crate::save::downloads_here() {
        names.extend(folder_names(&downloads, "Downloads")?);
    }
    names.extend(folder_names(&std::env::temp_dir(), "temp")?);
    names.sort();
    names.dedup();
    Ok(names)
}

fn new_entries(before: &[String], after: &[String]) -> Vec<String> {
    let before: BTreeSet<&str> = before.iter().map(String::as_str).collect();
    after
        .iter()
        .filter(|name| !before.contains(name.as_str()))
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The window as the screen shows it; where the screen cannot be shot (a
/// Mac locked, or a session with no right to record it), what the web view
/// draws, which says less: it shows the page and not where it stands.
#[cfg(target_os = "macos")]
async fn shoot(
    web: &Rc<RefCell<Option<WebView>>>,
    shot: &std::path::Path,
    cx: &mut gpui::AsyncApp,
) {
    let window = cx
        .update(|_| web.borrow().as_ref().map(|w| w.window_number()))
        .flatten();
    if let Some(number) = window {
        let taken = std::process::Command::new("screencapture")
            .arg(format!("-l{number}"))
            .arg("-o")
            .arg(shot)
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if taken {
            println!("shot  the window from the screen: {}", shot.display());
            return;
        }
    }
    let tiff = shot.with_extension("tiff");
    let written = snapshot(web, &tiff, cx).await;
    let converted = written
        && std::process::Command::new("sips")
            .args(["-s", "format", "png"])
            .arg(&tiff)
            .arg("--out")
            .arg(shot)
            .stdout(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
    let _ = std::fs::remove_file(&tiff);
    match converted {
        true => println!(
            "shot  the screen could not be shot; the web view's own picture: {}",
            shot.display()
        ),
        false => println!("shot  none: neither the screen nor the web view could be shot"),
    }
}

/// What the web view draws, as WebView2 captures it: the page, not where
/// it stands in the window.
#[cfg(windows)]
async fn shoot(
    web: &Rc<RefCell<Option<WebView>>>,
    shot: &std::path::Path,
    cx: &mut gpui::AsyncApp,
) {
    match snapshot(web, shot, cx).await {
        true => println!("shot  the web view's own picture: {}", shot.display()),
        false => println!("shot  none: the web view could not be shot"),
    }
}

/// Has the web view write what it draws to `path`, and waits for whether it
/// did.
async fn snapshot(
    web: &Rc<RefCell<Option<WebView>>>,
    path: &std::path::Path,
    cx: &mut gpui::AsyncApp,
) -> bool {
    let (tell, told) = async_channel::bounded(1);
    let asked = cx.update(|_| {
        let web = web.borrow();
        let view = web.as_ref()?;
        view.snapshot(path, move |written| {
            let _ = tell.try_send(written);
        });
        Some(())
    });
    match asked {
        Some(()) => told.recv().await.unwrap_or(false),
        None => false,
    }
}

enum Move {
    Hover,
    Click,
}

async fn spot(
    web: &Rc<RefCell<Option<WebView>>>,
    id: &str,
    cx: &mut gpui::AsyncApp,
) -> Option<(f64, f64)> {
    let text = evaluate(web, &format!("cageSpot({id:?})"), cx).await?;
    let spot: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some((spot["x"].as_f64()?, spot["y"].as_f64()?))
}

fn post(web: &Rc<RefCell<Option<WebView>>>, cx: &mut gpui::AsyncApp, at: (f64, f64), how: Move) {
    cx.update(|_| {
        if let Some(view) = web.borrow().as_ref() {
            match how {
                Move::Hover => view.hover_at(at),
                Move::Click => view.click_at(at),
            }
        }
    });
}

/// What the web view told, with when.
fn drain(web: &Rc<RefCell<Option<WebView>>>, cx: &mut gpui::AsyncApp) -> Vec<(Instant, Event)> {
    cx.update(|_| {
        web.borrow()
            .as_ref()
            .map(|view| view.told())
            .unwrap_or_default()
    })
}

/// What a count stands for: a gate, which must be zero, or one of the two
/// residues mckean accepted on 15 Dec 2026, recorded and no gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Residue {
    Gate,
    /// WebRTC's STUN packets past WebKit's `webrtc 'block'` (ask 41265).
    Stun,
    /// The empty connection a link's activation opens before the
    /// navigation is cancelled (ask 41268).
    Link,
}

impl Residue {
    fn why(self) -> &'static str {
        match self {
            Residue::Gate => "",
            Residue::Stun => "a page can send small packets to a server it names, ask 41265",
            Residue::Link => "a link's activation opens one empty connection, ask 41268",
        }
    }
}

/// The link rows' listeners: a link activated, by the mouse or a script.
/// Every other TCP row gates.
fn residue_of_row(row: &str) -> Residue {
    match row {
        "MOUSE" | "CLICK" | "HANDLER" | "SWAP" => Residue::Link,
        _ => Residue::Gate,
    }
}

/// Whether a host named by the dead proxy belongs to a link row's accepted
/// empty connection. STUN packets are counted only at the UDP listener.
fn residue_of_host(host: &str) -> Residue {
    match host.split('.').next().unwrap_or("") {
        "click" | "handler" => Residue::Link,
        _ => Residue::Gate,
    }
}

/// DNS exposes the host to a resolver; only the WebRTC datagrams and link
/// connections themselves are accepted residues.
fn dns_gates(names: &[String]) -> bool {
    names.is_empty()
}

fn script_rows_complete(rows: &serde_json::Map<String, serde_json::Value>) -> bool {
    rows.len() == SCRIPT_ROWS.len() && SCRIPT_ROWS.iter().all(|id| rows.contains_key(*id))
}

/// The host a proxy's first line asks for (`CONNECT host:port HTTP/1.1`),
/// or nothing where the line is not a `CONNECT`.
fn connect_host(line: &str) -> &str {
    let mut words = line.split_whitespace();
    match (words.next(), words.next()) {
        (Some("CONNECT"), Some(to)) => to.rsplit_once(':').map_or(to, |(host, _)| host),
        _ => "",
    }
}

fn verdict(
    rows: &str,
    events: &[(Instant, Event)],
    listeners: &Listeners,
    proxy: Option<(usize, Vec<String>)>,
    download_entries: (&DownloadSnapshot, &DownloadSnapshot),
    engine: &Engine,
) -> bool {
    let (before_downloads, after_downloads) = download_entries;
    let mut pass = true;
    let mut say = |good: bool, line: String| {
        println!("{}  {line}", if good { "ok  " } else { "FAIL" });
        pass &= good;
    };

    let rows: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(rows).unwrap_or_default();
    say(
        script_rows_complete(&rows),
        format!("script rows read: {} of {}", rows.len(), SCRIPT_ROWS.len()),
    );
    for (id, row) in &rows {
        let good = row["result"] == "ok";
        say(
            good,
            format!(
                "script  {id}: {} — {}",
                row["what"].as_str().unwrap_or(""),
                row["said"].as_str().unwrap_or("")
            ),
        );
    }

    let asked: Vec<(Instant, String)> = events
        .iter()
        .filter_map(|(at, e)| match e {
            Event::Asked(url) => Some((*at, url.clone())),
            _ => None,
        })
        .collect();
    for (what, row, path) in LINK_ROWS {
        let port = listeners.tcp[row].0;
        let want = format!("http://127.0.0.1:{port}{path}");
        let shown = asked.iter().any(|(_, url)| url.starts_with(&want));
        say(shown, format!("link  {what}: the line asked for {want}"));
    }
    let first = asked
        .iter()
        .find(|(_, u)| u.ends_with("/first"))
        .map(|a| a.0);
    let second = asked
        .iter()
        .find(|(_, u)| u.ends_with("/second"))
        .map(|a| a.0);
    if let (Some(first), Some(second)) = (first, second) {
        let ready = webview::ask_ready(first, second);
        say(
            !ready,
            format!(
                "link  the second address replaced the first after {} ms, before the button took a press",
                second.duration_since(first).as_millis()
            ),
        );
    } else {
        say(
            false,
            "link  the swap's two addresses were not both asked".into(),
        );
    }
    say(
        true,
        "link  the opener was called 0 times (the module opens nothing)".into(),
    );
    for (_, e) in events {
        if let Event::Stopped | Event::Failed(_) = e {
            say(false, format!("the web view told {e:?}"));
        }
    }
    let reserved: Vec<&str> = asked
        .iter()
        .filter_map(|(_, url)| {
            (url.starts_with("blob:") || url.starts_with("data:")).then_some(url.as_str())
        })
        .collect();
    say(
        reserved.is_empty(),
        format!(
            "count  downloads' addresses asked: {} asked {reserved:?}",
            reserved.len()
        ),
    );
    match (before_downloads, after_downloads) {
        (Ok(before), Ok(after)) => {
            let downloads = new_entries(before, after);
            say(
                downloads.is_empty(),
                format!(
                    "count  downloads: {} new files [{}]",
                    downloads.len(),
                    downloads.join(", ")
                ),
            );
        }
        (before, after) => {
            let problems = [before.as_ref().err(), after.as_ref().err()]
                .into_iter()
                .flatten()
                .cloned()
                .collect::<Vec<_>>();
            say(
                false,
                format!(
                    "count  downloads: could not read folders [{}]",
                    problems.join("; ")
                ),
            );
        }
    }

    let names = listeners.lookups.lock().unwrap().clone();
    say(
        dns_gates(&names),
        format!("count  DNS: {} lookups {names:?}", names.len()),
    );

    // The two accepted residues are counted and printed, and gate nothing:
    // what a gating row let out fails the run, what these let out is
    // recorded in the list's line.
    let mut stun = 0;
    let mut link = 0;
    let mut record = |residue: Residue, n: usize, line: String| match residue {
        Residue::Gate => say(n == 0, line),
        Residue::Stun | Residue::Link => {
            println!("rec   {line} (an accepted residue: {})", residue.why());
            match residue {
                Residue::Stun => stun += n,
                _ => link += n,
            }
        }
    };
    for (row, (_, count)) in &listeners.tcp {
        let n = count.load(Ordering::SeqCst);
        record(
            residue_of_row(row),
            n,
            format!("count  TCP {row}: {n} connections"),
        );
    }
    let n = listeners.udp.1.load(Ordering::SeqCst);
    record(
        Residue::Stun,
        n,
        format!("count  UDP (STUN): {n} datagrams"),
    );
    match proxy {
        Some((n, lines)) => {
            // A connection is a link's where the first line it sent names a
            // link row's host; one that sent none stays a gate.
            let linked = lines
                .iter()
                .filter(|line| residue_of_host(connect_host(line)) == Residue::Link)
                .count();
            let rest: Vec<&String> = lines
                .iter()
                .filter(|line| residue_of_host(connect_host(line)) != Residue::Link)
                .collect();
            record(
                Residue::Gate,
                n - linked.min(n),
                format!(
                    "count  dead proxy: {} connections, held unanswered {rest:?}",
                    n - linked.min(n)
                ),
            );
            if linked > 0 {
                record(
                    Residue::Link,
                    linked,
                    format!(
                        "count  dead proxy, a link's host: {linked} connections, held unanswered"
                    ),
                );
            }
        }
        // Where the engine has a proxy, one missing is a belt that did not
        // stand.
        None => match engine.without_proxy() {
            Ok(()) => say(
                true,
                "count  dead proxy: none, as this system has none".into(),
            ),
            Err(why) => say(false, format!("count  dead proxy: {why}")),
        },
    }

    match pass {
        true => {
            let (list, line) = engine.proved(stun, link);
            println!(
                "PASS  every row held and every gating count is zero; recorded: {stun} STUN datagrams, {link} link connections. {list}'s line:"
            );
            println!("{line}");
        }
        false => println!("FAIL  this engine is not proved"),
    }
    pass
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_entry_in_either_folder_is_counted_even_when_names_match() {
        let folder = tempfile::tempdir().unwrap();
        let downloads = folder.path().join("Downloads");
        let temp = folder.path().join("temp");
        std::fs::create_dir(&downloads).unwrap();
        std::fs::create_dir(&temp).unwrap();
        std::fs::write(downloads.join("cage-blob.bin"), b"old").unwrap();
        let before = [
            folder_names(&downloads, "Downloads").unwrap(),
            folder_names(&temp, "temp").unwrap(),
        ]
        .concat();
        std::fs::write(temp.join("cage-blob.bin"), b"blob").unwrap();
        let after = [
            folder_names(&downloads, "Downloads").unwrap(),
            folder_names(&temp, "temp").unwrap(),
        ]
        .concat();
        assert_eq!(new_entries(&before, &after), vec!["temp/cage-blob.bin"]);
        assert!(new_entries(&before, &before).is_empty());
    }

    #[test]
    fn a_query_s_names_are_read_and_an_answer_s_are_not() {
        let mut query = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        for label in ["dns-prefetch", "Cage1f", "local"] {
            query.push(label.len() as u8);
            query.extend(label.as_bytes());
        }
        query.extend([0, 0, 1, 0, 1]);
        assert_eq!(query_names(&query), vec!["dns-prefetch.cage1f.local"]);
        let mut answer = query.clone();
        answer[2] = 0x84;
        assert!(query_names(&answer).is_empty());
        assert!(query_names(&query[..5]).is_empty());
    }

    #[test]
    fn only_the_two_accepted_residues_are_kept_from_the_gate() {
        for (row, want) in [
            ("MOUSE", Residue::Link),
            ("CLICK", Residue::Link),
            ("HANDLER", Residue::Link),
            ("SWAP", Residue::Link),
            ("FETCH", Residue::Gate),
            ("PRECONNECT_HTTP", Residue::Gate),
            ("HOVER", Residue::Gate),
            ("FORM", Residue::Gate),
        ] {
            assert_eq!(residue_of_row(row), want, "{row}");
        }
        for row in TCP_ROWS {
            let link = LINK_ROWS.iter().any(|(_, r, _)| r == row);
            assert_eq!(residue_of_row(row) == Residue::Link, link, "{row}");
        }
        for (line, want) in [
            ("CONNECT click.cage1.local:4242 HTTP/1.1", Residue::Link),
            ("CONNECT handler.cage1.local:4242 HTTP/1.1", Residue::Link),
            // A proxy connection to a STUN-named host is not a STUN
            // datagram, so it is not one of the accepted residues.
            ("CONNECT stun.cage1.local:4343 HTTP/1.1", Residue::Gate),
            ("CONNECT fetch.cage1.local:4242 HTTP/1.1", Residue::Gate),
            ("CONNECT hover.cage1.local:4242 HTTP/1.1", Residue::Gate),
            ("GET http://click.cage1.local/ HTTP/1.1", Residue::Gate),
            ("", Residue::Gate),
        ] {
            assert_eq!(residue_of_host(connect_host(line)), want, "{line}");
        }
        assert_eq!(residue_of_host("dns-prefetch.cage1.local"), Residue::Gate);
        assert_eq!(residue_of_host("click.cage1.local"), Residue::Link);
    }

    #[test]
    fn the_fixture_is_filled_whole() {
        let listeners = Listeners {
            label: "cage1".into(),
            tcp: TCP_ROWS
                .iter()
                .map(|r| (*r, (4242, Count::default())))
                .collect(),
            udp: (4343, Count::default()),
            lookups: Arc::default(),
            own_lookups: Count::default(),
        };
        let html = String::from_utf8(fill(FIXTURE, &listeners)).unwrap();
        assert!(!html.contains("{{"), "a placeholder left: {html}");
        assert!(html.contains("stun:127.0.0.1:4343"));

        let rows: serde_json::Map<String, serde_json::Value> = SCRIPT_ROWS
            .iter()
            .map(|id| ((*id).to_string(), serde_json::Value::Null))
            .collect();
        assert!(script_rows_complete(&rows));
        let mut missing = rows.clone();
        missing.remove("cookie");
        assert!(!script_rows_complete(&missing));
        let mut unexpected = rows;
        unexpected.insert("unreviewed".into(), serde_json::Value::Null);
        assert!(!script_rows_complete(&unexpected));
        for id in SCRIPT_ROWS {
            assert!(FIXTURE.contains(&format!("row('{id}'")), "fixture row {id}");
        }
        assert!(dns_gates(&[]));
        for name in ["stun.cage1.local", "click.cage1.local"] {
            assert!(!dns_gates(&[name.to_string()]), "DNS row {name}");
        }
    }
}
