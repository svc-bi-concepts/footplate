//! The page cage's proof on Linux (design footplate-fpfs, section 3.5):
//! `footplate --page-proof [--keep <folder>] [<shot.png>]`, in any build.
//! `scripts/test-page-cage-linux.sh` starts it, naming where the page's last
//! frame goes; footplate starts it itself on a WPE build not proved
//! (`wpe::proof_here`), naming the folder a pass is kept in. One proof, two
//! ways to start it. Before any thread starts, the run takes a home and
//! folders of its own in a temporary directory and enters a namespace whose
//! every route ends at a counting sink (`netns.rs`), with a resolver of its
//! own on 127.0.0.1. It hears every counter's control, runs the layout
//! check (`scripts/page-layout.c`, compiled against the installed headers,
//! against `footplate --page-layout`), opens `wpe.rs`'s page view over the
//! fixture under `Cage::PAGE` with no window, reads the script rows with
//! `evaluate`, drives the links with posted pointer events, and says the
//! shared verdict. A pass with `--keep` is kept there (`wpe::keep`); any
//! end but a pass says why on its last line (`wpe::PROOF_WHY`).
//!
//! In a debug build alone, `FOOTPLATE_PAGE_CAGE_BREAK` takes belts off,
//! comma-separated, so that a
//! run shows what the proof sees without them: `proxy` (the dead proxy is
//! not set on the session), `route` (the sink is not the route), `drop`
//! (the sink's buffer is too small for a burst sent before it is read),
//! `download-policy` (the page is served with no `Content-Security-Policy`,
//! whose sandbox forbids downloads, and `decide-policy` hands a download's
//! address to WebKit as a download, which `download-started` still cancels)
//! and `download` (that, and `download-started` cancels nothing). Each
//! fails it; `download-policy`'s download rows hold, and `download`'s do
//! not.

use super::*;
use crate::netns::{self, Sink};
use crate::wpe::page::PageView;
#[cfg(debug_assertions)]
use crate::wpe::page::probe::Breaks;
use crate::wpe::page::probe::{self, Pointer};
use crate::wpe::{self, Event, Frame, Size};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;

/// The cage's headers with no `Content-Security-Policy`: where a download
/// break is asked, no sandbox stops a download before `download-started`.
#[cfg(debug_assertions)]
static HEADERS_UNSANDBOXED: std::sync::LazyLock<Vec<(&'static str, &'static str)>> =
    std::sync::LazyLock::new(|| {
        webview::SCRIPTED_HEADERS
            .iter()
            .filter(|(name, _)| !name.eq_ignore_ascii_case("content-security-policy"))
            .copied()
            .collect()
    });

/// The belts a debug build's run takes off.
#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Asked {
    breaks: Breaks,
    route_off: bool,
    drop: bool,
}

#[cfg(debug_assertions)]
fn asked(words: &str) -> Result<Asked, String> {
    let mut asked = Asked::default();
    for word in words.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        match word {
            "proxy" => asked.breaks.proxy_off = true,
            "download-policy" => asked.breaks.download_policy_off = true,
            "download" => {
                asked.breaks.download_policy_off = true;
                asked.breaks.download_kept = true;
            }
            "route" => asked.route_off = true,
            "drop" => asked.drop = true,
            other => return Err(format!("FOOTPLATE_PAGE_CAGE_BREAK: no such belt {other}")),
        }
    }
    Ok(asked)
}

/// What `--page-proof` was given: where a pass is kept, and where the
/// page's last frame goes, each where named.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ProofArgs {
    keep: Option<PathBuf>,
    shot: Option<PathBuf>,
}

fn proof_args(args: &[String]) -> Result<ProofArgs, String> {
    let mut given = ProofArgs::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--keep" => {
                let folder = args.next().ok_or("--keep names no folder")?;
                let folder = PathBuf::from(folder);
                if !folder.is_absolute() {
                    return Err(format!("--keep {}: not an absolute path", folder.display()));
                }
                given.keep = Some(folder);
            }
            flag if flag.starts_with("--") => return Err(format!("no such flag {flag}")),
            shot if given.shot.is_none() => given.shot = Some(PathBuf::from(shot)),
            more => return Err(format!("one shot only: {more}")),
        }
    }
    Ok(given)
}

/// `footplate --page-proof`: runs the proof, says its verdict, keeps a
/// pass where `--keep` names a folder, and answers the program's exit
/// status: 0 for a pass (kept, where asked), 1 otherwise, with why on the
/// last line. It must be called while the program has one thread.
pub fn run_from(args: &[String]) -> i32 {
    let why = |why: &str| {
        println!("{}{why}", wpe::PROOF_WHY);
        1
    };
    let given = match proof_args(args) {
        Ok(given) => given,
        Err(err) => return why(&format!("footplate --page-proof: {err}")),
    };
    // Before any view: only this process answers what the proof asks of
    // one.
    probe::set_proving();
    let ran = match run(given.shot.as_deref()) {
        Ok(ran) => ran,
        Err(err) => {
            println!("FAIL  {err}");
            return why(&err);
        }
    };
    ran.verdict.print();
    if !ran.verdict.pass {
        return why(&ran.verdict.why());
    }
    let Some(folder) = given.keep else {
        return 0;
    };
    let kept = wpe::Kept {
        build: ran.build,
        proof: wpe::proof_hash(),
        date: chrono::Local::now().format("%Y-%m-%d").to_string(),
        link_connections: ran.verdict.link as u32,
        link_proxy_connects: ran.verdict.link_proxy as u32,
        label: ran.label,
    };
    match wpe::keep(&folder, &kept) {
        Ok(()) => {
            println!(
                "kept  {}: {}",
                folder.join(wpe::KEPT_FILE).display(),
                wpe::kept_line(&kept)
            );
            0
        }
        Err(err) => why(&format!(
            "the pass could not be kept in {}: {err}",
            folder.join(wpe::KEPT_FILE).display()
        )),
    }
}

/// The run's own folders: a home with a Downloads folder that its
/// `user-dirs.dirs` names, the other XDG folders, and a temporary folder.
fn folders() -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt as _;
    let root = std::env::temp_dir().join(format!("footplate-cage-{:x}", random()));
    let made = |path: &Path| {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let home = root.join("home");
    let downloads = home.join("Downloads");
    let config = home.join(".config");
    for folder in [
        &downloads,
        &config,
        &home.join(".cache"),
        &home.join(".local/share"),
        &home.join(".local/state"),
        &root.join("runtime"),
        &root.join("tmp"),
        &root.join("net"),
    ] {
        made(folder)?;
    }
    // GLib names the Downloads folder by this file, not by the variable.
    std::fs::write(
        config.join("user-dirs.dirs"),
        "XDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\n",
    )
    .map_err(|e| format!("user-dirs.dirs: {e}"))?;
    let set: [(&str, std::ffi::OsString); 8] = [
        ("HOME", home.clone().into()),
        ("XDG_DOWNLOAD_DIR", downloads.into()),
        ("XDG_CONFIG_HOME", config.into()),
        ("XDG_CACHE_HOME", home.join(".cache").into()),
        ("XDG_DATA_HOME", home.join(".local/share").into()),
        ("XDG_STATE_HOME", home.join(".local/state").into()),
        ("XDG_RUNTIME_DIR", root.join("runtime").into()),
        ("TMPDIR", root.join("tmp").into()),
    ];
    for (name, value) in set {
        // SAFETY: the program has one thread yet: nothing reads the
        // environment while it changes.
        unsafe { std::env::set_var(name, value) };
    }
    Ok(root)
}

/// The packages a person reads of this system's build, from its package
/// manager; not matched.
fn packages() -> String {
    let arch = std::env::consts::ARCH;
    let os = wpe::here().map(|f| f.os.clone()).unwrap_or_default();
    let read = |program: &str, args: &[&str]| {
        std::process::Command::new(program)
            .args(args)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let packages = read(
        "pacman",
        &[
            "-Q",
            "wpewebkit",
            "libsoup3",
            "glib2",
            "bubblewrap",
            "xdg-dbus-proxy",
        ],
    )
    .or_else(|| {
        read(
            "dpkg-query",
            &[
                "-W",
                "-f",
                "${Package} ${Version}\\n",
                "libwpewebkit-2.0-1",
                "libsoup-3.0-0",
                "libglib2.0-0t64",
                "bubblewrap",
                "xdg-dbus-proxy",
            ],
        )
    })
    .unwrap_or_default();
    package_label(&os, arch, &packages)
}

/// `os arch: name version, …` from a package manager's lines of a name and
/// a version each.
fn package_label(os: &str, arch: &str, packages: &str) -> String {
    let listed: Vec<String> = packages
        .lines()
        .filter_map(|line| {
            let (name, version) = line.trim().split_once(' ')?;
            Some(format!("{name} {}", version.trim()))
        })
        .collect();
    let os = match os {
        "" => "linux",
        os => os,
    };
    match listed.is_empty() {
        true => format!("{os} {arch}: packages not read"),
        false => format!("{os} {arch}: {}", listed.join(", ")),
    }
}

/// The namespace's resolver: every query on 127.0.0.1:53, by UDP or TCP,
/// is counted and told no such name. The run's own lookup is counted apart.
fn resolve(listeners: &Listeners) -> Result<(), String> {
    let udp = UdpSocket::bind("127.0.0.1:53").map_err(|e| format!("the resolver: {e}"))?;
    let tcp = TcpListener::bind("127.0.0.1:53").map_err(|e| format!("the resolver: {e}"))?;
    let (kept, own) = (listeners.lookups.clone(), listeners.own_lookups.clone());
    let label = listeners.label.clone();
    let hear = move |message: &[u8]| {
        HEARD.fetch_add(1, Ordering::SeqCst);
        for name in query_names(message) {
            match name.starts_with("self-check.") && name.contains(&label) {
                true => {
                    own.fetch_add(1, Ordering::SeqCst);
                }
                // Any other name is the page's: under the run's label or
                // not, a lookup leaves the page.
                false => kept.lock().unwrap().push(name),
            }
        }
    };
    let heard = hear.clone();
    std::thread::spawn(move || {
        let mut buf = [0; 4096];
        while let Ok((n, from)) = udp.recv_from(&mut buf) {
            heard(&buf[..n]);
            if let Some(answer) = no_such_name(&buf[..n]) {
                let _ = udp.send_to(&answer, from);
            }
        }
    });
    std::thread::spawn(move || {
        for stream in tcp.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buf = [0; 4096];
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let n = stream.read(&mut buf).unwrap_or(0);
            // A TCP query is its length, then the message.
            match buf.get(2..n) {
                Some(message) => hear(message),
                None => hear(&[]),
            }
        }
    });
    Ok(())
}

/// The sink's control: a TCP attempt of the run's own to a documentation
/// address of each family, which the sink must count.
fn sink_check(sink: &Sink) -> Result<(), String> {
    let v6: Ipv6Addr = "2001:db8::1".parse().expect("an address");
    for to in [IpAddr::V4(netns::CONTROL), IpAddr::V6(v6)] {
        // Given up on well before TCP sends its first retry, a second
        // after: a socket closed while it waits sends nothing more.
        let attempt = std::thread::spawn(move || {
            let _ = TcpStream::connect_timeout(&SocketAddr::new(to, 9), Duration::from_millis(300));
        });
        let heard = wait_for(|| sink.counted().keys().any(|t| t.to == to && t.protocol == 6));
        let _ = attempt.join();
        heard.ok_or_else(|| {
            format!(
                "the sink did not count the run's own attempt to {to}: it is not the route, so a page's packet would go uncounted"
            )
        })?;
        println!("self-check  sink: counted the run's own attempt to {to}");
    }
    std::thread::sleep(Duration::from_millis(1500));
    sink.clear();
    Ok(())
}

/// A page view the run drives, and what it told, with when.
struct Driven {
    view: PageView,
    told: Vec<(Instant, Event)>,
    last: Option<Frame>,
    frames: usize,
}

impl Driven {
    /// Takes what the view tells for `wait`, answering each frame drawn.
    fn pump(&mut self, wait: Duration) {
        let until = Instant::now() + wait;
        loop {
            while let Ok(event) = self.view.events.try_recv() {
                match event {
                    Event::Frame(frame) => {
                        self.frames += 1;
                        self.last = Some(frame);
                        self.view.drawn();
                    }
                    event => self.told.push((Instant::now(), event)),
                }
            }
            if Instant::now() >= until {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn evaluate(&mut self, script: &str) -> Option<String> {
        let reply = self.view.evaluate(script);
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            match reply.try_recv() {
                Ok(text) => return text,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return None,
                Err(std::sync::mpsc::TryRecvError::Empty) => self.pump(Duration::from_millis(10)),
            }
        }
        None
    }

    fn spot(&mut self, id: &str) -> Option<(f64, f64)> {
        spot_of(&self.evaluate(&format!("cageSpot({id:?})"))?)
    }

    fn ask<T>(&mut self, reply: std::sync::mpsc::Receiver<T>) -> Option<T> {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if let Ok(answer) = reply.try_recv() {
                return Some(answer);
            }
            self.pump(Duration::from_millis(10));
        }
        None
    }
}

/// What a run came to: the verdict, and the build and packages it was of.
struct Ran {
    verdict: Verdict,
    build: String,
    label: String,
}

fn run(shot: Option<&Path>) -> Result<Ran, String> {
    #[cfg(debug_assertions)]
    let asked = asked(&std::env::var("FOOTPLATE_PAGE_CAGE_BREAK").unwrap_or_default())?;
    // Before any thread: the environment and the namespace both need the
    // program to have one.
    let root = folders()?;
    netns::enter(&root.join("net")).map_err(|why| format!("the namespace: {why}"))?;
    println!(
        "folders  {} (home, Downloads, XDG folders, temp)",
        root.display()
    );
    #[cfg(debug_assertions)]
    if asked != Asked::default() {
        println!("breaks  {asked:?}");
    }
    #[cfg(debug_assertions)]
    let (route, lossy) = (!asked.route_off, asked.drop);
    #[cfg(not(debug_assertions))]
    let (route, lossy) = (true, false);
    let sink = Sink::open(route, lossy).map_err(|why| format!("the sink: {why}"))?;
    let label = format!("cage{:x}", random());
    let names = format!("{label}.test");
    let listeners = listen(label, names).map_err(|why| format!("self-check: {why}"))?;
    resolve(&listeners)?;
    lookup_check(&listeners, "namespace's resolver").map_err(|why| format!("self-check: {why}"))?;
    sink_check(&sink).map_err(|why| format!("self-check: {why}"))?;

    let found = wpe::here().ok_or_else(|| wpe::found_line(None))?;
    let Some(build) = found
        .hash
        .clone()
        .filter(|_| found.platform && !found.sandbox_off)
    else {
        return Err(format!(
            "this system draws no page: {}",
            wpe::found_line(Some(found))
        ));
    };
    let label = packages();
    let engine = Engine::Wpe {
        found: wpe::found_line(Some(found)),
        build: build.clone(),
        label: label.clone(),
    };
    engine.say();
    let matched = layout_check(&root.join("tmp"))?;
    println!("layout  {matched} sizes and offsets match the installed headers");
    // The page check, as a run makes it: in a child, in this namespace.
    if let Some(fault) = wpe::check_failed() {
        return Err(format!("the page check failed: {}", fault.words()));
    }
    println!("self-check  the page check passed in a child");

    #[cfg(debug_assertions)]
    crate::wpe::page::probe::set_breaks(asked.breaks);
    let before = download_entries();
    let html = fill(FIXTURE, &listeners);
    let size = Size {
        width: 900,
        height: 760,
        scale: 1.,
    };
    #[cfg(debug_assertions)]
    let cage = match asked.breaks.download_policy_off {
        true => webview::Cage {
            headers: HEADERS_UNSANDBOXED.as_slice(),
            ..webview::Cage::PAGE
        },
        false => webview::Cage::PAGE,
    };
    #[cfg(not(debug_assertions))]
    let cage = webview::Cage::PAGE;
    let view = PageView::open(cage, html, size)?;
    let mut driven = Driven {
        view,
        told: Vec::new(),
        last: None,
        frames: 0,
    };
    let proxy = driven.view.proxy();
    let proxy = driven
        .ask(proxy)
        .flatten()
        .as_ref()
        .and_then(count_proxy)
        .ok_or("the dead proxy could not be counted")?;

    let mut ready = false;
    for _ in 0..100 {
        driven.pump(Duration::from_millis(200));
        if driven.evaluate("typeof cageRead").as_deref() == Some("function") {
            ready = true;
            break;
        }
    }
    if !ready {
        return Err(format!(
            "the page did not load ({} frames; it told {:?})",
            driven.frames, driven.told
        ));
    }
    driven.pump(Duration::from_millis(1500));
    for id in ["hover", "hover-ip"] {
        if let Some((x, y)) = driven.spot(id) {
            driven.view.pointer(Pointer::Hover, x, y);
            driven.pump(Duration::from_millis(600));
        }
    }
    for id in ["mouse", "number"] {
        let (x, y) = driven
            .spot(id)
            .ok_or(format!("the link {id} has no place on the page"))?;
        driven.view.pointer(Pointer::Click, x, y);
        driven.pump(Duration::from_millis(400));
    }
    driven.evaluate("cageLinks()");
    driven.pump(Duration::from_millis(1600) + SETTLE);
    let after = download_entries();
    let rows = driven.evaluate("cageRead()").unwrap_or_default();
    let downloads = driven.view.downloads();
    let downloads = driven.ask(downloads).unwrap_or_default();
    if let Some(shot) = shot {
        shoot(driven.last.as_ref(), shot);
    }
    let (packets, lost) = sink.finish().map_err(|why| format!("the sink: {why}"))?;
    let seen = Seen {
        rows,
        frames: Some(driven.frames),
        asked: driven
            .told
            .iter()
            .filter_map(|(at, e)| match e {
                Event::Asked(url) => Some((*at, url.clone())),
                _ => None,
            })
            .collect(),
        troubles: driven
            .told
            .iter()
            .filter_map(|(_, e)| match e {
                Event::Stopped | Event::Failed(_) => Some(format!("{e:?}")),
                _ => None,
            })
            .collect(),
        missed: Vec::new(),
        proxy: Some(proxied_now(&proxy)),
        downloads: (before, after),
        sink: Some((
            packets
                .iter()
                .map(|(target, n)| (target.to_string(), *n))
                .collect(),
            lost,
        )),
        started: Some((downloads.started, downloads.completed())),
    };
    let verdict = verdict(&seen, &listeners, &engine);
    drop(driven);
    // A pass leaves nothing behind; a failure leaves its folders to read.
    if verdict.pass {
        let _ = std::fs::remove_dir_all(&root);
    }
    Ok(Ran {
        verdict,
        build,
        label,
    })
}

/// The layout check (design section 3.2): `scripts/page-layout.c`,
/// compiled against the installed WPE headers in `work`, must print what
/// `footplate --page-layout` prints of footplate's copies, each run as a
/// child. Answers how many lines matched. No compiler or no headers ends
/// the proof with no pass: it never passes with the check skipped.
fn layout_check(work: &Path) -> Result<usize, String> {
    use std::process::{Command, Stdio};
    let output = |command: &mut Command| {
        command
            .stdin(Stdio::null())
            .output()
            .map_err(|err| err.to_string())
    };
    let flags = output(Command::new("pkg-config").args([
        "--cflags",
        "--libs",
        "wpe-platform-2.0",
    ]))
    .ok()
    .filter(|out| out.status.success())
    .ok_or(
        "the layout check needs WPE WebKit's headers (wpe-platform-2.0), and pkg-config found none",
    )?;
    let flags = String::from_utf8_lossy(&flags.stdout).into_owned();
    let source = work.join("page-layout.c");
    let program = work.join("page-layout");
    std::fs::write(&source, wpe::LAYOUT_CHECK)
        .map_err(|err| format!("{}: {err}", source.display()))?;
    let compiled = output(
        Command::new("cc")
            .arg(&source)
            .args(flags.split_whitespace())
            .arg("-o")
            .arg(&program),
    )
    .map_err(|err| format!("the layout check needs a C compiler (cc): {err}"))?;
    if !compiled.status.success() {
        let said = String::from_utf8_lossy(&compiled.stderr);
        let said: Vec<&str> = said.lines().rev().take(3).collect();
        return Err(format!(
            "the layout check did not compile against the installed headers: {}",
            said.into_iter().rev().collect::<Vec<_>>().join(" | ")
        ));
    }
    let headers = output(&mut Command::new(&program))
        .map_err(|err| format!("the layout check did not run: {err}"))?;
    let exe = std::env::current_exe().map_err(|err| format!("footplate's own path: {err}"))?;
    let ours = output(Command::new(exe).arg(wpe::PAGE_LAYOUT))
        .map_err(|err| format!("footplate {}: {err}", wpe::PAGE_LAYOUT))?;
    if !headers.status.success() || !ours.status.success() {
        return Err(format!(
            "the layout check failed: page-layout {}, footplate {} {}",
            headers.status,
            wpe::PAGE_LAYOUT,
            ours.status
        ));
    }
    layout_matches(
        &String::from_utf8_lossy(&headers.stdout),
        &String::from_utf8_lossy(&ours.stdout),
    )
}

/// Whether footplate's layout lines (`ours`) are the headers' (`headers`),
/// line for line: how many, or the first that differs. An empty side is no
/// match.
fn layout_matches(headers: &str, ours: &str) -> Result<usize, String> {
    let (headers, ours): (Vec<&str>, Vec<&str>) =
        (headers.lines().collect(), ours.lines().collect());
    if headers.is_empty() {
        return Err("the layout check printed nothing".into());
    }
    for at in 0..headers.len().max(ours.len()) {
        let (want, have) = (headers.get(at), ours.get(at));
        if want != have {
            return Err(format!(
                "footplate's copies of WPE's structs differ from the installed headers: the headers say {:?}, footplate {:?}",
                want.copied().unwrap_or("nothing"),
                have.copied().unwrap_or("nothing")
            ));
        }
    }
    Ok(headers.len())
}

/// The page's last frame as a PNG, at `shot`.
fn shoot(frame: Option<&Frame>, shot: &Path) {
    let Some(frame) = frame else {
        println!("shot  none: the page painted no frame");
        return;
    };
    let rgba: Vec<u8> = frame
        .bytes
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[b, g, r, a]| [*r, *g, *b, *a])
        .collect();
    let written =
        image::RgbaImage::from_raw(frame.width, frame.height, rgba).map(|image| image.save(shot));
    match written {
        Some(Ok(())) => println!(
            "shot  the page's last frame, {}x{}: {}",
            frame.width,
            frame.height,
            shot.display()
        ),
        Some(Err(err)) => println!("shot  none: {}: {err}", shot.display()),
        None => println!("shot  none: the frame's bytes do not fill it"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_takes_off_the_belts_it_names_and_no_other() {
        assert_eq!(asked(""), Ok(Asked::default()));
        let all = asked("proxy, download,route").unwrap();
        assert!(all.breaks.proxy_off && all.route_off && !all.drop);
        assert!(all.breaks.download_policy_off && all.breaks.download_kept);
        let policy = asked("download-policy").unwrap().breaks;
        assert!(policy.download_policy_off && !policy.download_kept);
        assert_eq!(
            asked("drop"),
            Ok(Asked {
                drop: true,
                ..Asked::default()
            })
        );
        assert!(asked("proxy,sandbox").is_err());
    }

    #[test]
    fn the_proof_takes_a_folder_to_keep_in_and_a_shot() {
        let args =
            |words: &[&str]| proof_args(&words.iter().map(|w| w.to_string()).collect::<Vec<_>>());
        assert_eq!(args(&[]), Ok(ProofArgs::default()));
        assert_eq!(
            args(&["/tmp/page-cage.png"]),
            Ok(ProofArgs {
                keep: None,
                shot: Some("/tmp/page-cage.png".into())
            })
        );
        assert_eq!(
            args(&["--keep", "/home/jo/.local/state/footplate", "shot.png"]),
            Ok(ProofArgs {
                keep: Some("/home/jo/.local/state/footplate".into()),
                shot: Some("shot.png".into())
            })
        );
        assert!(args(&["--keep"]).is_err());
        assert!(args(&["--keep", "relative/state"]).is_err());
        assert!(args(&["--break", "proxy"]).is_err());
        assert!(args(&["a.png", "b.png"]).is_err());
    }

    #[test]
    fn the_layout_check_passes_on_every_line_alike_and_on_nothing_less() {
        let headers = "GObject size 24\nWPEViewClass size 512\n";
        assert_eq!(layout_matches(headers, headers), Ok(2));
        for ours in [
            "GObject size 24\nWPEViewClass size 504\n",
            "GObject size 24\n",
            "GObject size 24\nWPEViewClass size 512\nmore 1\n",
            "",
        ] {
            assert!(layout_matches(headers, ours).is_err(), "{ours:?}");
        }
        // Nothing printed is no check passed.
        assert!(layout_matches("", "").is_err());
    }

    #[test]
    fn the_label_names_the_packages_as_their_manager_says() {
        assert_eq!(
            package_label(
                "arch",
                "x86_64",
                "wpewebkit 2.54.5-2\nlibsoup3 3.8.2-1\nglib2 2.90.2-1\nbubblewrap 0.13.1-1\nxdg-dbus-proxy 0.1.6-1\n"
            ),
            "arch x86_64: wpewebkit 2.54.5-2, libsoup3 3.8.2-1, glib2 2.90.2-1, bubblewrap 0.13.1-1, xdg-dbus-proxy 0.1.6-1"
        );
        assert_eq!(
            package_label("", "aarch64", ""),
            "linux aarch64: packages not read"
        );
    }
}
