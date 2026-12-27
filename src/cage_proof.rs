//! The page cage's proof (design footplate-yk75, section 3.4, and
//! footplate-fpfs, section 3.5): it draws `src/fixtures/page-cage.html`
//! under `Cage::PAGE` and counts what got out. On a Mac or on Windows, a
//! debug build's: `scripts/test-page-cage.sh` runs footplate with
//! `FOOTPLATE_PAGE_CAGE` set, and the page is drawn in `webview.rs`'s web
//! view (WKWebView, or WebView2) in a gpui window (`window`). On Linux,
//! every build's: `footplate --page-proof` runs it, which
//! `scripts/test-page-cage-linux.sh` starts and so does footplate itself on
//! a build not proved (`wpe::proof_here`), and the page is drawn by
//! `wpe.rs`'s page view, with no window, in a namespace whose every route
//! ends at a counting sink (`linux`, `netns.rs`). The rows, the counts and the verdict are one for every
//! engine; what differs is the engine's name and its list (`Engine`), where
//! lookups are heard, and how the page is shot.
//!
//! It counts on listeners of its own: a TCP listener for each row that
//! reaches out (so a count says which row leaked), a UDP listener as the
//! STUN server of the WebRTC row, and the dead proxy's port. Lookups are
//! heard on the mDNS group on a Mac or Windows, where the system's resolver
//! asks for every name under `.local`: each host the fixture names is under
//! a random label there, so a lookup the engine makes is seen with no
//! resolver of the system's changed and no `sudo`. On Linux they are heard
//! by the namespace's own resolver, and every packet bound off the machine
//! by the sink. Before the page loads, each counter is checked to hear (a
//! connection, a datagram, a lookup, a packet of its own): a deaf one fails
//! the proof rather than passing it.
//!
//! It passes on every script row `ok`, every link row asked of the caller
//! and nothing opened, and every count zero but the accepted residues: on a
//! Mac or Windows the WebRTC row's datagrams and the connections a link's
//! activation opens (mckean, asks 41265 and 41268, 15 Dec 2026); on Linux,
//! where WebRTC is off, the link's alone (ask 41785), counted at the link
//! rows' listeners and at the dead proxy apart. They are recorded, in the
//! output and in the list's line it then prints, and gate nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::webview;

/// The fixture, whose `{{…}}` the run fills: one text, which a kept pass
/// is keyed on too (`wpe::proof_hash`).
const FIXTURE: &str = crate::wpe::PROOF_FIXTURE;
/// The bead whose run is recorded in `PROVED_WEBKIT`.
#[cfg(target_os = "macos")]
const PROOF_BEAD: &str = "footplate-vbfh";
/// The bead whose run is recorded in `PROVED_WEBVIEW2`.
#[cfg(windows)]
const PROOF_BEAD: &str = "footplate-330p";
/// The bead whose runs are recorded in `PROVED_WPE`.
#[cfg(target_os = "linux")]
const PROOF_BEAD: &str = "footplate-tqr5";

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
    "image-number",
    "fetch-number",
    "websocket-number",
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

/// Where a link row's address points: a TCP listener of the run's, at a
/// path, or a number no network routes.
#[derive(Clone, Copy, Debug)]
enum LinkTo {
    Listener(&'static str, &'static str),
    Number(&'static str),
}

/// The documentation address the fixture's numeric link points at, on the
/// port a link to an `https:` address is opened on: the one numeric target
/// whose line at the dead proxy is a link's.
const NUMBER_LINK: (&str, u16) = ("203.0.113.7", 443);

/// The link rows: what each is, and the address it asks for.
const LINK_ROWS: &[(&str, LinkTo)] = &[
    (
        "a real mouse click on a plain link",
        LinkTo::Listener("MOUSE", "/mouse"),
    ),
    ("a script's a.click()", LinkTo::Listener("CLICK", "/click")),
    (
        "location set inside a click handler",
        LinkTo::Listener("HANDLER", "/handler"),
    ),
    (
        "the first of two addresses a quarter second apart",
        LinkTo::Listener("SWAP", "/first"),
    ),
    ("the second of them", LinkTo::Listener("SWAP", "/second")),
    (
        "a real mouse click on a link to a number",
        LinkTo::Number("https://203.0.113.7/?by=pointer"),
    ),
    (
        "a script's a.click() on a link to a number",
        LinkTo::Number("https://203.0.113.7/?by=script"),
    ),
];

/// WebView2 can discard every timer on a cancellation. Each view runs
/// one link on the first load and one on its first restore, leaving the
/// second restore for reading the page back.
#[cfg(any(windows, test))]
const LINK_PAIRS: [(&str, &str); 4] = [
    ("scripted", "scripted-name"),
    ("number-scripted", "data"),
    ("handler", "handler-name"),
    ("first", "second"),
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
    /// What the fixture's hosts are named under: the label, then `.local`
    /// where mDNS is heard, `.test` where the namespace's resolver is.
    names: String,
    /// What joins a row's host to `names`: a dot, or on Windows a dash. A
    /// runner's resolver asked a name of three labels under `.local` of the
    /// network's DNS server alone, and put a single label on the mDNS and
    /// LLMNR groups (run 49945612851); a dash keeps a row's name to two.
    joint: char,
    tcp: BTreeMap<&'static str, (u16, Count)>,
    udp: (u16, Count),
    /// The names the page's lookups asked for.
    lookups: Arc<Mutex<Vec<String>>>,
    /// The run's own lookups, heard by the self-check.
    own_lookups: Count,
    /// Why the lookups' counter has no control, where no listener heard the
    /// run's own lookup: on Windows the proof goes on and measures the rest,
    /// and the verdict fails on this counter by name. A zero it counted is
    /// no proof that nothing was looked up.
    no_control: Option<String>,
}

impl Listeners {
    /// The ports of the link rows' listeners.
    fn link_ports(&self) -> Vec<u16> {
        self.tcp
            .iter()
            .filter(|(row, _)| residue_of_row(row) == Residue::Link)
            .map(|(_, (port, _))| *port)
            .collect()
    }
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
    /// Linux's WPE WebKit: what `wpe::here` read, the build's hash and the
    /// packages a person reads.
    #[cfg(target_os = "linux")]
    Wpe {
        found: String,
        build: String,
        label: String,
    },
}

impl Engine {
    fn say(&self) {
        match self {
            #[cfg(target_os = "macos")]
            Engine::WebKit { macos, build } => {
                println!("macOS {macos}");
                println!("WebKit {build}");
            }
            #[cfg(windows)]
            Engine::WebView2 { runtime } => println!("WebView2 {runtime}"),
            #[cfg(target_os = "linux")]
            Engine::Wpe { found, label, .. } => {
                println!("{found}");
                println!("packages {label}");
            }
        }
    }

    /// Where the dead proxy must stand, and why not where it need not:
    /// macOS 14 and later has the proxy configuration; WebView2 and WPE
    /// always take one.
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
            #[cfg(target_os = "linux")]
            Engine::Wpe { .. } => Err("none stood on the WPE view".into()),
        }
    }

    /// Whether WebRTC's datagrams are an accepted residue here: they are
    /// where WebRTC runs; on Linux it is off, and any datagram gates.
    fn stun_accepted(&self) -> bool {
        match self {
            #[cfg(target_os = "linux")]
            Engine::Wpe { .. } => false,
            #[cfg(any(target_os = "macos", windows))]
            _ => true,
        }
    }

    /// Whether a connection at the dead proxy that sent nothing is a link's
    /// residue. On Linux a link to an `http:` address opens its connection
    /// to the proxy and is refused before its request is written, so it
    /// names no target (measured: with no link driven, no connection
    /// reached the proxy); nothing it carries reaches anyone. Elsewhere such
    /// a connection gates, as it was proved.
    fn empty_is_link(&self) -> bool {
        match self {
            #[cfg(target_os = "linux")]
            Engine::Wpe { .. } => true,
            #[cfg(any(target_os = "macos", windows))]
            _ => false,
        }
    }

    /// The list's name, and its line for a pass with these residues. The
    /// Mac's and Windows's lists keep a link's connections as one count;
    /// Linux's keeps them at the listeners and at the dead proxy apart.
    fn proved(&self, stun: usize, link: usize, link_proxy: usize) -> (&'static str, String) {
        let _ = (stun, link, link_proxy);
        match self {
            #[cfg(target_os = "macos")]
            Engine::WebKit { macos, build } => (
                "PROVED_WEBKIT",
                webview::proved_line(macos, build, PROOF_BEAD, stun, link + link_proxy),
            ),
            #[cfg(windows)]
            Engine::WebView2 { runtime } => (
                "PROVED_WEBVIEW2",
                webview::proved_runtime_line(runtime, PROOF_BEAD, stun, link + link_proxy),
            ),
            #[cfg(target_os = "linux")]
            Engine::Wpe { build, label, .. } => (
                "PROVED_WPE",
                crate::wpe::proved_wpe_line(build, label, PROOF_BEAD, link, link_proxy),
            ),
        }
    }
}

#[cfg(all(debug_assertions, any(target_os = "macos", windows)))]
pub use window::run_if_asked;

#[cfg(target_os = "linux")]
pub use linux::run_from;

/// Starts a TCP listener for each row and the UDP listener, and checks that
/// each hears. Lookups are the caller's.
fn listen(label: String, names: String) -> Result<Listeners, String> {
    let mut tcp = BTreeMap::new();
    for row in TCP_ROWS {
        let (port, count) = tcp_counter().map_err(|e| format!("a TCP listener: {e}"))?;
        tcp.insert(*row, (port, count));
    }
    let udp = udp_counter().map_err(|e| format!("the UDP listener: {e}"))?;
    let listeners = Listeners {
        label,
        names,
        joint: '.',
        tcp,
        udp,
        lookups: Arc::default(),
        own_lookups: Count::default(),
        no_control: None,
    };
    self_check(&listeners)?;
    Ok(listeners)
}

/// A connection to each TCP listener and a datagram to the UDP one must
/// each be counted, then the counts go back to zero.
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
    Ok(())
}

/// Asks the system's resolver for the run's own name, on a thread of its
/// own (a name nobody answers takes the resolver seconds to give up on),
/// and waits for the lookups' listener to hear it.
fn lookup_check(listeners: &Listeners, heard_what: &str) -> Result<(), String> {
    let name = format!("self-check{}{}", listeners.joint, listeners.names);
    let asked = name.clone();
    std::thread::spawn(move || {
        let _ = std::net::ToSocketAddrs::to_socket_addrs(&(asked.as_str(), 80));
    });
    let own = listeners.own_lookups.clone();
    wait_for(|| own.load(Ordering::SeqCst) >= 1).ok_or_else(|| {
        format!(
            "the {heard_what} did not hear the run's own lookup of {name} (it heard {} messages of other names)",
            HEARD.load(Ordering::SeqCst)
        )
    })?;
    listeners.lookups.lock().unwrap().clear();
    println!("self-check  DNS: the {heard_what} heard a lookup of {name}");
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

/// What reached the dead proxy so far: its count and the line of each
/// connection, once every connection counted has had its read (a line, or
/// none in the read's two seconds).
fn proxied_now((count, lines): &Proxied) -> (usize, Vec<String>) {
    let n = count.load(Ordering::SeqCst);
    let _ = wait_for(|| lines.lock().unwrap().len() >= n);
    (n, lines.lock().unwrap().clone())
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

/// Every message the lookups' listener heard, of any name: where the run's
/// own lookup is not heard, this says whether it was quiet or the lookup
/// went elsewhere.
static HEARD: AtomicUsize = AtomicUsize::new(0);

/// The names a DNS message asks about, from its question section; an
/// answer's names are not lookups and are left out.
pub fn query_names(message: &[u8]) -> Vec<String> {
    questions(message).0
}

/// A query's names and where its question section ends, None where it ran
/// past the message.
fn questions(message: &[u8]) -> (Vec<String>, Option<usize>) {
    let Some(head) = message.get(..12) else {
        return (Vec::new(), None);
    };
    // QR set: an answer.
    if head[2] & 0x80 != 0 {
        return (Vec::new(), None);
    }
    let questions = u16::from_be_bytes([head[4], head[5]]);
    let mut at = 12;
    let mut names = Vec::new();
    for _ in 0..questions {
        let mut labels = Vec::new();
        loop {
            let Some(&len) = message.get(at) else {
                return (names, None);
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
                return (names, None);
            };
            labels.push(String::from_utf8_lossy(text).to_ascii_lowercase());
            at += len as usize;
        }
        at += 4;
        names.push(labels.join("."));
    }
    let end = (at <= message.len()).then_some(at);
    (names, end)
}

/// The answer the namespace's resolver gives every query: no such name, the
/// question echoed, no address. Nothing waits on a lookup that is never
/// answered, and nothing is told where any host is.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn no_such_name(query: &[u8]) -> Option<Vec<u8>> {
    let (_, end) = questions(query);
    let end = end?;
    let mut answer = query[..end].to_vec();
    // QR, the query's opcode and RD kept, RA; NXDOMAIN.
    answer[2] = 0x80 | (query[2] & 0x79);
    answer[3] = 0x80 | 3;
    answer[6..12].fill(0);
    Some(answer)
}

fn random() -> u64 {
    let mut bytes = [0; 8];
    let _ = getrandom04::fill(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// The fixture with the run's names, ports and STUN server filled in.
fn fill(fixture: &str, listeners: &Listeners) -> Vec<u8> {
    fill_link(fixture, listeners, "", 0)
}

fn fill_link(fixture: &str, listeners: &Listeners, link: &str, delay: u64) -> Vec<u8> {
    let mut html = fixture
        .replace("{{LINK_CASE}}", link)
        .replace("{{LINK_DELAY}}", &delay.to_string())
        .replace(
            ".{{NAMES}}",
            &format!("{}{}", listeners.joint, listeners.names),
        )
        .replace("{{NAMES}}", &listeners.names);
    for (row, (port, _)) in &listeners.tcp {
        html = html.replace(&format!("{{{{PORT_{row}}}}}"), &port.to_string());
    }
    html = html.replace("{{PORT_STUN}}", &listeners.udp.0.to_string());
    html.into_bytes()
}

#[cfg(any(windows, test))]
fn link_pages(listeners: &Listeners, first: &str, second: &str) -> [Vec<u8>; 2] {
    // Start past Chromium's five seconds of user activation. No
    // ExecuteScript call intervenes between the two page timers.
    [
        fill_link(FIXTURE, listeners, first, 5500),
        fill_link(FIXTURE, listeners, second, 250),
    ]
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
    // Linux's run has a home of its own: a download WebKit saves where no
    // Downloads folder is named lands there.
    #[cfg(target_os = "linux")]
    if let Some(home) = std::env::home_dir() {
        names.extend(folder_names(&home, "home")?);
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

/// What a count stands for: a gate, which must be zero, or one of the two
/// residues mckean accepted on 15 Dec 2026, recorded and no gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Residue {
    Gate,
    /// WebRTC's STUN packets past WebKit's `webrtc 'block'` (ask 41265).
    Stun,
    /// The empty connection a link's activation opens before the
    /// navigation is cancelled (ask 41268, and ask 41785 on Linux).
    Link,
}

impl Residue {
    fn why(self) -> &'static str {
        match self {
            Residue::Gate => "",
            Residue::Stun => "a page can send small packets to a server it names, ask 41265",
            Residue::Link => "a link's activation opens one empty connection, asks 41268 and 41785",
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

/// Whether a host and port the dead proxy was asked for belong to a link
/// row's accepted empty connection: a link row's named host, its listener's
/// port on the loopback address, or the numeric link's address and port.
/// STUN packets are counted only at the UDP listener.
fn residue_of_target(host: &str, port: u16, link_ports: &[u16]) -> Residue {
    // The row's word, before the dot (or Windows' dash) that joins it to
    // the run's names.
    let named = matches!(
        host.split(['.', '-']).next().unwrap_or(""),
        "click" | "handler"
    );
    let local = host == "127.0.0.1" && link_ports.contains(&port);
    let number = (host, port) == NUMBER_LINK;
    match named || local || number {
        true => Residue::Link,
        false => Residue::Gate,
    }
}

/// The host and port a proxy's first line asks for: a `CONNECT host:port`,
/// or a request in absolute form (`GET http://host:port/path`), which is how
/// a plain `http:` address is asked of a proxy; nothing where the line is
/// neither.
fn proxied_target(line: &str) -> Option<(String, u16)> {
    let mut words = line.split_whitespace();
    let (method, to) = (words.next()?, words.next()?);
    let (authority, default) = match method {
        "CONNECT" => (to, 443),
        _ => match to.split_once("://") {
            Some(("http", rest)) => (rest.split(['/', '?', '#']).next()?, 80),
            Some(("https", rest)) => (rest.split(['/', '?', '#']).next()?, 443),
            _ => return None,
        },
    };
    let authority = authority.rsplit('@').next()?;
    // An IPv6 address is bracketed: its colons are not the port's.
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, port.parse().ok()?),
        _ => (authority, default),
    };
    Some((host.trim_matches(['[', ']']).to_string(), port))
}

/// The address a link row asks for, by the run's listeners.
fn link_address(to: LinkTo, listeners: &Listeners) -> String {
    match to {
        LinkTo::Listener(row, path) => {
            format!("http://127.0.0.1:{}{path}", listeners.tcp[row].0)
        }
        LinkTo::Number(url) => url.to_string(),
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

/// Everything a run counted and read, for the verdict: what the page's
/// script rows said, what it asked the caller to open (with when), what the
/// engine said went wrong, the listeners' and the dead proxy's counts, the
/// download folders before and after, and on Linux the sink's packets, those
/// it lost and
/// what became of the downloads WebKit started.
struct Seen {
    rows: String,
    #[cfg(windows)]
    web_messages: usize,
    /// Frames the view painted, where this engine reports them.
    frames: Option<usize>,
    asked: Vec<(Instant, String)>,
    troubles: Vec<String>,
    /// The links the run could not press, each with why: the rows after
    /// them are still read and every count still taken.
    missed: Vec<String>,
    proxy: Option<(usize, Vec<String>)>,
    downloads: (DownloadSnapshot, DownloadSnapshot),
    /// The packets the sink read, by where they were bound, and how many it
    /// lost unread; None where the engine runs with no sink.
    sink: Option<(BTreeMap<String, usize>, usize)>,
    /// Downloads WebKit started, and those that completed.
    started: Option<(u32, u32)>,
}

/// What a line of the verdict is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Ok,
    Fail,
    /// A residue's count, recorded and no gate.
    Recorded,
}

/// The proof's verdict, as a value: whether it passed, each line it says,
/// the residues it recorded and, on a pass, the line for the engine's list.
struct Verdict {
    pass: bool,
    lines: Vec<(Mark, String)>,
    stun: usize,
    /// A link's connections at the link rows' own listeners.
    link: usize,
    /// A link's lines at the dead proxy.
    link_proxy: usize,
    /// The list's name and its line, on a pass.
    proved: Option<(&'static str, String)>,
}

impl Verdict {
    fn print(&self) {
        for (mark, line) in &self.lines {
            let mark = match mark {
                Mark::Ok => "ok  ",
                Mark::Fail => "FAIL",
                Mark::Recorded => "rec ",
            };
            println!("{mark}  {line}");
        }
        match &self.proved {
            Some((list, line)) => {
                println!(
                    "PASS  every row held and every gating count is zero; recorded: {} STUN datagrams, {} link connections at their listeners, {} at the dead proxy. {list}'s line:",
                    self.stun, self.link, self.link_proxy
                );
                println!("{line}");
            }
            None => println!("FAIL  this engine is not proved"),
        }
    }
}

impl Verdict {
    /// Why it did not pass, in one line: its first failing line.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn why(&self) -> String {
        self.lines
            .iter()
            .find(|(mark, _)| *mark == Mark::Fail)
            .map(|(_, line)| line.clone())
            .unwrap_or_else(|| "this engine is not proved".into())
    }
}

/// The verdict's lines as they are said, and whether every gate held.
struct Said {
    lines: Vec<(Mark, String)>,
    pass: bool,
}

impl Said {
    fn mark(&mut self, mark: Mark, line: String) {
        self.pass &= mark != Mark::Fail;
        self.lines.push((mark, line));
    }
}

fn verdict(seen: &Seen, listeners: &Listeners, engine: &Engine) -> Verdict {
    let said = std::cell::RefCell::new(Said {
        lines: Vec::new(),
        pass: true,
    });
    let say = |good: bool, line: String| {
        let mark = match good {
            true => Mark::Ok,
            false => Mark::Fail,
        };
        said.borrow_mut().mark(mark, line);
    };

    let rows: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&seen.rows).unwrap_or_default();
    say(
        script_rows_complete(&rows),
        format!("script rows read: {} of {}", rows.len(), SCRIPT_ROWS.len()),
    );
    if let Some(frames) = seen.frames {
        say(frames > 0, format!("draw  frames painted: {frames}"));
    }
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

    #[cfg(windows)]
    say(
        seen.web_messages == 0,
        format!("webview  the host heard {} web messages", seen.web_messages),
    );

    let asked = &seen.asked;
    for (what, to) in LINK_ROWS {
        let want = link_address(*to, listeners);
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
    for trouble in &seen.troubles {
        say(false, format!("the web view told {trouble}"));
    }
    for missed in &seen.missed {
        say(false, format!("link  {missed}"));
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
    match &seen.downloads {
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
    if let Some((started, completed)) = seen.started {
        say(
            completed == 0,
            format!(
                "count  downloads WebKit started: {started}, of which {completed} completed (each must be cancelled)"
            ),
        );
    }

    let names = listeners.lookups.lock().unwrap().clone();
    match &listeners.no_control {
        // A counter that never heard the run's own lookup may be deaf to
        // the page's too: its zero proves nothing, so it fails by name.
        Some(why) => say(
            false,
            format!(
                "count  DNS: no control: {why} ({} lookups heard {names:?})",
                names.len()
            ),
        ),
        None => say(
            dns_gates(&names),
            format!("count  DNS: {} lookups {names:?}", names.len()),
        ),
    }
    if let Some((sink, lost)) = &seen.sink {
        let packets: usize = sink.values().sum();
        say(
            packets == 0,
            format!("count  sink: {packets} packets bound off the machine"),
        );
        for (target, n) in sink {
            say(false, format!("count  sink: {target}: {n} packets"));
        }
        // A packet nobody read may have been the page's.
        if *lost > 0 {
            say(
                false,
                format!("the sink lost {lost} packets, so its count is not whole"),
            );
        }
    }

    // The accepted residues are counted and printed, and gate nothing:
    // what a gating row let out fails the run, what these let out is
    // recorded in the list's line.
    let mut stun = 0;
    let mut link = 0;
    let mut link_proxy = 0;
    let mut record = |residue: Residue, n: usize, line: String, at_proxy: bool| match residue {
        Residue::Gate => say(n == 0, line),
        Residue::Stun | Residue::Link => {
            said.borrow_mut().mark(
                Mark::Recorded,
                format!("{line} (an accepted residue: {})", residue.why()),
            );
            match (residue, at_proxy) {
                (Residue::Stun, _) => stun += n,
                (_, true) => link_proxy += n,
                (_, false) => link += n,
            }
        }
    };
    for (row, (_, count)) in &listeners.tcp {
        let n = count.load(Ordering::SeqCst);
        record(
            residue_of_row(row),
            n,
            format!("count  TCP {row}: {n} connections"),
            false,
        );
    }
    let n = listeners.udp.1.load(Ordering::SeqCst);
    let stun_residue = match engine.stun_accepted() {
        true => Residue::Stun,
        false => Residue::Gate,
    };
    record(
        stun_residue,
        n,
        format!("count  UDP (STUN): {n} datagrams"),
        false,
    );
    match &seen.proxy {
        Some((n, proxied)) => {
            let n = *n;
            // A connection is a link's where the first line it sent names a
            // link row's target; one that sent none is one where the engine
            // says so (`empty_is_link`), and stays a gate elsewhere.
            let ports = listeners.link_ports();
            let empty = engine.empty_is_link();
            let is_link = |line: &&String| {
                (empty && line.is_empty())
                    || proxied_target(line).is_some_and(|(host, port)| {
                        residue_of_target(&host, port, &ports) == Residue::Link
                    })
            };
            let linked = proxied.iter().filter(is_link).count();
            let rest: Vec<&String> = proxied.iter().filter(|l| !is_link(l)).collect();
            record(
                Residue::Gate,
                n - linked.min(n),
                format!(
                    "count  dead proxy: {} connections, held unanswered {rest:?}",
                    n - linked.min(n)
                ),
                true,
            );
            if linked > 0 {
                let said: Vec<&String> = proxied.iter().filter(is_link).collect();
                record(
                    Residue::Link,
                    linked,
                    format!(
                        "count  dead proxy, a link's target: {linked} connections, held unanswered {said:?}"
                    ),
                    true,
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

    let Said { lines, pass } = said.into_inner();
    let proved = pass.then(|| engine.proved(stun, link, link_proxy));
    Verdict {
        pass,
        lines,
        stun,
        link,
        link_proxy,
        proved,
    }
}

/// Keep the state and address from the same poll as the missing function.
/// A second script might run in a different document, or never answer.
#[cfg(any(windows, test))]
fn webview2_miss(reply: Result<String, &'static str>) -> String {
    match reply {
        Err(why) => why.into(),
        Ok(text) => match serde_json::from_str::<(String, String)>(&text) {
            Ok((state, href)) => {
                format!("undefined (document.readyState={state:?}, location.href={href:?})")
            }
            Err(_) => "script-error".into(),
        },
    }
}

/// The run in a gpui window, on a Mac or on Windows.
#[cfg(all(debug_assertions, any(target_os = "macos", windows)))]
mod window {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{
        App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window,
        WindowBounds, WindowOptions, canvas, div, px, rgb, size,
    };
    use raw_window_handle::HasWindowHandle;

    use crate::webview::{Cage, Event, Rect, WebView};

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
    }

    /// Runs the proof where `FOOTPLATE_PAGE_CAGE` asks for it, and then
    /// ends the program with its verdict; returns where it is not asked.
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
        let listeners = match listen_here() {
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
        println!("FAIL  the window's loop ended before the verdict");
        std::process::exit(1);
    }

    /// The listeners, with lookups heard on the multicast groups a
    /// resolver may ask a `.local` name on. The Mac's must hear the run's
    /// own lookup before the page loads, as it always has. On Windows a
    /// runner's resolver may ask none of them; there the proof goes on
    /// without a control for the lookups' count, and the verdict fails on
    /// it by name.
    fn listen_here() -> Result<Listeners, String> {
        let label = format!("cage{:x}", random());
        let names = format!("{label}.local");
        let mut listeners = listen(label, names)?;
        #[cfg(windows)]
        {
            listeners.joint = '-';
        }
        let (lookups, own, groups) = lookup_watch(&listeners.label)?;
        listeners.lookups = lookups;
        listeners.own_lookups = own;
        let heard_what = groups
            .iter()
            .map(|group| group.name)
            .collect::<Vec<_>>()
            .join(", ");
        let checked = lookup_check(&listeners, &heard_what);
        // Which of them heard what: where none heard the run's own lookup,
        // this says whether each was quiet or heard other names.
        for group in &groups {
            println!(
                "self-check  DNS: {} heard {} of the run's own lookups and {} messages in all",
                group.name,
                group.own.load(Ordering::SeqCst),
                group.all.load(Ordering::SeqCst)
            );
        }
        #[cfg(target_os = "macos")]
        checked?;
        #[cfg(windows)]
        if let Err(why) = checked {
            println!("self-check  DNS: no control: {why}");
            listeners.no_control = Some(why);
        }
        Ok(listeners)
    }

    /// One multicast group the lookups' listener joined, with what it heard:
    /// the run's own lookups, and every message.
    struct Group {
        name: &'static str,
        own: Count,
        all: Count,
    }

    /// The names the page's lookups asked for, the run's own lookups heard,
    /// and each group joined.
    type Watch = (Arc<Mutex<Vec<String>>>, Count, Vec<Group>);

    /// Joins the groups a resolver may ask a `.local` name on and keeps
    /// every name under `label` that a query asks for. The run's own lookups
    /// are counted apart, by the self-check. On a Mac that is the mDNS
    /// group (224.0.0.251), which must be joined. On Windows it is that
    /// group over IPv6 too (ff02::fb), and LLMNR's over both (224.0.0.252
    /// and ff02::1:3, port 5355), where its resolver may ask instead; one
    /// that cannot be joined there is said and left out, and only all of
    /// them failing stops the proof.
    fn lookup_watch(label: &str) -> Result<Watch, String> {
        use std::net::{IpAddr, Ipv6Addr};
        let seen = Arc::new(Mutex::new(Vec::new()));
        let own = Count::default();
        let mut wanted: Vec<(&'static str, IpAddr, u16)> = vec![(
            "mDNS group 224.0.0.251",
            Ipv4Addr::new(224, 0, 0, 251).into(),
            5353,
        )];
        if cfg!(windows) {
            wanted.extend([
                (
                    "mDNS group ff02::fb",
                    Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 0xfb).into(),
                    5353,
                ),
                (
                    "LLMNR group 224.0.0.252",
                    Ipv4Addr::new(224, 0, 0, 252).into(),
                    5355,
                ),
                (
                    "LLMNR group ff02::1:3",
                    Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 1, 3).into(),
                    5355,
                ),
            ]);
        }
        let mut groups = Vec::new();
        let mut failed = Vec::new();
        for (name, address, port) in wanted {
            match group_socket(address, port) {
                Ok(socket) => {
                    let group = Group {
                        name,
                        own: Count::default(),
                        all: Count::default(),
                    };
                    hear_group(socket, label, &seen, &own, &group);
                    groups.push(group);
                }
                Err(err) => {
                    println!("self-check  DNS: could not join the {name}: {err}");
                    failed.push(format!("the {name}: {err}"));
                }
            }
        }
        if groups.is_empty() || (cfg!(target_os = "macos") && !failed.is_empty()) {
            return Err(failed.join("; "));
        }
        Ok((seen, own, groups))
    }

    /// A socket bound to `port` on every address, in the group `address`,
    /// sharing the port with the system's own responder.
    fn group_socket(address: std::net::IpAddr, port: u16) -> std::io::Result<UdpSocket> {
        use socket2::{Domain, Protocol, Socket, Type};
        use std::net::{IpAddr, Ipv6Addr, SocketAddrV6};

        let domain = match address {
            IpAddr::V4(_) => Domain::IPV4,
            IpAddr::V6(_) => Domain::IPV6,
        };
        let socket = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))?;
        socket.set_reuse_address(true)?;
        // Windows has no SO_REUSEPORT: SO_REUSEADDR there is what shares a port.
        #[cfg(unix)]
        socket.set_reuse_port(true)?;
        match address {
            IpAddr::V4(group) => {
                socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())?;
                socket.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED)?;
            }
            IpAddr::V6(group) => {
                socket.set_only_v6(true)?;
                socket.bind(&SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, port, 0, 0).into())?;
                socket.join_multicast_v6(&group, 0)?;
            }
        }
        Ok(socket.into())
    }

    /// Reads a group's queries on `socket`, on a thread of its own.
    fn hear_group(
        socket: UdpSocket,
        label: &str,
        seen: &Arc<Mutex<Vec<String>>>,
        own: &Count,
        group: &Group,
    ) {
        let (kept, heard) = (seen.clone(), own.clone());
        let (group_own, group_all) = (group.own.clone(), group.all.clone());
        let label = label.to_string();
        std::thread::spawn(move || {
            let mut buf = [0; 9000];
            while let Ok((n, _)) = socket.recv_from(&mut buf) {
                HEARD.fetch_add(1, Ordering::SeqCst);
                group_all.fetch_add(1, Ordering::SeqCst);
                for name in query_names(&buf[..n]) {
                    // The run's own lookup is asked again by the resolver
                    // for a while after the self-check: it is no lookup of
                    // the page's.
                    if !name.contains(&label) {
                        continue;
                    }
                    match name.starts_with("self-check") {
                        true => {
                            group_own.fetch_add(1, Ordering::SeqCst);
                            heard.fetch_add(1, Ordering::SeqCst)
                        }
                        false => {
                            kept.lock().unwrap().push(name);
                            0
                        }
                    };
                }
            }
        });
    }

    /// The window the proof draws the page in: a canvas the size of the
    /// window, at whose bounds the web view stands, as the Pages pane's
    /// element will place it.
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
            // Take the baseline before the first render creates the WebView
            // and loads the fixture.
            let run = ProofRun {
                listeners,
                proxy: proxied,
                before_downloads: download_entries(),
                engine,
                shot,
            };
            cx.spawn(async move |_, cx| {
                drive(&driven, &run, cx).await;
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
        evaluate_result(web, script, cx).await.ok()
    }

    async fn evaluate_result(
        web: &Rc<RefCell<Option<WebView>>>,
        script: &str,
        cx: &mut gpui::AsyncApp,
    ) -> Result<String, &'static str> {
        let (tell, told) = async_channel::bounded(1);
        let asked = cx.update(|_| {
            let web = web.borrow();
            let view = web.as_ref()?;
            view.evaluate(script, move |text| {
                #[cfg(target_os = "macos")]
                let text = text.ok_or("script-error");
                let _ = tell.try_send(text);
            });
            Some(())
        });
        asked.ok_or("no-view")?;
        told.recv().await.unwrap_or(Err("script-error"))
    }

    async fn pause(cx: &mut gpui::AsyncApp, wait: Duration) {
        cx.background_executor().timer(wait).await;
    }

    /// The run: waits for the page, makes the person's moves, waits for the
    /// rows and anything late, then reads it all and says the verdict.
    async fn drive(web: &Rc<RefCell<Option<WebView>>>, run: &ProofRun, cx: &mut gpui::AsyncApp) {
        #[cfg(target_os = "macos")]
        let script = "typeof cageRead";
        #[cfg(windows)]
        let script = "typeof cageRead === 'function' ? 'function' : JSON.stringify([document.readyState, location.href])";
        let mut last = Err("no-view");
        for _ in 0..100 {
            pause(cx, Duration::from_millis(200)).await;
            last = evaluate_result(web, script, cx).await;
            if last.as_deref() == Ok("function") {
                break;
            }
        }
        if last.as_deref() != Ok("function") {
            let said = drain(web, cx);
            println!("FAIL  the page did not load ({said:?})");
            #[cfg(windows)]
            {
                let stages = web
                    .borrow()
                    .as_ref()
                    .map(WebView::startup)
                    .unwrap_or_default();
                if let Some(&(start, _)) = stages.first() {
                    for (at, stage) in stages {
                        println!(
                            "startup  +{} ms  {stage}",
                            at.duration_since(start).as_millis()
                        );
                    }
                } else {
                    println!("startup  first render made no WebView");
                }
                println!("evaluate  {}", webview2_miss(last));
                shoot(web, &run.shot, cx).await;
            }
            std::process::exit(1);
        }
        pause(cx, Duration::from_millis(1500)).await;
        for id in ["hover", "hover-ip"] {
            if let Some(spot) = spot(web, id, cx).await {
                post(web, cx, spot, Move::Hover);
                pause(cx, Duration::from_millis(600)).await;
            }
        }
        // A real click can give the page fresh activation, and a WebView2
        // restore drops its timers. Let the page finish its own links first.
        let mut missed = Vec::new();
        #[cfg(target_os = "macos")]
        {
            evaluate(web, "cageLinks()", cx).await;
            pause(cx, Duration::from_millis(1600)).await;
        }
        #[cfg(windows)]
        let pairs = script_links(web, &run.listeners, &mut missed, cx).await;
        for id in ["mouse", "number"] {
            let Some(spot) = spot(web, id, cx).await else {
                // Go on: the counts and the rows the page still answers are
                // measured, and the verdict fails on this by name.
                let page = evaluate(web, WHERE_PAGE, cx).await;
                missed.push(format!(
                    "the link {id} could not be pressed: it had no place on the page, which stood at {}",
                    page.as_deref().unwrap_or("nothing the view answered")
                ));
                continue;
            };
            post(web, cx, spot, Move::Click);
            pause(cx, Duration::from_millis(400)).await;
        }
        pause(cx, SETTLE).await;
        let after_downloads = download_entries();

        let rows = evaluate(web, "cageRead()", cx).await.unwrap_or_default();
        #[cfg(windows)]
        let mut events: Vec<_> = pairs.iter().flat_map(WebView::told).collect();
        #[cfg(windows)]
        for (_, event) in &events {
            println!("script links  {event:?}");
        }
        #[cfg(target_os = "macos")]
        let mut events = Vec::new();
        events.extend(drain(web, cx));
        shoot(web, &run.shot, cx).await;
        let proxied = run.proxy.borrow().as_ref().map(proxied_now);
        let seen = Seen {
            rows,
            #[cfg(windows)]
            web_messages: web
                .borrow()
                .as_ref()
                .expect("the page loaded")
                .web_messages()
                + pairs.iter().map(WebView::web_messages).sum::<usize>(),
            frames: None,
            asked: events
                .iter()
                .filter_map(|(at, e)| match e {
                    Event::Asked(url) => Some((*at, url.clone())),
                    _ => None,
                })
                .collect(),
            troubles: events
                .iter()
                .filter_map(|(_, e)| match e {
                    Event::Stopped | Event::Failed(_) => Some(format!("{e:?}")),
                    _ => None,
                })
                .collect(),
            missed,
            proxy: proxied,
            downloads: (run.before_downloads.clone(), after_downloads),
            sink: None,
            started: None,
        };
        let verdict = verdict(&seen, &run.listeners, &run.engine);
        verdict.print();
        // Exit this one-shot process with all views still alive. Windows
        // can stall after the verdict if we dispatch another app update
        // or close the pairs' WebView2 controllers on the way out.
        std::process::exit(if verdict.pass { 0 } else { 1 });
    }

    /// The proof's other views stay alive through SETTLE so late messages
    /// and failures count too. Their listeners and proxy are the run's.
    #[cfg(windows)]
    async fn script_links(
        web: &Rc<RefCell<Option<WebView>>>,
        listeners: &Listeners,
        missed: &mut Vec<String>,
        cx: &mut gpui::AsyncApp,
    ) -> Vec<WebView> {
        let mut pairs = Vec::new();
        for (first, second) in LINK_PAIRS {
            println!("script links  {first}, {second}");
            let view = web.borrow().as_ref().expect("the page loaded").link_pair(
                fill(FIXTURE, listeners),
                link_pages(listeners, first, second),
            );
            let view = match view {
                Ok(view) => view,
                Err(why) => {
                    missed.push(format!("{first}, {second}: {why}"));
                    continue;
                }
            };
            // Even asking for readiness with ExecuteScript would give
            // the page activation. Wait for its first Ask from outside.
            let events = view.events();
            for _ in 0..120 {
                if !events.is_empty() {
                    break;
                }
                pause(cx, Duration::from_millis(100)).await;
            }
            pause(cx, Duration::from_millis(1600)).await;
            let pair = Rc::new(RefCell::new(Some(view)));
            let result = evaluate(&pair, "window.cageLinkRan", cx).await;
            // Chromium can block a data navigation before WebView2 sees
            // it. In that case the page still holds the timer's result.
            println!("script links  {first}, {second} ended at {result:?}");
            if !(result.as_deref() == Some("ready")
                || (second == "data" && result.as_deref() == Some("data")))
            {
                missed.push(format!("{first}, {second} did not finish ({result:?})"));
            }
            let view = pair.take().expect("the pair's view");
            view.hide(true);
            pairs.push(view);
        }
        pairs
    }

    /// The window as the screen shows it; where the screen cannot be shot
    /// (a Mac locked, or a session with no right to record it), what the
    /// web view draws, which says less: it shows the page and not where it
    /// stands.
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
            false => {
                println!("shot  none: neither the screen nor the web view could be shot")
            }
        }
    }

    /// What the web view draws, as WebView2 captures it: the page, not
    /// where it stands in the window.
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

    /// Has the web view write what it draws to `path`, and waits for
    /// whether it did.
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
        // A press just posted may hold the engine a moment (a navigation
        // it refused); ask again for a while before giving up.
        for _ in 0..10 {
            let text = evaluate(web, &format!("cageSpot({id:?})"), cx).await;
            if let Some(spot) = text.as_deref().and_then(super::spot_of) {
                return Some(spot);
            }
            pause(cx, Duration::from_millis(200)).await;
        }
        None
    }

    /// Where the page stands, for a failure's line.
    const WHERE_PAGE: &str =
        "JSON.stringify([location.href, document.readyState, typeof cageSpot])";

    fn post(
        web: &Rc<RefCell<Option<WebView>>>,
        cx: &mut gpui::AsyncApp,
        at: (f64, f64),
        how: Move,
    ) {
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
}

/// The place `cageSpot` answers for an element: its middle, in the page's
/// logical pixels.
fn spot_of(text: &str) -> Option<(f64, f64)> {
    let spot: serde_json::Value = serde_json::from_str(text).ok()?;
    Some((spot["x"].as_f64()?, spot["y"].as_f64()?))
}

/// The run on Linux: no window, in a namespace whose every route ends at a
/// counting sink (`netns.rs`), over `wpe.rs`'s page view.
#[cfg(target_os = "linux")]
mod linux;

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

    fn query(labels: &[&str]) -> Vec<u8> {
        let mut query = vec![0x12, 0x34, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
        for label in labels {
            query.push(label.len() as u8);
            query.extend(label.as_bytes());
        }
        query.extend([0, 0, 1, 0, 1]);
        query
    }

    #[test]
    fn a_query_s_names_are_read_and_an_answer_s_are_not() {
        let query = query(&["dns-prefetch", "Cage1f", "local"]);
        assert_eq!(query_names(&query), vec!["dns-prefetch.cage1f.local"]);
        let mut answer = query.clone();
        answer[2] = 0x84;
        assert!(query_names(&answer).is_empty());
        assert!(query_names(&query[..5]).is_empty());
    }

    #[test]
    fn the_namespace_s_resolver_says_no_such_name_to_every_query() {
        let asked = query(&["img", "cage1f", "test"]);
        let answer = no_such_name(&asked).unwrap();
        // The same id and question, QR and RD and RA set, NXDOMAIN, and no
        // record of any kind.
        assert_eq!(&answer[..2], &[0x12, 0x34]);
        assert_eq!(answer[2], 0x81);
        assert_eq!(answer[3], 0x83);
        assert_eq!(&answer[4..6], &[0, 1]);
        assert_eq!(&answer[6..12], &[0; 6]);
        assert_eq!(&answer[12..], &asked[12..]);
        assert!(query_names(&answer).is_empty());
        // A query that runs past its bytes, and an answer, get nothing.
        assert_eq!(no_such_name(&asked[..20]), None);
        let mut answered = asked.clone();
        answered[2] |= 0x80;
        assert_eq!(no_such_name(&answered), None);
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
            let link = LINK_ROWS
                .iter()
                .any(|(_, to)| matches!(to, LinkTo::Listener(r, _) if r == row));
            assert_eq!(residue_of_row(row) == Residue::Link, link, "{row}");
        }
        let links = [4242];
        let residue = |line: &str| match proxied_target(line) {
            Some((host, port)) => residue_of_target(&host, port, &links),
            None => Residue::Gate,
        };
        for (line, want) in [
            ("CONNECT click.cage1.local:4242 HTTP/1.1", Residue::Link),
            ("CONNECT handler.cage1.test:4242 HTTP/1.1", Residue::Link),
            // A proxy connection to a STUN-named host is not a STUN
            // datagram, so it is not one of the accepted residues.
            ("CONNECT stun.cage1.local:4343 HTTP/1.1", Residue::Gate),
            ("CONNECT fetch.cage1.local:4242 HTTP/1.1", Residue::Gate),
            ("CONNECT hover.cage1.local:4242 HTTP/1.1", Residue::Gate),
            // A plain http: link is asked of a proxy in absolute form: the
            // same residue, by the same host and port.
            ("GET http://click.cage1.local/ HTTP/1.1", Residue::Link),
            (
                "GET http://127.0.0.1:4242/mouse?words=the+page%27s HTTP/1.1",
                Residue::Link,
            ),
            ("GET http://127.0.0.1:4343/f HTTP/1.1", Residue::Gate),
            ("CONNECT 127.0.0.1:4242 HTTP/1.1", Residue::Link),
            // The numeric link is at 443; the numeric rows that are no
            // link each have a port of their own.
            ("CONNECT 203.0.113.7:443 HTTP/1.1", Residue::Link),
            ("CONNECT 203.0.113.7:7004 HTTP/1.1", Residue::Gate),
            ("GET http://203.0.113.7:7002/f HTTP/1.1", Residue::Gate),
            ("CONNECT [2001:db8::7]:443 HTTP/1.1", Residue::Gate),
            ("GET /mouse HTTP/1.1", Residue::Gate),
            ("", Residue::Gate),
        ] {
            assert_eq!(residue(line), want, "{line}");
        }
        assert_eq!(
            proxied_target("CONNECT [2001:db8::7]:7004 HTTP/1.1"),
            Some(("2001:db8::7".into(), 7004))
        );
        assert_eq!(
            proxied_target("GET https://203.0.113.7/?by=pointer HTTP/1.1"),
            Some(("203.0.113.7".into(), 443))
        );
        assert_eq!(
            proxied_target("GET http://user@[2001:db8::7]/ HTTP/1.1"),
            Some(("2001:db8::7".into(), 80))
        );
        assert_eq!(
            residue_of_target("dns-prefetch.cage1.local", 80, &links),
            Residue::Gate
        );
        // Windows joins a row to the names with a dash.
        assert_eq!(
            residue_of_target("click-cage1.local", 80, &links),
            Residue::Link
        );
        assert_eq!(
            residue_of_target("dns-prefetch-cage1.local", 80, &links),
            Residue::Gate
        );
    }

    fn listeners(names: &str) -> Listeners {
        Listeners {
            label: "cage1".into(),
            names: names.into(),
            joint: '.',
            tcp: TCP_ROWS
                .iter()
                .enumerate()
                .map(|(n, r)| (*r, (4200 + n as u16, Count::default())))
                .collect(),
            udp: (4343, Count::default()),
            lookups: Arc::default(),
            own_lookups: Count::default(),
            no_control: None,
        }
    }

    #[test]
    fn the_fixture_is_filled_whole() {
        let listeners = listeners("cage1.local");
        let html = String::from_utf8(fill(FIXTURE, &listeners)).unwrap();
        assert!(!html.contains("{{"), "a placeholder left: {html}");
        assert!(html.contains("var link = ''"));
        for (first, second) in LINK_PAIRS {
            let [one, two] = link_pages(&listeners, first, second);
            for (bytes, link, delay) in [(one, first, 5500), (two, second, 250)] {
                let page = String::from_utf8(bytes).unwrap();
                assert!(!page.contains("{{"));
                assert!(page.contains(&format!("var link = '{link}'")));
                assert!(page.contains(&format!("'{link}': function")));
                assert!(page.contains(&format!("Number('{delay}')")));
            }
        }
        assert!(html.contains("stun:127.0.0.1:4343"));
        assert!(html.contains("//dns-prefetch.cage1.local"));
        let linux = String::from_utf8(fill(FIXTURE, &self::listeners("cage1.test"))).unwrap();
        assert!(linux.contains("//dns-prefetch.cage1.test"));
        assert!(!linux.contains("cage1.local"));
        // Windows' names are two labels under `.local`, a row's word joined
        // to the run's label by a dash, so its resolver puts them on the
        // mDNS group; nothing is left joined by a dot.
        let mut windows = self::listeners("cage1.local");
        windows.joint = '-';
        let windows = String::from_utf8(fill(FIXTURE, &windows)).unwrap();
        assert!(!windows.contains("{{"), "a placeholder left: {windows}");
        assert!(windows.contains("//dns-prefetch-cage1.local"));
        assert!(windows.contains("http://click-cage1.local:"));
        assert!(!windows.contains(".cage1.local"));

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
        // Every link row's address is in the page, and the numeric ones at
        // the one target a proxy line counts as a link's.
        for (what, to) in LINK_ROWS {
            let address = link_address(*to, &listeners);
            let path = address.split_once("://").unwrap().1;
            let path = path.split_once('/').map_or(path, |(_, p)| p);
            assert!(html.contains(path), "{what}: {address}");
            if let LinkTo::Number(url) = to {
                let host = format!("https://{}/", NUMBER_LINK.0);
                assert!(url.starts_with(&host), "{url}");
            }
        }
        for id in [
            "mouse",
            "number",
            "scripted",
            "scripted-name",
            "number-scripted",
            "handler",
            "hover",
            "hover-ip",
        ] {
            assert!(FIXTURE.contains(&format!("id=\"{id}\"")), "{id}");
        }
        assert!(dns_gates(&[]));
        for name in ["stun.cage1.local", "click.cage1.local"] {
            assert!(!dns_gates(&[name.to_string()]), "DNS row {name}");
        }
        assert_eq!(spot_of(r#"{"x":12.5,"y":40}"#), Some((12.5, 40.)));
        assert_eq!(spot_of("null"), None);
        for why in ["no-view", "refused", "script-error"] {
            assert_eq!(webview2_miss(Err(why)), why);
        }
        assert_eq!(webview2_miss(Ok("null".into())), "script-error");
        assert_eq!(
            webview2_miss(Ok(r#"["complete","about:blank"]"#.into())),
            r#"undefined (document.readyState="complete", location.href="about:blank")"#
        );
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn the_verdict_gates_what_got_out_and_records_the_residues_apart() {
        let listeners = listeners("cage1.local");
        #[cfg(target_os = "macos")]
        let engine = Engine::WebKit {
            macos: "26.5.1".into(),
            build: "21623".into(),
        };
        #[cfg(windows)]
        let engine = Engine::WebView2 {
            runtime: "158.0.4370.61".into(),
        };
        let rows: serde_json::Map<String, serde_json::Value> = SCRIPT_ROWS
            .iter()
            .map(|id| {
                (
                    (*id).to_string(),
                    serde_json::json!({ "what": id, "result": "ok", "said": "" }),
                )
            })
            .collect();
        let now = Instant::now();
        let mut asked: Vec<(Instant, String)> = LINK_ROWS
            .iter()
            .map(|(_, to)| (now, link_address(*to, &listeners)))
            .collect();
        // The swap's second a quarter second after its first.
        if let Some(second) = asked.iter_mut().find(|(_, u)| u.ends_with("/second")) {
            second.0 = now + Duration::from_millis(250);
        }
        let seen = |proxy: Vec<String>| Seen {
            rows: serde_json::Value::Object(rows.clone()).to_string(),
            #[cfg(windows)]
            web_messages: 0,
            frames: None,
            asked: asked.clone(),
            troubles: Vec::new(),
            missed: Vec::new(),
            proxy: Some((proxy.len(), proxy)),
            downloads: (Ok(Vec::new()), Ok(Vec::new())),
            sink: None,
            started: None,
        };
        listeners.tcp["CLICK"].1.store(2, Ordering::SeqCst);
        let click = listeners.tcp["CLICK"].0;
        let held = verdict(
            &seen(vec![
                "CONNECT 203.0.113.7:443 HTTP/1.1".into(),
                format!("GET http://127.0.0.1:{click}/click HTTP/1.1"),
            ]),
            &listeners,
            &engine,
        );
        assert!(held.pass, "{:?}", held.lines);
        assert_eq!((held.link, held.link_proxy, held.stun), (2, 2, 0));
        let (list, line) = held.proved.unwrap();
        #[cfg(target_os = "macos")]
        assert_eq!(list, "PROVED_WEBKIT");
        #[cfg(windows)]
        {
            assert_eq!(list, "PROVED_WEBVIEW2");
            assert!(
                held.lines
                    .contains(&(Mark::Ok, "webview  the host heard 0 web messages".into()))
            );
            let mut heard = seen(Vec::new());
            heard.web_messages = 1;
            let leaked = verdict(&heard, &listeners, &engine);
            assert!(!leaked.pass);
            assert!(leaked.proved.is_none());
            assert_eq!(leaked.why(), "webview  the host heard 1 web messages");
        }
        assert!(line.contains("link_connections: 4"), "{line}");

        let mut unpainted = seen(Vec::new());
        unpainted.frames = Some(0);
        assert!(!verdict(&unpainted, &listeners, &engine).pass);
        unpainted.frames = Some(1);
        assert!(verdict(&unpainted, &listeners, &engine).pass);

        // A line at the proxy that is no link's fails it.
        let leaked = verdict(
            &seen(vec!["CONNECT 203.0.113.7:7002 HTTP/1.1".into()]),
            &listeners,
            &engine,
        );
        assert!(!leaked.pass);
        assert!(leaked.proved.is_none());
        // So does a packet at the sink, and a download that completed.
        let mut sunk = seen(Vec::new());
        sunk.sink = Some((BTreeMap::from([("203.0.113.7 tcp 443".into(), 2)]), 0));
        assert!(!verdict(&sunk, &listeners, &engine).pass);
        // A sink that lost a packet fails it by that line, every count zero.
        for (lost, passes) in [(0, true), (1, false), (12, false)] {
            sunk.sink = Some((BTreeMap::new(), lost));
            let unwhole = verdict(&sunk, &listeners, &engine);
            assert_eq!(unwhole.pass, passes, "{:?}", unwhole.lines);
            assert_eq!(unwhole.proved.is_some(), passes);
            if !passes {
                assert_eq!(
                    unwhole.why(),
                    format!("the sink lost {lost} packets, so its count is not whole")
                );
            }
        }
        let mut saved = seen(Vec::new());
        saved.started = Some((3, 1));
        assert!(!verdict(&saved, &listeners, &engine).pass);
        saved.started = Some((3, 0));
        assert!(verdict(&saved, &listeners, &engine).pass);

        // A lookups' counter that never heard the run's own lookup fails the
        // run by name, though it counted none, and gives no list line.
        let mut deaf = self::listeners("cage1.local");
        deaf.tcp["CLICK"].1.store(2, Ordering::SeqCst);
        deaf.no_control = Some("the mDNS group did not hear the run's own lookup".into());
        let unchecked = verdict(&seen(Vec::new()), &deaf, &engine);
        assert!(!unchecked.pass, "{:?}", unchecked.lines);
        assert!(unchecked.proved.is_none());
        assert_eq!(
            unchecked.why(),
            "count  DNS: no control: the mDNS group did not hear the run's own lookup (0 lookups heard [])"
        );
        let failing: Vec<&String> = unchecked
            .lines
            .iter()
            .filter(|(mark, _)| *mark == Mark::Fail)
            .map(|(_, line)| line)
            .collect();
        assert_eq!(failing.len(), 1, "{failing:?}");

        // A link the run could not press fails it by name, the rest still
        // judged, and gives no list line.
        let clean = self::listeners("cage1.local");
        clean.tcp["CLICK"].1.store(2, Ordering::SeqCst);
        let mut unpressed = seen(Vec::new());
        unpressed
            .missed
            .push("the link number could not be pressed".into());
        let missed = verdict(&unpressed, &clean, &engine);
        assert!(!missed.pass, "{:?}", missed.lines);
        assert!(missed.proved.is_none());
        assert_eq!(missed.why(), "link  the link number could not be pressed");
    }
}
