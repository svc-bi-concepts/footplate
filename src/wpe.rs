//! What this Linux system has for drawing a kept page: WPE WebKit, from the
//! system's own package, loaded at run time (design footplate-fpfs, sections
//! 3.2, 3.5 and 3.6). footplate links and bundles nothing of it: it opens
//! `libWPEWebKit-2.0.so.1` with `dlopen` through libc, so a system without
//! WPE starts footplate as before, and reads WebKit's version, whether its
//! WPEPlatform interface is there, the system's `ID`, whether WebKit's
//! sandbox is turned off where footplate runs, and the build's hash.
//!
//! The hash names the build a Linux proof passed on (`PROVED_WPE`): a
//! SHA-256 over the files that carry the cage, each as the system resolves
//! it at run time. A file that cannot be read or found makes no hash, and a
//! build with none is drawn on nowhere. Nothing is drawn here: what the
//! Pages pane says of this is `window::pages`'s `linux_held`.
//!
//! It also draws: the page thread (`page`, section 3.3) has WPE paint a kept
//! page into memory under the page cage (section 3.5), through a display,
//! view and toplevel of footplate's own, and hands each frame out as bytes.
//! WebKit aborts the process it runs in when its sandbox cannot start, so a
//! run starts it only after `footplate --page-check` passed in a child
//! (`check_failed`, through `run_child`, which a later proof runs the same
//! way).
//!
//! The rules are plain functions, tested on any system; what calls the
//! system sits behind `cfg(target_os = "linux")`.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The library footplate opens, by the name its package installs.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const LIBRARY: &str = "libWPEWebKit-2.0.so.1";

/// What was read of the system's WPE WebKit, once a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// WebKit's version, as its library says it (`2.54.5`).
    pub version: String,
    /// Whether the library carries WPEPlatform, the interface footplate
    /// would draw through: Debian 13's 2.48 has the older libwpe alone.
    pub platform: bool,
    /// `ID` of `/etc/os-release` (`arch`, `debian`), empty where none.
    pub os: String,
    /// Whether `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` is set where
    /// footplate runs: WebKit would start its web process unsandboxed.
    pub sandbox_off: bool,
    /// Whether `WEBKIT_INSPECTOR_SERVER` or `WEBKIT_INSPECTOR_HTTP_SERVER`
    /// is set where footplate runs: WebKit would open a remote inspector
    /// on the address it names (the HTTP one was measured listening, L3 of
    /// footplate-fpfs), through which anyone reaching it drives the page.
    pub inspector: bool,
    /// The build's hash (`build_hash`), None where a file of it could not
    /// be found or read.
    pub hash: Option<String>,
}

/// A WPE build a Linux proof passed on (`scripts/test-page-cage-linux.sh`),
/// by the hash of its files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvedWpe {
    /// `build_hash` of the build's files.
    pub build: &'static str,
    /// What a person reads of it: the system and the package versions. Not
    /// matched, since a rebuild under the same versions changes the hash.
    pub label: &'static str,
    /// The bead whose note holds the proof's output.
    pub bead: &'static str,
    /// The connections a link's activation opened at the link rows' own
    /// listeners before the navigation was refused: the residue accepted on
    /// ask 41785, recorded, no gate.
    pub link_connections: u32,
    /// The same residue's lines at the dead proxy, counted apart.
    pub link_proxy_connects: u32,
}

/// The WPE builds the Linux proof passed on (scripts/test-page-cage-linux.sh,
/// its output on the bead's note). Nothing draws in the pane on one yet (L4
/// of footplate-fpfs): a match keeps the pane as before.
pub const PROVED_WPE: &[ProvedWpe] = &[
    ProvedWpe {
        build: "c17cfc7dc6662363cb8f626b3efd44b76128be2267ab108c715c74e20538efb7",
        label: "arch x86_64: wpewebkit 2.54.5-2, libsoup3 3.8.2-1, glib2 2.90.2-1, bubblewrap 0.13.1-1, xdg-dbus-proxy 0.1.9-1",
        bead: "footplate-tqr5",
        link_connections: 0,
        link_proxy_connects: 5,
    },
    ProvedWpe {
        build: "ab687958350fc72bd88fd225de2d8d156242da1f3d39d2e67f0ca7fa3d1a5a0f",
        label: "debian aarch64: bubblewrap 0.13.1-1, libglib2.0-0t64 2.90.2-1, libsoup-3.0-0 3.8.2-2, libwpewebkit-2.0-1 2.54.5-1, xdg-dbus-proxy 0.1.9-1",
        bead: "footplate-tqr5",
        link_connections: 0,
        link_proxy_connects: 5,
    },
];

/// Whether a page is drawn on the build of `hash`: an exact match against
/// the compiled list `proved`, or against a pass this machine's own proof
/// kept (`kept`) under the proof that runs now (`proof`, `proof_hash`). No
/// hash is no build, and matches nothing; a kept pass of another proof
/// matches nothing either, so a footplate whose proof changed proves again.
pub fn wpe_allowed(proved: &[ProvedWpe], kept: &[Kept], proof: &str, hash: Option<&str>) -> bool {
    hash.is_some_and(|hash| {
        !hash.is_empty()
            && (proved.iter().any(|p| p.build == hash)
                || kept
                    .iter()
                    .any(|k| k.build == hash && !proof.is_empty() && k.proof == proof))
    })
}

/// The fixture the Linux proof draws: part of what a kept pass was proved
/// by (`proof_hash`).
pub(crate) const PROOF_FIXTURE: &str = include_str!("fixtures/page-cage.html");

/// The proof's own code and the cage's: a change to a rule, a count, a belt
/// or what the layout check asks proves again, as a change to the fixture
/// does.
const PROOF_CODE: [&str; 5] = [
    include_str!("cage_proof.rs"),
    include_str!("cage_proof/linux.rs"),
    include_str!("netns.rs"),
    include_str!("wpe.rs"),
    include_str!("webview.rs"),
];

/// What a kept pass was proved by: a SHA-256 over the fixture, the proof's
/// code and the cage's and footplate's version, each hashed apart as
/// `build_hash` hashes files. A footplate with new rows or a new version
/// names another proof, and its kept passes of the old match nothing.
pub fn proof_hash_of(fixture: &str, code: &[&str], version: &str) -> String {
    let mut whole = Sha256::new();
    for part in [fixture].into_iter().chain(code.iter().copied()) {
        whole.update(Sha256::digest(part.as_bytes()));
    }
    whole.update(Sha256::digest(version.as_bytes()));
    hex(&whole.finalize())
}

/// This footplate's proof, by `proof_hash_of`, made once a run.
pub fn proof_hash() -> String {
    static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HASH.get_or_init(|| proof_hash_of(PROOF_FIXTURE, &PROOF_CODE, env!("CARGO_PKG_VERSION")))
        .clone()
}

/// A pass of the Linux proof that this machine ran itself and kept (the
/// file `KEPT_FILE`), beside the compiled `PROVED_WPE`: what a
/// `ProvedWpe` line keeps, with the proof it passed and the day, and no
/// bead. A cache, not a wall: a page cannot write it, having no file access
/// in the cage, but anything already running as the person could.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// `build_hash` of the build's files.
    pub build: String,
    /// `proof_hash` of the proof that passed.
    pub proof: String,
    /// The day it passed, `YYYY-MM-DD`, for a person to read.
    pub date: String,
    pub link_connections: u32,
    pub link_proxy_connects: u32,
    /// The system and the package versions, as the proof read them.
    pub label: String,
}

/// The kept passes' file, in footplate's folder of the person's state
/// (where the log is: `$XDG_STATE_HOME/footplate`, else
/// `~/.local/state/footplate`).
pub const KEPT_FILE: &str = "proved-wpe";

/// What a kept line starts with: the file's format, so that a later one is
/// not misread as this.
const KEPT_FORMAT: &str = "wpe1";

/// Whether `text` is a SHA-256 as `hex` writes one.
fn is_hash(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `text` is a day as `YYYY-MM-DD`.
fn is_day(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(at, c)| at == 4 || at == 7 || c.is_ascii_digit())
}

/// A kept pass as one line of the file, tab-separated, with no newline.
/// The label's tabs and line breaks, which a package manager does not
/// write, are spaces.
pub fn kept_line(kept: &Kept) -> String {
    let label: String = kept
        .label
        .chars()
        .map(|c| match c.is_control() {
            true => ' ',
            false => c,
        })
        .collect();
    format!(
        "{KEPT_FORMAT}\t{}\t{}\t{}\t{}\t{}\t{label}",
        kept.build, kept.proof, kept.date, kept.link_connections, kept.link_proxy_connects
    )
}

/// A line of the file as a kept pass: None for any line that does not
/// parse whole, which then never counts as a pass.
pub fn kept_parse(line: &str) -> Option<Kept> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [format, build, proof, date, link, proxy, label] = fields.as_slice() else {
        return None;
    };
    let digits = |text: &str| -> Option<u32> {
        (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()))
            .then(|| text.parse().ok())
            .flatten()
    };
    (*format == KEPT_FORMAT
        && is_hash(build)
        && is_hash(proof)
        && is_day(date)
        && !label.trim().is_empty()
        && !label.chars().any(char::is_control))
    .then_some(())?;
    Some(Kept {
        build: build.to_string(),
        proof: proof.to_string(),
        date: date.to_string(),
        link_connections: digits(link)?,
        link_proxy_connects: digits(proxy)?,
        label: label.to_string(),
    })
}

/// Every line of the file's `text` that parses, in its order.
pub fn kept_read(text: &str) -> Vec<Kept> {
    text.lines().filter_map(kept_parse).collect()
}

/// The passes kept in `folder`'s file; none where it cannot be read.
pub fn kept_in(folder: &Path) -> Vec<Kept> {
    std::fs::read_to_string(folder.join(KEPT_FILE))
        .map(|text| kept_read(&text))
        .unwrap_or_default()
}

/// Keeps `kept` in `folder`'s file, after a pass alone: the lines that
/// parse stay, but for one of the same build and proof, which this takes
/// the place of, and a line that does not parse goes. Written whole to a
/// file beside it and moved over it, so that a reader sees the file before
/// or after and never half of it.
pub fn keep(folder: &Path, kept: &Kept) -> std::io::Result<()> {
    use std::io::Write as _;
    std::fs::create_dir_all(folder)?;
    let mut lines: Vec<Kept> = kept_in(folder)
        .into_iter()
        .filter(|k| !(k.build == kept.build && k.proof == kept.proof))
        .collect();
    lines.push(kept.clone());
    let text: String = lines.iter().map(|k| kept_line(k) + "\n").collect();
    let beside = folder.join(format!(".{KEPT_FILE}.{}", std::process::id()));
    let written = (|| {
        // The person's alone, whatever the umask: whoever can write it can
        // grant a build a pass.
        let mut open = std::fs::OpenOptions::new();
        open.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        let mut file = open.open(&beside)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&beside, folder.join(KEPT_FILE))
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

/// What a person's state folder of footplate is, where the log and the
/// kept passes are: the log's folder.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn state_folder() -> Option<PathBuf> {
    crate::log::file().and_then(|file| file.parent().map(Path::to_path_buf))
}

/// What was read of what the proof needs on this system before it is
/// started: the kernel's switches for a user namespace, and its packet
/// sockets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProofRead {
    /// `/proc/sys/kernel/unprivileged_userns_clone`, where the kernel has
    /// it (Debian's and Arch's zen patch): `0` refuses a user namespace to
    /// anyone but root.
    pub userns_clone: Option<String>,
    /// `/proc/sys/user/max_user_namespaces`: `0` allows none.
    pub max_user_namespaces: Option<String>,
    /// `/proc/sys/kernel/apparmor_restrict_unprivileged_userns` (Ubuntu
    /// 24.04 and later): `1` gives a program with no profile of its own a
    /// user namespace with no capabilities in it, where no packet socket
    /// opens.
    pub apparmor_userns: Option<String>,
    /// Whether the kernel that runs has no packet sockets, on which the
    /// proof counts, until the computer restarts (`packet_gone`).
    pub restart: bool,
}

/// Whether the kernel that runs has lost its packet sockets to a system
/// update, from how a program with no rights of its own was answered when it
/// asked for one: the errno, None where it got one. `EPERM` is an ordinary
/// user's answer where the kernel has them, and asking loads their module
/// where its file is there. With the running kernel's modules gone
/// (`modules_gone`: the system keeps kernel modules and has none for it)
/// none loads until a restart. Anything else is left to the proof's own run,
/// which says its line. `cfg(unix)` as the errnos' names are libc's.
#[cfg(unix)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn packet_gone(errno: Option<i32>, modules_gone: bool) -> bool {
    modules_gone && errno == Some(libc::EAFNOSUPPORT)
}

/// Why the proof cannot run on this system, as read before it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    UsernsOff,
    AppArmorUserns,
    Restart,
}

/// What keeps the proof from running, from what was read: the kernel's
/// switches first, then its packet sockets. None where nothing read does;
/// the run may still fail.
pub fn proof_blocked(read: &ProofRead) -> Option<Blocked> {
    let is = |value: &Option<String>, want: &str| value.as_deref().map(str::trim) == Some(want);
    if is(&read.userns_clone, "0") || is(&read.max_user_namespaces, "0") {
        return Some(Blocked::UsernsOff);
    }
    if is(&read.apparmor_userns, "1") {
        return Some(Blocked::AppArmorUserns);
    }
    if read.restart {
        return Some(Blocked::Restart);
    }
    None
}

impl Blocked {
    /// Why, in the words that follow "footplate could not check this
    /// system's WebKit build (WPE 2.54.6): ".
    pub fn words(self) -> &'static str {
        match self {
            Blocked::UsernsOff => {
                "the kernel allows no user namespace (kernel.unprivileged_userns_clone or user.max_user_namespaces is 0)"
            }
            Blocked::AppArmorUserns => {
                "AppArmor gives footplate no user namespace it can use (kernel.apparmor_restrict_unprivileged_userns is 1)"
            }
            Blocked::Restart => "the computer needs a restart to finish a system update",
        }
    }
}

/// How a proof footplate ran on this system ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofEnd {
    /// It passed, and the pass is kept: read again, it lets the build draw.
    Passed,
    /// It could not run here, as read before it started.
    Blocked(Blocked),
    /// It ran and did not pass, or ended otherwise: why, in footplate's
    /// words.
    Failed(String),
}

/// What the proof says as its last word on a failure, so that the window
/// can say why: `why  <line>`.
pub const PROOF_WHY: &str = "why  ";

/// How a proof run as a child ended, from what became of it.
pub fn proof_ended(run: &ChildRun) -> ProofEnd {
    match not_passed(run, "the check") {
        None => ProofEnd::Passed,
        Some(why) => ProofEnd::Failed(why),
    }
}

/// Why `check`, run as a child, did not pass: None where it exited 0 in
/// time, else the last `PROOF_WHY` line it said, else how it ended.
fn not_passed(run: &ChildRun, check: &str) -> Option<String> {
    if run.passed() {
        return None;
    }
    if run.timed_out {
        return Some(format!("{check} ran past its deadline and was stopped"));
    }
    let said = run
        .tail
        .iter()
        .rev()
        .find_map(|line| line.strip_prefix(PROOF_WHY))
        .map(|why| why.trim().to_string())
        .filter(|why| !why.is_empty());
    Some(match (said, run.status, run.signal) {
        (Some(why), _, _) => why,
        (None, Some(status), _) => format!("{check} ended with exit status {status}"),
        (None, None, Some(signal)) => format!("{check} was ended by signal {signal}"),
        (None, None, None) => format!("{check} ended with no word"),
    })
}

/// What the layout check says as its last word where everything it asked
/// held: `layout  <how much>`.
pub(crate) const LAYOUT_HELD: &str = "layout  ";

/// How the layout check (`footplate --page-layout`, `page::layout`) ended as
/// a child: its last word where all it asked held, else why the proof does
/// not pass. Exit status 0 without that word is no pass: nothing was asked.
pub(crate) fn layout_ended(run: &ChildRun) -> Result<String, String> {
    if let Some(why) = not_passed(run, "the layout check") {
        return Err(why);
    }
    run.tail
        .iter()
        .rev()
        .find(|line| line.starts_with(LAYOUT_HELD))
        .cloned()
        .ok_or_else(|| "the layout check ended with nothing asked".into())
}

/// What `g_type_query` said of a type, written over a buffer longer than
/// footplate's copy of its struct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QueryRead {
    pub g_type: usize,
    pub name: String,
    pub class_size: usize,
    pub instance_size: usize,
    /// Whether the buffer past the copy was left as it was.
    pub rest_untouched: bool,
}

/// One of the structs footplate copies, as the library showed it or as
/// footplate has it: the layout check compares the two (`struct_held`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// A struct GObject says the size of, by whose it is and its name.
    Size(&'static str, usize),
    /// `GTypeInfo`: what came of a type registered with it, once one object
    /// of the type was made.
    Info {
        /// The `class_data` each run of `class_init` was given.
        class_inits: Vec<usize>,
        /// The object each run of `instance_init` was given.
        instance_inits: Vec<usize>,
        class_size: usize,
        instance_size: usize,
    },
    /// `GTypeQuery`.
    Query(QueryRead),
    /// `GError`, as GLib wrote one.
    Error {
        domain: u32,
        code: i32,
        message: String,
    },
}

impl Layout {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Layout::Size(name, _) => name,
            Layout::Info { .. } => "GLib's GTypeInfo",
            Layout::Query(_) => "GLib's GTypeQuery",
            Layout::Error { .. } => "GLib's GError",
        }
    }
}

/// Whether a struct is as footplate's copy has it (`have`), from what was
/// read of the library: the layout check's failing line where it is not.
pub(crate) fn struct_held(read: &Layout, have: &Layout) -> Result<(), String> {
    match read == have {
        true => Ok(()),
        false => Err(format!(
            "{} is laid out otherwise than footplate's copy",
            have.name()
        )),
    }
}

/// An argument a slot must be reached with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arg {
    Pointer(usize),
    /// A C `int`: what the register holds above its 32 bits is undefined.
    Int(i32),
}

/// A slot a recorder was called in: its place in the class struct, in
/// bytes, and the words it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Call {
    pub at: usize,
    pub words: [usize; 5],
}

/// Every slot footplate fills in a class of WPE's, with the public function
/// of WPE's that calls it: what the layout check asks (`page::layout`), and
/// all of it, which a test reads this file for.
pub(crate) const SLOTS: [(&str, &std::ffi::CStr); 11] = [
    ("WPEDisplayClass.connect", c"wpe_display_connect"),
    ("WPEDisplayClass.create_view", c"wpe_view_new"),
    ("WPEDisplayClass.get_keymap", c"wpe_display_get_keymap"),
    (
        "WPEDisplayClass.get_clipboard",
        c"wpe_display_get_clipboard",
    ),
    (
        "WPEDisplayClass.create_input_method_context",
        c"wpe_input_method_context_new",
    ),
    ("WPEViewClass.render_buffer", c"wpe_view_render_buffer"),
    (
        "WPEViewClass.set_cursor_from_name",
        c"wpe_view_set_cursor_from_name",
    ),
    (
        "WPEInputMethodContextClass.get_preedit_string",
        c"wpe_input_method_context_get_preedit_string",
    ),
    (
        "WPEInputMethodContextClass.focus_out",
        c"wpe_input_method_context_focus_out",
    ),
    (
        "WPEInputMethodContextClass.set_cursor_area",
        c"wpe_input_method_context_set_cursor_area",
    ),
    (
        "WPEInputMethodContextClass.reset",
        c"wpe_input_method_context_reset",
    ),
];

/// Whether the function that calls `slot` reached the place footplate's copy
/// has it at, once and with `args`, from every call the recorders noted: the
/// layout check's failing line where it did not.
pub(crate) fn slot_held(slot: &str, at: usize, args: &[Arg], calls: &[Call]) -> Result<(), String> {
    let given = |call: &Call| {
        args.iter().zip(call.words).all(|(arg, word)| match *arg {
            Arg::Pointer(pointer) => word == pointer,
            Arg::Int(int) => word as i32 == int,
        })
    };
    match calls {
        [call] if call.at == at && given(call) => Ok(()),
        _ => {
            let library = match slot.starts_with("WPE") {
                true => "WPE",
                false => "GLib",
            };
            Err(format!(
                "this {library} calls {slot} otherwise than footplate's copy has it"
            ))
        }
    }
}

/// The line the Linux proof prints for `PROVED_WPE` once it passed, ready
/// to paste.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn proved_wpe_line(
    build: &str,
    label: &str,
    bead: &str,
    link_connections: usize,
    link_proxy_connects: usize,
) -> String {
    format!(
        "    ProvedWpe {{ build: {build:?}, label: {label:?}, bead: {bead:?}, link_connections: {link_connections}, link_proxy_connects: {link_proxy_connects} }},"
    )
}

/// The SHA-256 of the files at `paths`, in their order: each file's own
/// SHA-256, then one over those, so that no file's bytes can stand in for
/// another's edge. The paths themselves are not in it, so the same files
/// installed elsewhere name the same build. A file that cannot be read or
/// found makes none.
pub(crate) fn build_hash(paths: &[PathBuf]) -> Option<String> {
    let mut whole = Sha256::new();
    for path in paths {
        let bytes = std::fs::read(path).ok()?;
        whole.update(Sha256::digest(&bytes));
    }
    Some(hex(&whole.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The files the hash is over, in its order, from where the loader found
/// WebKit, libsoup and libgio, the folder WebKit starts its processes from
/// (`built_folder`; where it names none, `wpe-webkit-2.0` beside the
/// library) and the paths it was built with for `bwrap` and
/// `xdg-dbus-proxy`. The injected bundle is beside the library either way.
pub(crate) fn hashed_paths(
    webkit: &Path,
    processes: Option<&Path>,
    soup: &Path,
    gio: &Path,
    bwrap: &Path,
    dbus_proxy: &Path,
) -> Vec<PathBuf> {
    let beside = webkit
        .parent()
        .unwrap_or(Path::new("/"))
        .join("wpe-webkit-2.0");
    let processes = processes.unwrap_or(&beside);
    vec![
        webkit.to_path_buf(),
        processes.join("WPEWebProcess"),
        processes.join("WPENetworkProcess"),
        processes.join("WPEGPUProcess"),
        beside.join("injected-bundle/libWPEInjectedBundle.so"),
        soup.to_path_buf(),
        gio.to_path_buf(),
        bwrap.to_path_buf(),
        dbus_proxy.to_path_buf(),
    ]
}

/// The file `/proc/self/maps` (as `maps`) has mapped at `address`: where
/// the loader found the library a symbol came from.
pub(crate) fn mapped_path(maps: &str, address: usize) -> Option<PathBuf> {
    maps.lines().find_map(|line| {
        let mut fields = line.splitn(6, ' ');
        let range = fields.next()?;
        let (start, end) = range.split_once('-')?;
        let start = usize::from_str_radix(start, 16).ok()?;
        let end = usize::from_str_radix(end, 16).ok()?;
        if !(start..end).contains(&address) {
            return None;
        }
        // perms, offset, device, inode, then the path after the padding.
        let path = fields.nth(4)?.trim_start();
        path.starts_with('/').then(|| PathBuf::from(path))
    })
}

/// The absolute paths the library's bytes hold as strings of their own,
/// which is how a path it was built with stands in them.
fn built_strings(library: &[u8]) -> impl Iterator<Item = &str> {
    library
        .split(|byte| *byte == 0)
        .filter(|text| text.starts_with(b"/") && text.iter().all(u8::is_ascii_graphic))
        .filter_map(|text| std::str::from_utf8(text).ok())
}

/// The absolute path ending in `/<program>` that the library's bytes hold
/// as a string of their own, which is where WebKit was built to start it
/// (`BWRAP_EXECUTABLE`, `DBUS_PROXY_EXECUTABLE`); `/usr/bin/<program>`
/// where they hold none.
pub(crate) fn built_path(library: &[u8], program: &str) -> PathBuf {
    let tail = format!("/{program}");
    built_strings(library)
        .find(|text| text.ends_with(&tail))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/bin").join(program))
}

/// The folder WebKit was built to start its processes from: the first
/// absolute path the library's bytes hold as a string of their own that
/// `holds` says has them, None where it says so of none. Arch and Debian
/// keep them beside the library, openSUSE in `/usr/libexec`.
pub(crate) fn built_folder(library: &[u8], holds: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    built_strings(library)
        .map(PathBuf::from)
        .find(|folder| holds(folder))
}

/// `ID` of an os-release file's text, unquoted; empty where it has none.
pub(crate) fn os_id(os_release: &str) -> String {
    os_release
        .lines()
        .find_map(|line| line.strip_prefix("ID="))
        .map(|id| {
            id.trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .to_string()
        })
        .unwrap_or_default()
}

/// Whether WebKit's sandbox is off by the variable's value: set at all,
/// whatever to, counts, since footplate does not guess what WebKit reads
/// into it.
pub(crate) fn sandbox_off(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some()
}

/// The variables that turn on WebKit's remote inspector.
pub(crate) const INSPECTOR_VARIABLES: [&str; 2] =
    ["WEBKIT_INSPECTOR_SERVER", "WEBKIT_INSPECTOR_HTTP_SERVER"];

/// Whether WebKit's remote inspector is on by the variables' values (in
/// `INSPECTOR_VARIABLES`' order): either set at all, whatever to, counts,
/// as for the sandbox's.
pub(crate) fn inspector_on(values: [Option<&std::ffi::OsStr>; 2]) -> bool {
    values.iter().any(Option::is_some)
}

/// `inspector_on` where footplate runs.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn inspector_here() -> bool {
    let [server, http] = INSPECTOR_VARIABLES.map(std::env::var_os);
    inspector_on([server.as_deref(), http.as_deref()])
}

/// The line the log keeps of what was read, for a person to check.
pub(crate) fn found_line(found: Option<&Found>) -> String {
    match found {
        None => format!("no WPE WebKit ({LIBRARY} did not open)"),
        Some(found) => format!(
            "WPE WebKit {}, WPEPlatform {}, os {}, sandbox {}, inspector {}, build {}",
            found.version,
            match found.platform {
                true => "yes",
                false => "no",
            },
            match found.os.as_str() {
                "" => "unknown",
                os => os,
            },
            match found.sandbox_off {
                true => "off",
                false => "on",
            },
            match found.inspector {
                true => "on",
                false => "off",
            },
            found.hash.as_deref().unwrap_or("not hashed"),
        ),
    }
}

/// A page view's size: the pane's bounds in logical pixels and the window's
/// scale, which WebKit multiplies into the frame's device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

/// One frame of a page: its device pixels, four bytes each in B, G, R, A
/// order (WPE's ARGB8888 in memory, gpui's order), row after row with no
/// gap.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Frame {}x{}", self.width, self.height)
    }
}

/// What a page view tells its pane, from the page thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A frame was painted. The next is painted once the pane says this one
    /// was drawn (`PageView::drawn`).
    Frame(Frame),
    /// The page asked to open this address, and the navigation was
    /// ignored: the pane may offer it to the person outside the page.
    Asked(String),
    /// The pointer's shape over the page, by its CSS name.
    Cursor(String),
    /// The page copied this text while a copy key the person pressed was
    /// being handled (`CopyWatch`): the window puts it on the system's
    /// clipboard. Nothing else the page copies is told.
    Copied(String),
    /// Where the page's caret stands, in the page's logical pixels: the
    /// input method's candidates stand by it.
    Caret {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    /// WebKit ended the page's process (a page that ran away, a crash).
    Stopped,
    /// The cage could not be set up, so nothing was loaded.
    Failed(String),
}

/// What the pane tells a page view, to the page thread.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    /// The pane's new size or scale.
    Size(Size),
    /// The last frame was drawn: WebKit may paint the next.
    Drawn,
    /// The page is in view, or not (another sheet stands, the window is
    /// hidden): WebKit renders nothing for a page out of view.
    Shown(bool),
    /// What the person did in the page (section 3.4's rows marked "In").
    Input(Input),
    /// The window is dark, or light: pages that ask for the reader's
    /// colour scheme are told this one.
    Dark(bool),
}

/// Input passed into a page, in the page's own logical pixels and WPE's
/// terms: its modifiers are `WPEModifiers` bits (`MODIFIER_*`), its buttons
/// `WPE_BUTTON_*`, its keys XKB keysyms (`keysym`).
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// The pointer moved to `(x, y)`.
    Move { x: f64, y: f64, modifiers: u32 },
    /// A button went down (`down`) or up at `(x, y)`. The press count is the
    /// page thread's, from WPE's own rule (`wpe_view_compute_press_count`).
    Button {
        down: bool,
        button: u32,
        x: f64,
        y: f64,
        modifiers: u32,
    },
    /// The wheel at `(x, y)`: in pixels where `precise`, else in a wheel's
    /// notches, each positive towards the page's top and left, as WPE has it.
    Scroll {
        dx: f64,
        dy: f64,
        precise: bool,
        x: f64,
        y: f64,
        modifiers: u32,
    },
    /// A key went down (`down`) or up. gpui gives no hardware keycode, so
    /// the page sees none (`event.code` is empty).
    Key {
        down: bool,
        keysym: u32,
        modifiers: u32,
    },
    /// Text an input method or a compose sequence committed with no key of
    /// its own, handed to the page's input method context.
    Text(String),
    /// An input method's text in progress, shown in the page's field
    /// until it is committed or let go (empty).
    Preedit(Preedit),
    /// The system clipboard's text, or none, put in the page's own
    /// clipboard just before a paste key goes to it (`ClipKey::Paste`).
    Clipboard(Option<String>),
    /// The page took the keys (true) or lost them.
    Focus(bool),
}

/// An input method's text in progress as WPE's input method context hands
/// it to WebKit: its offsets in characters (code points), as WPE's own
/// contexts count them; the underlines over the part the input method
/// marks (none underlines it all, as WebKit draws it); the cursor's place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    pub underlines: Vec<(u32, u32)>,
    pub cursor: u32,
}

/// The signals the input method context emits, in order, as its text in
/// progress goes from `before` (some text stood) to `after`: started as it
/// begins, changed for each change, finished as it is let go of, as WebKit
/// reads them (`InputMethodFilter`).
pub fn preedit_signals(before: bool, after: bool) -> &'static [&'static std::ffi::CStr] {
    match (before, after) {
        (false, false) => &[],
        (false, true) => &[c"preedit-started", c"preedit-changed"],
        (true, true) => &[c"preedit-changed"],
        (true, false) => &[c"preedit-changed", c"preedit-finished"],
    }
}

/// What a key does with the clipboard, in WebKit's own table for WPE
/// (`WebEditorClientWPE.cpp`): a cut writes it as a copy does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKey {
    Copy,
    Paste,
}

/// The clipboard's part in a key, by its keysym and its `MODIFIER_*`:
/// `ctrl+c`, `ctrl+Insert`, `ctrl+x` and `shift+Delete` copy (or cut),
/// `ctrl+v`, `ctrl+shift+v` and `shift+Insert` paste, a letter in either
/// case; anything else, or another modifier held, does neither.
pub fn clip_key(keysym: u32, modifiers: u32) -> Option<ClipKey> {
    const C: u32 = 0x63;
    const V: u32 = 0x76;
    const X: u32 = 0x78;
    const INSERT: u32 = 0xff63;
    const DELETE: u32 = 0xffff;
    const CTRL: u32 = MODIFIER_CONTROL;
    const SHIFT: u32 = MODIFIER_SHIFT;
    const CTRL_SHIFT: u32 = MODIFIER_CONTROL | MODIFIER_SHIFT;
    let held = modifiers & (MODIFIER_CONTROL | MODIFIER_SHIFT | MODIFIER_ALT | MODIFIER_META);
    let key = match keysym {
        upper @ 0x41..=0x5a => upper + 0x20,
        key => key,
    };
    match (key, held) {
        (C | X | INSERT, CTRL) | (DELETE, SHIFT) => Some(ClipKey::Copy),
        (V, CTRL | CTRL_SHIFT) | (INSERT, SHIFT) => Some(ClipKey::Paste),
        _ => None,
    }
}

/// How long after a copy key went to the page its copy still reaches the
/// system's clipboard. WebKit says nothing when a key has been handled, so
/// "while it was handled" is this bound: long enough for a busy page to
/// answer its key, short enough that a script's later copy is not taken
/// for the person's.
pub const COPY_HOLD: Duration = Duration::from_secs(1);

/// The copy rule (design footplate-fpfs, 3.4): a change of the page's
/// clipboard goes to the system's only where its change count moved while
/// a copy key footplate forwarded was being handled. A script's own copy
/// at any other time (`execCommand('copy')` from a timer) reaches nothing.
#[derive(Debug, Default)]
pub struct CopyWatch {
    armed: Option<Armed>,
}

/// A copy key forwarded: to which view, at which change count, when.
#[derive(Debug)]
struct Armed {
    view: u64,
    count: i64,
    at: std::time::Instant,
}

impl CopyWatch {
    /// A key went down in `view`, forwarded to it while the clipboard's
    /// change count was `count`: a copy key arms the watch, any other key
    /// ends what the one before it armed.
    pub fn key_down(
        &mut self,
        view: u64,
        keysym: u32,
        modifiers: u32,
        count: i64,
        now: std::time::Instant,
    ) {
        self.armed = (clip_key(keysym, modifiers) == Some(ClipKey::Copy)).then_some(Armed {
            view,
            count,
            at: now,
        });
    }

    /// footplate fills the page's clipboard itself (a paste): that change
    /// is the system's own text, and nothing armed before it carries it.
    pub fn disarm(&mut self) {
        self.armed = None;
    }

    /// The clipboard changed to `count`, holding text (`text`) or not: the
    /// view whose copy key this answers, where it does. The first change
    /// with text is carried and ends the watch; one with none (a copy that
    /// clears before it writes) leaves it armed; a change after the hold
    /// ends it, carrying nothing.
    pub fn changed(&mut self, count: i64, text: bool, now: std::time::Instant) -> Option<u64> {
        let armed = self.armed.take()?;
        if count <= armed.count || now.saturating_duration_since(armed.at) > COPY_HOLD {
            return None;
        }
        if !text {
            self.armed = Some(armed);
            return None;
        }
        Some(armed.view)
    }
}

// WPEEvent.h's modifiers and buttons.
pub const MODIFIER_CONTROL: u32 = 1 << 0;
pub const MODIFIER_SHIFT: u32 = 1 << 1;
pub const MODIFIER_ALT: u32 = 1 << 2;
pub const MODIFIER_META: u32 = 1 << 3;
pub const MODIFIER_BUTTON1: u32 = 1 << 8;
pub const MODIFIER_BUTTON2: u32 = 1 << 9;
pub const MODIFIER_BUTTON3: u32 = 1 << 10;
pub const BUTTON_PRIMARY: u32 = 1;
pub const BUTTON_MIDDLE: u32 = 2;
pub const BUTTON_SECONDARY: u32 = 3;

/// The pointer modifier a button holds down while it is pressed.
pub fn button_modifier(button: u32) -> u32 {
    match button {
        BUTTON_PRIMARY => MODIFIER_BUTTON1,
        BUTTON_MIDDLE => MODIFIER_BUTTON2,
        BUTTON_SECONDARY => MODIFIER_BUTTON3,
        _ => 0,
    }
}

/// The XKB keysyms of the keys gpui names (its `Keystroke::key`), by that
/// name: the keys that type no character, and space.
const NAMED_KEYS: &[(&str, u32)] = &[
    ("space", 0x0020),
    ("backspace", 0xff08),
    ("tab", 0xff09),
    ("enter", 0xff0d),
    ("escape", 0xff1b),
    ("home", 0xff50),
    ("left", 0xff51),
    ("up", 0xff52),
    ("right", 0xff53),
    ("down", 0xff54),
    ("pageup", 0xff55),
    ("pagedown", 0xff56),
    ("end", 0xff57),
    ("insert", 0xff63),
    ("menu", 0xff67),
    ("delete", 0xffff),
    ("shift", 0xffe1),
    ("control", 0xffe3),
    ("capslock", 0xffe5),
    ("alt", 0xffe9),
    ("platform", 0xffeb),
];

/// The keysym of a key gpui pressed, by its name (`key`) and the character
/// it types (`key_char`): a named key by the table, F1 to F24 by number, a
/// key that types one character by that character (Latin-1 is its own
/// keysym, the rest of Unicode is `0x01000000` over its code point, as XKB
/// has it), else the key's own name where that is one character (`a` with
/// ctrl types nothing). None for a key the table does not know.
pub fn keysym(key: &str, key_char: Option<&str>) -> Option<u32> {
    if let Some((_, sym)) = NAMED_KEYS.iter().find(|(name, _)| *name == key) {
        return Some(*sym);
    }
    if let Some(n) = key.strip_prefix('f').and_then(|n| n.parse::<u32>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0xffbe + n - 1);
    }
    let one = |text: &str| {
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Some(c),
            _ => None,
        }
    };
    let c = key_char.and_then(one).or_else(|| one(key))?;
    match c as u32 {
        code @ (0x20..=0x7e | 0xa0..=0xff) => Some(code),
        _ if c.is_control() => None,
        code => Some(0x0100_0000 + code),
    }
}

/// How far a gpui wheel scrolls the page, as WPE's scroll event takes it:
/// pixels as pixels, made precise, divided by the 2.5 WebKit multiplies a
/// precise mouse delta by, so the page moves as far as footplate's own
/// panes; lines as notches, gpui counting three lines a notch on Linux
/// (`SCROLL_LINES`). Both are positive towards the top and left in each.
pub fn scroll(pixels: bool, dx: f64, dy: f64) -> (f64, f64, bool) {
    const PRECISE_MULTIPLIER: f64 = 2.5;
    const SCROLL_LINES: f64 = 3.;
    match pixels {
        true => (dx / PRECISE_MULTIPLIER, dy / PRECISE_MULTIPLIER, true),
        false => (dx / SCROLL_LINES, dy / SCROLL_LINES, false),
    }
}

/// A frame's bytes from WPE's shared memory, whose rows are `stride` bytes
/// apart, packed into rows of `width` pixels: the one copy a frame takes on
/// the page thread. None where the memory is shorter than the frame says.
pub(crate) fn packed(memory: &[u8], stride: usize, width: usize, height: usize) -> Option<Vec<u8>> {
    let row = width.checked_mul(4)?;
    if stride < row {
        return None;
    }
    if height > 0 && memory.len() < stride.checked_mul(height - 1)?.checked_add(row)? {
        return None;
    }
    let mut bytes = Vec::with_capacity(row * height);
    for y in 0..height {
        bytes.extend_from_slice(&memory[y * stride..y * stride + row]);
    }
    Some(bytes)
}

/// What `decide-policy` asks about: a navigation of the page, a new window,
/// or a response, which is the page's own document or a part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Policy {
    Navigation,
    NewWindow,
    Response { main_resource: bool },
}

/// What becomes of a policy decision: used, or ignored and, where the cage
/// says so, the address handed to the pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Use,
    Ignore,
    Ask(String),
}

/// Belts 6, 7 and 9 of the design's section 3.5, by the cage's navigation
/// rule (`webview::navigation`, as the Mac's delegate has it): the first load
/// of the page is used and marks the page loaded; every other navigation and
/// every new window is ignored, and an address the rule asks about is
/// handed on; a response is used only for the page's own document, so no
/// part of it becomes a download.
pub(crate) fn decide(
    cage: &crate::webview::Cage,
    policy: Policy,
    url: &str,
    loaded: &mut bool,
) -> Decision {
    use crate::webview::Navigation;
    match policy {
        Policy::Response { main_resource } => match main_resource {
            true => Decision::Use,
            false => Decision::Ignore,
        },
        Policy::Navigation | Policy::NewWindow => {
            let first_load = policy == Policy::Navigation && !*loaded;
            match (cage.navigation)(url, first_load) {
                Navigation::Load if first_load => {
                    *loaded = true;
                    Decision::Use
                }
                Navigation::Load | Navigation::Refuse => Decision::Ignore,
                Navigation::Ask => Decision::Ask(url.to_string()),
            }
        }
    }
}

/// The dead proxy's address: a loopback port footplate bound and never
/// answers, through which WebKit sends every request it makes off the
/// scheme.
pub(crate) fn proxy_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// Where WebKit's content filter store compiles `PAGE_RULES` (belt 4): in
/// footplate's runtime folder (`$XDG_RUNTIME_DIR/footplate`), which only
/// its user reaches and the system empties at logout; under footplate's
/// cache folder where the system names no runtime folder. A relative path
/// is none, as for the settings.
pub(crate) fn rules_folder(
    runtime: Option<std::ffi::OsString>,
    cache: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let absolute =
        |dir: Option<std::ffi::OsString>| dir.map(PathBuf::from).filter(|dir| dir.is_absolute());
    absolute(runtime)
        .or_else(|| absolute(cache))
        .or_else(|| absolute(home).map(|home| home.join(".cache")))
        .map(|dir| dir.join("footplate").join("content-rules"))
}

/// How long the page check may take before it counts as failed: WebKit
/// starts two processes and paints one frame of an empty page, which takes a
/// fraction of a second on a laptop and a few under emulation.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) const CHECK_DEADLINE: Duration = Duration::from_secs(30);

/// The flag that runs the page check in place of the window.
pub const PAGE_CHECK: &str = "--page-check";

/// How many of a child's last lines are kept to say what became of it.
const TAIL_LINES: usize = 20;

/// What became of a child footplate run for a check: its exit status, the
/// signal that ended it, whether its deadline ran out first, and its last
/// lines of output (standard output and error, as they came).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildRun {
    /// The exit status; None where a signal ended it or it was stopped.
    pub status: Option<i32>,
    /// The signal that ended it (WebKit's abort is 6).
    pub signal: Option<i32>,
    /// Whether it was stopped at its deadline.
    pub timed_out: bool,
    /// Its last lines, oldest first.
    pub tail: Vec<String>,
}

impl ChildRun {
    /// Whether the check passed: it exited 0 in time.
    pub fn passed(&self) -> bool {
        self.status == Some(0) && !self.timed_out
    }

    /// The log's line for it, for a person to check.
    pub fn line(&self, what: &str) -> String {
        let end = match (self.timed_out, self.status, self.signal) {
            (true, _, _) => "ran past its deadline and was stopped".to_string(),
            (false, Some(0), _) => "passed".to_string(),
            (false, Some(status), _) => format!("failed, exit status {status}"),
            (false, None, Some(signal)) => format!("failed, ended by signal {signal}"),
            (false, None, None) => "failed".to_string(),
        };
        match (self.passed(), self.tail.is_empty()) {
            (true, _) | (false, true) => format!("{what} {end}"),
            (false, false) => format!("{what} {end}; it said: {}", self.tail.join(" | ")),
        }
    }
}

/// The last `n` lines of `lines`, oldest first.
pub(crate) fn tail(lines: &[String], n: usize) -> Vec<String> {
    lines[lines.len().saturating_sub(n)..].to_vec()
}

/// Keeps only the last `n` lines while a child is still writing. A sandbox
/// check can emit diagnostics until its deadline, so its output must not
/// grow with the length of the run.
fn keep_tail(lines: &mut std::collections::VecDeque<String>, line: String, n: usize) {
    if n == 0 {
        return;
    }
    while lines.len() >= n {
        lines.pop_front();
    }
    lines.push_back(line);
}

/// Runs `program` with `args` as a child in a process group of its own and
/// waits for it until `deadline`, then stops the group: a check footplate
/// runs apart from itself, since what it tries may abort the process it
/// runs in. The page check is one (`check_failed`); a proof run on this
/// machine is another. Its output is read on threads of their own, so a
/// child that writes much never blocks, and what WebKit's own processes
/// hold open of its pipes after it ended is not waited for.
#[cfg(unix)]
pub fn run_child(program: &Path, args: &[&str], deadline: Duration) -> std::io::Result<ChildRun> {
    use std::io::BufRead as _;
    use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()?;
    let output = std::sync::Arc::new(std::sync::Mutex::new(
        std::collections::VecDeque::<String>::with_capacity(TAIL_LINES),
    ));
    let (finished, readers) = std::sync::mpsc::channel::<()>();
    for out in [
        child
            .stdout
            .take()
            .map(|out| Box::new(out) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|out| Box::new(out) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let output = output.clone();
        let finished = finished.clone();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                match output.lock() {
                    Ok(mut output) => keep_tail(&mut output, line, TAIL_LINES),
                    Err(_) => break,
                }
            }
            let _ = finished.send(());
        });
    }
    drop(finished);
    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() >= deadline {
            timed_out = true;
            // SAFETY: a signal to the child's own process group, which
            // `process_group(0)` made and nothing else is in but what it
            // started.
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            break child.wait()?;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // The lines said before it ended, and whatever comes in a moment more;
    // a pipe a grandchild still holds is not waited for.
    let settle = Instant::now() + Duration::from_millis(200);
    for _ in 0..2 {
        if readers
            .recv_timeout(settle.saturating_duration_since(Instant::now()))
            .is_err()
        {
            break;
        }
    }
    let lines = output
        .lock()
        .map(|lines| lines.iter().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    Ok(ChildRun {
        status: status.code(),
        signal: status.signal(),
        timed_out,
        tail: tail(&lines, TAIL_LINES),
    })
}

/// Why the page check did not pass, as far as its child's end says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckFault {
    /// WebKit aborted the child, as it does where its sandbox cannot start.
    Sandbox,
    /// The system has no library of this name, which WebKit opens to draw.
    Missing(String),
    /// It ended otherwise, or not in time.
    Stopped,
}

impl CheckFault {
    /// Why, in the words the Pages pane and the proof say.
    pub fn words(&self) -> String {
        match self {
            CheckFault::Sandbox => "WebKit could not start its sandbox on this system".into(),
            CheckFault::Missing(library) => {
                format!("WebKit needs {library} to draw a page, and this system does not have it")
            }
            CheckFault::Stopped => "WebKit stopped when footplate tried it on this system".into(),
        }
    }
}

/// What the page check run as a child failed of, None where it passed. The
/// loader's line for a library it cannot open is read before the signal,
/// since it names the cause; its words are the C library's, so in another
/// language than English it says nothing here.
pub fn check_fault(run: &ChildRun) -> Option<CheckFault> {
    if run.passed() {
        return None;
    }
    let missing = run.tail.iter().rev().find_map(|line| {
        let (before, _) = line.split_once(": cannot open shared object file")?;
        let name = before.split_whitespace().last()?.rsplit('/').next()?;
        // The name goes into a sentence of the window's: only what a
        // library's name is made of.
        let plain = |c: char| c.is_ascii_alphanumeric() || "._+-".contains(c);
        (!name.is_empty() && name.chars().all(plain)).then(|| name.to_string())
    });
    Some(match (missing, run.signal) {
        (Some(library), _) => CheckFault::Missing(library),
        // SIGABRT, by its number: libc is no dependency on Windows.
        (None, Some(6)) => CheckFault::Sandbox,
        (None, _) => CheckFault::Stopped,
    })
}

/// Why WebKit cannot draw here, by `footplate --page-check` run as a child
/// once a run (`run_child`), on the first call: a page view starts WebKit in
/// footplate's own process only where it passed, which is None. The log
/// keeps a line of it.
#[cfg(target_os = "linux")]
pub fn check_failed() -> Option<&'static CheckFault> {
    static FAILED: std::sync::OnceLock<Option<CheckFault>> = std::sync::OnceLock::new();
    let fault = FAILED.get_or_init(|| {
        let run =
            std::env::current_exe().and_then(|exe| run_child(&exe, &[PAGE_CHECK], CHECK_DEADLINE));
        let line = match &run {
            Ok(run) => run.line("the page check"),
            Err(err) => format!("the page check did not start: {err}"),
        };
        #[cfg(not(test))]
        crate::log::say(
            |text| eprintln!("{text}"),
            crate::log::file().as_deref(),
            &line,
        );
        #[cfg(test)]
        let _ = line;
        match run {
            Ok(run) => check_fault(&run),
            Err(_) => Some(CheckFault::Stopped),
        }
    });
    fault.as_ref()
}

/// The flag that runs the Linux page cage's proof in place of the window
/// (`cage_proof`): `footplate --page-proof [--keep <folder>] [<shot.png>]`.
/// `scripts/test-page-cage-linux.sh` starts it, and so does a run on a
/// build that is neither on `PROVED_WPE` nor kept (`proof_here`), with
/// `--keep` naming the folder a pass is kept in.
pub const PAGE_PROOF: &str = "--page-proof";

/// The flag that runs the proof's layout check (`page::layout`): whether the
/// installed WPE has its structs where footplate's copies have them.
pub const PAGE_LAYOUT: &str = "--page-layout";

/// How long the proof may take before it counts as failed: it asks WPE for
/// its layout, draws the fixture, drives its links and waits for what is
/// late, about 20 seconds on a laptop.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) const PROOF_DEADLINE: Duration = Duration::from_secs(300);

/// Where the proof footplate runs on this system stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proving {
    Running,
    Ended(ProofEnd),
}

/// What this system has for the proof, read as `proof_blocked` takes it.
#[cfg(target_os = "linux")]
pub fn proof_read() -> ProofRead {
    let sysctl = |path: &str| std::fs::read_to_string(path).ok();
    // Of no protocol, so that it hears nothing where it opens, and closed at
    // once.
    // SAFETY: a plain socket.
    let asked = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    let errno = match asked {
        -1 => std::io::Error::last_os_error().raw_os_error(),
        fd => {
            // SAFETY: the descriptor just made, held nowhere else.
            unsafe { libc::close(fd) };
            None
        }
    };
    let modules = Path::new("/lib/modules");
    let modules_gone = modules.is_dir()
        && sysctl("/proc/sys/kernel/osrelease")
            .is_some_and(|release| !modules.join(release.trim()).is_dir());
    ProofRead {
        userns_clone: sysctl("/proc/sys/kernel/unprivileged_userns_clone"),
        max_user_namespaces: sysctl("/proc/sys/user/max_user_namespaces"),
        apparmor_userns: sysctl("/proc/sys/kernel/apparmor_restrict_unprivileged_userns"),
        restart: packet_gone(errno, modules_gone),
    }
}

/// The proof on this system, run once a run: the first call starts it on a
/// thread of its own (what can block it read first, then `footplate
/// --page-proof --keep <state folder>` as a child, by `run_child`, with
/// `PROOF_DEADLINE`), and every call says where it stands. Nothing of a
/// failure is kept: a later run tries again. The log keeps a line of how it
/// ended.
#[cfg(target_os = "linux")]
pub fn proof_here() -> Proving {
    use std::sync::Mutex;
    static STANDS: Mutex<Option<Proving>> = Mutex::new(None);
    let mut stands = STANDS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(stands) = stands.as_ref() {
        return stands.clone();
    }
    *stands = Some(Proving::Running);
    let started = std::thread::Builder::new()
        .name("footplate proof".into())
        .spawn(|| {
            let ended = prove();
            let line = match &ended {
                ProofEnd::Passed => "the page cage's proof passed on this system's WebKit build, and the pass is kept".to_string(),
                ProofEnd::Blocked(why) => format!("the page cage's proof could not run: {}", why.words()),
                ProofEnd::Failed(why) => format!("the page cage's proof did not pass: {why}"),
            };
            #[cfg(not(test))]
            crate::log::say(
                |text| eprintln!("{text}"),
                crate::log::file().as_deref(),
                &line,
            );
            #[cfg(test)]
            let _ = line;
            *STANDS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Proving::Ended(ended));
        });
    if let Err(err) = started {
        let ended = Proving::Ended(ProofEnd::Failed(format!("the check did not start: {err}")));
        *stands = Some(ended.clone());
        return ended;
    }
    Proving::Running
}

/// As the program starts, on the thread that reads what the system has
/// (`main`): where a page would draw but for the build not being proved,
/// the proof is started (`proof_here`), so that it has usually ended before
/// the Pages sheet asks; where the build passed here before, the log says
/// so. Nothing where WPE is missing, can draw nothing, or is on the list.
#[cfg(target_os = "linux")]
pub fn prove_if_unproved() {
    let Some(found) = here() else { return };
    let Some(hash) = found.hash.as_deref() else {
        return;
    };
    if !found.platform || found.sandbox_off || found.inspector {
        return;
    }
    if wpe_allowed(PROVED_WPE, &[], "", Some(hash)) {
        return;
    }
    let folder = state_folder();
    let proof = proof_hash();
    let kept = folder.as_deref().map(kept_in).unwrap_or_default();
    match kept.iter().find(|k| k.build == hash && k.proof == proof) {
        Some(pass) => {
            #[cfg(not(test))]
            crate::log::say(
                |text| eprintln!("{text}"),
                crate::log::file().as_deref(),
                &format!(
                    "the page cage's proof passed on this WebKit build on {}, kept in {}: no proof runs",
                    pass.date,
                    folder.unwrap_or_default().join(KEPT_FILE).display()
                ),
            );
            #[cfg(test)]
            let _ = pass;
        }
        None => {
            proof_here();
        }
    }
}

/// Runs the proof as a child and says how it ended. A pass counts only
/// where the child kept it and the file, read again here, lets this build
/// draw under this proof: the build's hash is the one this process read.
#[cfg(target_os = "linux")]
fn prove() -> ProofEnd {
    if let Some(why) = proof_blocked(&proof_read()) {
        return ProofEnd::Blocked(why);
    }
    let Some(folder) = state_folder() else {
        return ProofEnd::Failed("there is no folder to keep a pass in (HOME is not set)".into());
    };
    let Some(folder_text) = folder.to_str() else {
        return ProofEnd::Failed(format!(
            "{} is not a path footplate can pass on",
            folder.display()
        ));
    };
    let run = std::env::current_exe()
        .and_then(|exe| run_child(&exe, &[PAGE_PROOF, "--keep", folder_text], PROOF_DEADLINE));
    let run = match run {
        Ok(run) => run,
        Err(err) => return ProofEnd::Failed(format!("the check did not start: {err}")),
    };
    #[cfg(not(test))]
    crate::log::say(
        |text| eprintln!("{text}"),
        crate::log::file().as_deref(),
        &run.line("the page cage's proof"),
    );
    match proof_ended(&run) {
        ProofEnd::Passed => {
            let hash = here().and_then(|found| found.hash.as_deref());
            match wpe_allowed(&[], &kept_in(&folder), &proof_hash(), hash) {
                true => ProofEnd::Passed,
                false => ProofEnd::Failed(format!(
                    "the check passed, but {} holds no pass for this build",
                    folder.join(KEPT_FILE).display()
                )),
            }
        }
        ended => ended,
    }
}

/// What this system has, read once a run: None where WPE is not there.
/// The first call reads; `main` makes it on a thread of its own as the
/// program starts, so that the window does not wait on the hash.
#[cfg(target_os = "linux")]
pub fn here() -> Option<&'static Found> {
    static FOUND: std::sync::OnceLock<Option<Found>> = std::sync::OnceLock::new();
    FOUND
        .get_or_init(|| {
            let found = system::read();
            #[cfg(not(test))]
            crate::log::say(
                |text| eprintln!("{text}"),
                crate::log::file().as_deref(),
                &found_line(found.as_ref()),
            );
            found
        })
        .as_ref()
}

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use std::ffi::{CStr, c_void};

    /// The library, opened and never closed: what it loaded stays for the
    /// run, as it would for the view that draws with it.
    pub(super) struct Library(*mut c_void);

    // SAFETY: a dlopen handle is the loader's, usable from any thread, and
    // never closed.
    unsafe impl Send for Library {}
    unsafe impl Sync for Library {}

    impl Library {
        pub(super) fn open(name: &CStr) -> Option<Library> {
            // SAFETY: a C string; the handle is checked before use.
            let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            (!handle.is_null()).then_some(Library(handle))
        }

        /// The address of `symbol` in the library or one it loaded.
        pub(super) fn symbol(&self, symbol: &CStr) -> Option<*mut c_void> {
            // SAFETY: a live handle and a C string.
            let address = unsafe { libc::dlsym(self.0, symbol.as_ptr()) };
            (!address.is_null()).then_some(address)
        }

        /// A `guint (void)` function's answer.
        fn number(&self, symbol: &CStr) -> Option<u32> {
            let address = self.symbol(symbol)?;
            // SAFETY: WebKit's version functions take nothing and answer a
            // guint (`WebKitVersion.h`).
            let call: extern "C" fn() -> u32 = unsafe { std::mem::transmute(address) };
            Some(call())
        }
    }

    pub(super) fn read() -> Option<Found> {
        let library = Library::open(c"libWPEWebKit-2.0.so.1")?;
        let version = format!(
            "{}.{}.{}",
            library.number(c"webkit_get_major_version")?,
            library.number(c"webkit_get_minor_version")?,
            library.number(c"webkit_get_micro_version")?,
        );
        // WPEPlatform's types are found through WebKit only where it was
        // built with them: the libwpe build has none.
        let platform = library.symbol(c"wpe_display_get_type").is_some()
            && library.symbol(c"wpe_view_get_type").is_some();
        let os = std::fs::read_to_string("/etc/os-release")
            .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
            .map(|text| os_id(&text))
            .unwrap_or_default();
        let sandbox_off =
            sandbox_off(std::env::var_os("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS").as_deref());
        Some(Found {
            version,
            platform,
            os,
            sandbox_off,
            inspector: inspector_here(),
            hash: hash(&library),
        })
    }

    /// The build's hash, from where the loader found each library: the
    /// file mapped at a symbol of each.
    fn hash(library: &Library) -> Option<String> {
        let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
        let at = |symbol: &CStr| mapped_path(&maps, library.symbol(symbol)? as usize);
        let webkit = at(c"webkit_get_major_version")?;
        let soup = at(c"soup_session_new")?;
        let gio = at(c"g_simple_proxy_resolver_new")?;
        let bytes = std::fs::read(&webkit).ok()?;
        let processes = built_folder(&bytes, |folder| folder.join("WPEWebProcess").is_file());
        let bwrap = built_path(&bytes, "bwrap");
        let dbus_proxy = built_path(&bytes, "xdg-dbus-proxy");
        drop(bytes);
        build_hash(&hashed_paths(
            &webkit,
            processes.as_deref(),
            &soup,
            &gio,
            &bwrap,
            &dbus_proxy,
        ))
    }
}

/// The page thread: every WPE call of the process, on one thread of its own
/// with a GLib main context made for it (design section 3.3). One thread
/// for every page view, since WebKit takes the first thread that calls it
/// for its main one. GLib, GObject, Gio, libsoup, WPE and WebKit are reached
/// through `dlsym` on the library L1 opened: footplate links none of them.
//
// The Pages pane (L4 of footplate-fpfs) opens, sizes, paces and shows a view
// next; until it lands only the check and a debug build's drawing reach the
// thread.
#[cfg(target_os = "linux")]
#[allow(dead_code)]
pub mod page {
    use super::system::Library;
    use super::{Arg, Ask, Call, Decision, Event, Frame, Layout, Policy, QueryRead, Size};
    use crate::webview::Cage;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
    use std::mem::{offset_of, size_of};
    use std::net::TcpListener;
    use std::rc::Rc;
    use std::sync::{Mutex, MutexGuard, OnceLock};
    use std::time::{Duration, Instant};

    type Ptr = *mut c_void;
    type GType = usize;
    type Slot = Option<unsafe extern "C" fn()>;

    // The layouts WPE's types are subclassed by: `#[repr(C)]` copies of
    // GLib 2.90's `GObject` and `GObjectClass` and WPE 2.54's class
    // structs (`WPEDisplay.h`, `WPEView.h`, `WPEToplevel.h`). A wrong one
    // is memory corruption, so `register` refuses where GObject's own sizes
    // of the parents differ from these, and the Linux proof asks the library
    // itself where each slot filled here stands (`layout`). Most of their
    // fields are never read here: they are there to stand where C has them.

    #[repr(C)]
    #[allow(dead_code)]
    pub(super) struct GObject {
        g_class: Ptr,
        ref_count: c_uint,
        qdata: Ptr,
    }

    #[repr(C)]
    #[allow(dead_code)]
    pub(super) struct GObjectClass {
        g_type: GType,
        construct_properties: Ptr,
        constructor: Slot,
        set_property: Slot,
        get_property: Slot,
        dispose: Slot,
        finalize: Slot,
        dispatch_properties_changed: Slot,
        notify: Slot,
        constructed: Slot,
        flags: usize,
        n_construct_properties: usize,
        pspecs: Ptr,
        n_pspecs: usize,
        pdummy: [Ptr; 3],
    }

    #[repr(C)]
    #[allow(dead_code)]
    pub(super) struct WpeDisplayClass {
        parent_class: GObjectClass,
        connect: Option<unsafe extern "C" fn(Ptr, *mut *mut GError) -> c_int>,
        create_view: Option<unsafe extern "C" fn(Ptr) -> Ptr>,
        get_egl_display: Slot,
        get_keymap: Option<unsafe extern "C" fn(Ptr) -> Ptr>,
        get_clipboard: Option<unsafe extern "C" fn(Ptr) -> Ptr>,
        get_preferred_buffer_formats: Slot,
        get_n_screens: Slot,
        get_screen: Slot,
        get_drm_device: Slot,
        use_explicit_sync: Slot,
        create_input_method_context: Option<unsafe extern "C" fn(Ptr, Ptr) -> Ptr>,
        create_toplevel: Slot,
        create_gamepad_manager: Slot,
        padding: [Ptr; 32],
    }

    #[repr(C)]
    #[allow(dead_code)]
    pub(super) struct WpeViewClass {
        parent_class: GObjectClass,
        buffers_changed: Slot,
        render_buffer: Option<
            unsafe extern "C" fn(Ptr, Ptr, *const c_void, c_uint, *mut *mut GError) -> c_int,
        >,
        lock_pointer: Slot,
        unlock_pointer: Slot,
        set_cursor_from_name: Option<unsafe extern "C" fn(Ptr, *const c_char)>,
        set_cursor_from_bytes: Slot,
        set_opaque_rectangles: Slot,
        can_be_mapped: Slot,
        get_accessible: Slot,
        padding: [Ptr; 32],
    }

    #[repr(C)]
    #[allow(dead_code)]
    pub(super) struct WpeToplevelClass {
        parent_class: GObjectClass,
        set_title: Slot,
        get_screen: Slot,
        resize: Slot,
        set_fullscreen: Slot,
        set_maximized: Slot,
        set_minimized: Slot,
        get_preferred_buffer_formats: Slot,
        padding: [Ptr; 32],
    }

    #[repr(C)]
    #[allow(dead_code)]
    pub(super) struct WpeInputMethodContextClass {
        parent_class: GObjectClass,
        get_preedit_string:
            Option<unsafe extern "C" fn(Ptr, *mut *mut c_char, *mut Ptr, *mut c_uint)>,
        filter_key_event: Slot,
        focus_in: Slot,
        focus_out: Option<unsafe extern "C" fn(Ptr)>,
        set_cursor_area: Option<unsafe extern "C" fn(Ptr, c_int, c_int, c_int, c_int)>,
        set_surrounding: Slot,
        reset: Option<unsafe extern "C" fn(Ptr)>,
        padding: [Ptr; 8],
    }

    #[repr(C)]
    #[allow(dead_code)]
    pub(super) struct GError {
        domain: u32,
        code: c_int,
        message: *const c_char,
    }

    #[repr(C)]
    struct GTypeInfo {
        class_size: u16,
        base_init: Slot,
        base_finalize: Slot,
        class_init: Option<unsafe extern "C" fn(Ptr, Ptr)>,
        class_finalize: Slot,
        class_data: *const c_void,
        instance_size: u16,
        n_preallocs: u16,
        instance_init: Option<unsafe extern "C" fn(Ptr, Ptr)>,
        value_table: *const c_void,
    }

    #[repr(C)]
    struct GTypeQuery {
        g_type: GType,
        type_name: *const c_char,
        class_size: c_uint,
        instance_size: c_uint,
    }

    /// The functions the page thread calls, each looked up once by its C
    /// name; a library missing one draws nothing.
    macro_rules! api {
        ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
            #[allow(non_snake_case)]
            struct Api {
                $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
                g_object_new: unsafe extern "C" fn(GType, *const c_char, ...) -> Ptr,
                g_signal_emit_by_name: unsafe extern "C" fn(Ptr, *const c_char, ...),
            }

            impl Api {
                fn load(library: &Library) -> Result<Api, String> {
                    let find = |name: &CStr| {
                        library
                            .symbol(name)
                            .ok_or_else(|| format!("WPE WebKit has no {}", name.to_string_lossy()))
                    };
                    Ok(Api {
                        $($name: {
                            let address = find(
                                CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes())
                                    .expect("a C name"),
                            )?;
                            // SAFETY: the C function of that name, whose
                            // signature the field copies from its header.
                            unsafe {
                                std::mem::transmute::<Ptr, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(address)
                            }
                        },)*
                        // SAFETY: as above; `g_object_new` is variadic.
                        g_object_new: unsafe {
                            std::mem::transmute::<Ptr, unsafe extern "C" fn(GType, *const c_char, ...) -> Ptr>(
                                find(c"g_object_new")?,
                            )
                        },
                        // SAFETY: as above; `g_signal_emit_by_name` is
                        // variadic.
                        g_signal_emit_by_name: unsafe {
                            std::mem::transmute::<Ptr, unsafe extern "C" fn(Ptr, *const c_char, ...)>(
                                find(c"g_signal_emit_by_name")?,
                            )
                        },
                    })
                }
            }
        };
    }

    api! {
        // GLib
        g_main_context_new: fn() -> Ptr;
        g_main_context_push_thread_default: fn(Ptr);
        g_main_context_iteration: fn(Ptr, c_int) -> c_int;
        g_main_context_wakeup: fn(Ptr);
        g_bytes_new: fn(*const c_void, usize) -> Ptr;
        g_bytes_get_data: fn(Ptr, *mut usize) -> *const c_void;
        g_bytes_unref: fn(Ptr);
        g_error_free: fn(*mut GError);
        g_quark_from_static_string: fn(*const c_char) -> u32;
        g_set_error_literal: fn(*mut *mut GError, u32, c_int, *const c_char);
        g_strdup: fn(*const c_char) -> *mut c_char;
        g_list_append: fn(Ptr, Ptr) -> Ptr;
        // GObject
        g_type_register_static: fn(GType, *const c_char, *const GTypeInfo, c_uint) -> GType;
        g_type_query: fn(GType, *mut GTypeQuery);
        g_type_check_instance_is_a: fn(Ptr, GType) -> c_int;
        g_object_ref: fn(Ptr) -> Ptr;
        g_object_unref: fn(Ptr);
        g_signal_connect_data: fn(Ptr, *const c_char, Ptr, Ptr, Ptr, c_uint) -> std::ffi::c_ulong;
        // Gio
        g_memory_input_stream_new_from_bytes: fn(Ptr) -> Ptr;
        // libsoup
        soup_message_headers_new: fn(c_uint) -> Ptr;
        soup_message_headers_append: fn(Ptr, *const c_char, *const c_char);
        // WPEPlatform
        wpe_display_get_type: fn() -> GType;
        wpe_view_get_type: fn() -> GType;
        wpe_toplevel_get_type: fn() -> GType;
        wpe_buffer_shm_get_type: fn() -> GType;
        wpe_display_connect: fn(Ptr, *mut *mut GError) -> c_int;
        wpe_keymap_xkb_new: fn() -> Ptr;
        wpe_clipboard_new: fn(Ptr) -> Ptr;
        wpe_clipboard_get_change_count: fn(Ptr) -> i64;
        wpe_clipboard_get_content: fn(Ptr) -> Ptr;
        wpe_clipboard_set_content: fn(Ptr, Ptr);
        wpe_clipboard_content_new: fn() -> Ptr;
        wpe_clipboard_content_set_text: fn(Ptr, *const c_char);
        wpe_clipboard_content_get_text: fn(Ptr) -> *const c_char;
        wpe_clipboard_content_unref: fn(Ptr);
        wpe_buffer_get_width: fn(Ptr) -> c_int;
        wpe_buffer_get_height: fn(Ptr) -> c_int;
        wpe_buffer_shm_get_format: fn(Ptr) -> c_uint;
        wpe_buffer_shm_get_data: fn(Ptr) -> Ptr;
        wpe_buffer_shm_get_stride: fn(Ptr) -> c_uint;
        wpe_view_buffer_rendered: fn(Ptr, Ptr);
        wpe_view_buffer_released: fn(Ptr, Ptr);
        wpe_view_set_toplevel: fn(Ptr, Ptr);
        wpe_view_resized: fn(Ptr, c_int, c_int);
        wpe_view_map: fn(Ptr);
        wpe_view_unmap: fn(Ptr);
        wpe_toplevel_resized: fn(Ptr, c_int, c_int);
        wpe_toplevel_scale_changed: fn(Ptr, f64);
        wpe_toplevel_state_changed: fn(Ptr, c_uint);
        wpe_input_method_context_get_type: fn() -> GType;
        wpe_input_method_underline_new: fn(c_uint, c_uint) -> Ptr;
        wpe_event_pointer_move_new: fn(c_uint, Ptr, c_uint, u32, c_uint, f64, f64, f64, f64) -> Ptr;
        wpe_event_pointer_button_new: fn(c_uint, Ptr, c_uint, u32, c_uint, c_uint, f64, f64, c_uint) -> Ptr;
        wpe_event_scroll_new: fn(Ptr, c_uint, u32, c_uint, f64, f64, c_int, c_int, f64, f64) -> Ptr;
        wpe_event_keyboard_new: fn(c_uint, Ptr, c_uint, u32, c_uint, c_uint, c_uint) -> Ptr;
        wpe_event_unref: fn(Ptr);
        wpe_view_event: fn(Ptr, Ptr);
        wpe_view_compute_press_count: fn(Ptr, f64, f64, c_uint, u32) -> c_uint;
        wpe_view_focus_in: fn(Ptr);
        wpe_view_focus_out: fn(Ptr);
        wpe_display_get_settings: fn(Ptr) -> Ptr;
        wpe_settings_set_boolean: fn(Ptr, *const c_char, c_int, c_uint, *mut *mut GError) -> c_int;
        // WebKit
        webkit_web_view_get_type: fn() -> GType;
        webkit_web_view_get_wpe_view: fn(Ptr) -> Ptr;
        webkit_web_view_load_uri: fn(Ptr, *const c_char);
        webkit_web_view_get_user_content_manager: fn(Ptr) -> Ptr;
        webkit_user_content_manager_add_filter: fn(Ptr, Ptr);
        webkit_user_content_filter_store_new: fn(*const c_char) -> Ptr;
        webkit_user_content_filter_store_save: fn(Ptr, *const c_char, Ptr, Ptr, Ptr, Ptr);
        webkit_user_content_filter_store_save_finish: fn(Ptr, Ptr, *mut *mut GError) -> Ptr;
        webkit_user_content_filter_unref: fn(Ptr);
        webkit_network_session_new_ephemeral: fn() -> Ptr;
        webkit_network_session_set_proxy_settings: fn(Ptr, c_uint, Ptr);
        webkit_network_proxy_settings_new: fn(*const c_char, *const *const c_char) -> Ptr;
        webkit_network_proxy_settings_free: fn(Ptr);
        webkit_web_context_new: fn() -> Ptr;
        webkit_web_context_register_uri_scheme: fn(Ptr, *const c_char, Ptr, Ptr, Ptr);
        webkit_uri_scheme_request_get_uri: fn(Ptr) -> *const c_char;
        webkit_uri_scheme_request_finish_with_response: fn(Ptr, Ptr);
        webkit_uri_scheme_response_new: fn(Ptr, i64) -> Ptr;
        webkit_uri_scheme_response_set_status: fn(Ptr, c_uint, *const c_char);
        webkit_uri_scheme_response_set_content_type: fn(Ptr, *const c_char);
        webkit_uri_scheme_response_set_http_headers: fn(Ptr, Ptr);
        webkit_settings_new: fn() -> Ptr;
        webkit_settings_set_enable_developer_extras: fn(Ptr, c_int);
        webkit_settings_set_javascript_can_open_windows_automatically: fn(Ptr, c_int);
        webkit_settings_set_enable_webrtc: fn(Ptr, c_int);
        webkit_settings_set_enable_media: fn(Ptr, c_int);
        webkit_settings_set_enable_fullscreen: fn(Ptr, c_int);
        webkit_policy_decision_use: fn(Ptr);
        webkit_policy_decision_ignore: fn(Ptr);
        webkit_navigation_policy_decision_get_navigation_action: fn(Ptr) -> Ptr;
        webkit_navigation_action_get_request: fn(Ptr) -> Ptr;
        webkit_uri_request_get_uri: fn(Ptr) -> *const c_char;
        webkit_response_policy_decision_is_main_frame_main_resource: fn(Ptr) -> c_int;
        webkit_permission_request_deny: fn(Ptr);
        webkit_file_chooser_request_cancel: fn(Ptr);
        webkit_download_cancel: fn(Ptr);
    }

    // WebKit's and WPE's enums, from their headers.
    const POLICY_NAVIGATION_ACTION: c_uint = 0;
    const POLICY_NEW_WINDOW_ACTION: c_uint = 1;
    const POLICY_RESPONSE: c_uint = 2;
    const PROXY_MODE_CUSTOM: c_uint = 2;
    const TOPLEVEL_STATE_ACTIVE: c_uint = 1 << 2;
    const PIXEL_FORMAT_ARGB8888: c_uint = 0;
    const SOUP_MESSAGE_HEADERS_RESPONSE: c_uint = 1;
    const SETTINGS_SOURCE_APPLICATION: c_uint = 1;

    /// The table, loaded once a run from the library L1 opened.
    fn api() -> Result<&'static Api, String> {
        static API: OnceLock<Result<Api, String>> = OnceLock::new();
        API.get_or_init(|| {
            let library = Library::open(c"libWPEWebKit-2.0.so.1")
                .ok_or_else(|| format!("{} did not open", super::LIBRARY))?;
            // `Library` closes nothing when it goes: what it loaded stays
            // for the run, as the functions taken from it must.
            Api::load(&library)
        })
        .as_ref()
        .map_err(Clone::clone)
    }

    /// The `GType`s of footplate's display, view and toplevel.
    #[derive(Clone, Copy)]
    struct Types {
        display: GType,
        view: GType,
        toplevel: GType,
        input: GType,
    }

    static TYPES: OnceLock<Types> = OnceLock::new();

    /// Registers one subclass of `parent` under `name`, whose class is
    /// `class_size`. footplate writes into the class, so GObject's own size
    /// of the parent's class must be the copy's. It adds no field to the
    /// instance and reads none past `GObject`, so the instance is the
    /// parent's size as GObject has it: WebKit's type macro puts a private
    /// pointer after the `GObject` the header names (32 bytes, not 24, on
    /// 2.54.5 arm64).
    fn register(
        api: &Api,
        parent: GType,
        name: &CStr,
        class_size: usize,
        class_init: unsafe extern "C" fn(Ptr, Ptr),
    ) -> Result<GType, String> {
        let mut query = GTypeQuery {
            g_type: 0,
            type_name: std::ptr::null(),
            class_size: 0,
            instance_size: 0,
        };
        // SAFETY: a type of WPE's, and a query struct to fill.
        unsafe { (api.g_type_query)(parent, &mut query) };
        let instance_size = query.instance_size as usize;
        if query.class_size as usize != class_size
            || instance_size < std::mem::size_of::<GObject>()
            || instance_size > u16::MAX as usize
        {
            return Err(format!(
                "this WPE's parent of {} is laid out otherwise than footplate's copy (a class of {} bytes, not {class_size}; an instance of {instance_size})",
                name.to_string_lossy(),
                query.class_size,
            ));
        }
        let info = GTypeInfo {
            class_size: class_size as u16,
            base_init: None,
            base_finalize: None,
            class_init: Some(class_init),
            class_finalize: None,
            class_data: std::ptr::null(),
            instance_size: instance_size as u16,
            n_preallocs: 0,
            instance_init: None,
            value_table: std::ptr::null(),
        };
        // SAFETY: a parent type, a name and an info that outlives the call
        // (GObject copies what it keeps).
        let registered = unsafe { (api.g_type_register_static)(parent, name.as_ptr(), &info, 0) };
        match registered {
            0 => Err(format!(
                "{} could not be registered",
                name.to_string_lossy()
            )),
            registered => Ok(registered),
        }
    }

    fn types(api: &Api) -> Result<Types, String> {
        if let Some(types) = TYPES.get() {
            return Ok(*types);
        }
        // SAFETY: WPE's own type functions.
        let (display, view, toplevel, input) = unsafe {
            (
                (api.wpe_display_get_type)(),
                (api.wpe_view_get_type)(),
                (api.wpe_toplevel_get_type)(),
                (api.wpe_input_method_context_get_type)(),
            )
        };
        let types = Types {
            display: register(
                api,
                display,
                c"FootplateDisplay",
                std::mem::size_of::<WpeDisplayClass>(),
                display_class_init,
            )?,
            view: register(
                api,
                view,
                c"FootplateView",
                std::mem::size_of::<WpeViewClass>(),
                view_class_init,
            )?,
            toplevel: register(
                api,
                toplevel,
                c"FootplateToplevel",
                std::mem::size_of::<WpeToplevelClass>(),
                toplevel_class_init,
            )?,
            input: register(
                api,
                input,
                c"FootplateInputMethodContext",
                std::mem::size_of::<WpeInputMethodContextClass>(),
                input_class_init,
            )?,
        };
        Ok(*TYPES.get_or_init(|| types))
    }

    unsafe extern "C" fn display_class_init(class: Ptr, _: Ptr) {
        // SAFETY: GObject hands the class of the type registered with this
        // layout's size.
        let class = unsafe { &mut *(class as *mut WpeDisplayClass) };
        class.connect = Some(display_connect);
        class.create_view = Some(display_create_view);
        class.get_keymap = Some(display_get_keymap);
        class.get_clipboard = Some(display_get_clipboard);
        class.create_input_method_context = Some(display_create_input_method_context);
    }

    unsafe extern "C" fn view_class_init(class: Ptr, _: Ptr) {
        // SAFETY: as for the display's.
        let class = unsafe { &mut *(class as *mut WpeViewClass) };
        class.render_buffer = Some(view_render_buffer);
        class.set_cursor_from_name = Some(view_set_cursor_from_name);
    }

    unsafe extern "C" fn toplevel_class_init(_: Ptr, _: Ptr) {}

    /// The input method context filters no key (WPE asks a function only
    /// where it is set, and `filter_key_event` is not): what it does is
    /// hand WebKit text committed (`commit`) and the text in progress
    /// (`preedit`), and tell the pane where the caret stands.
    unsafe extern "C" fn input_class_init(class: Ptr, _: Ptr) {
        // SAFETY: as for the display's.
        let class = unsafe { &mut *(class as *mut WpeInputMethodContextClass) };
        class.get_preedit_string = Some(input_get_preedit_string);
        class.focus_out = Some(input_let_go);
        class.reset = Some(input_let_go);
        class.set_cursor_area = Some(input_set_cursor_area);
    }

    /// The display has no system behind it: it connects to nothing.
    unsafe extern "C" fn display_connect(_: Ptr, _: *mut *mut GError) -> c_int {
        1
    }

    unsafe extern "C" fn display_create_view(display: Ptr) -> Ptr {
        let (Ok(api), Some(types)) = (api(), TYPES.get()) else {
            return std::ptr::null_mut();
        };
        // SAFETY: footplate's view type, whose one construct property named
        // is WPEView's own, ended by a null.
        unsafe {
            (api.g_object_new)(
                types.view,
                c"display".as_ptr(),
                display,
                std::ptr::null::<c_char>(),
            )
        }
    }

    thread_local! {
        /// The display's keymap and clipboard, made when WPE first asks and
        /// kept for the thread: the display hands them out unowned.
        static KEYMAP: Cell<Ptr> = const { Cell::new(std::ptr::null_mut()) };
        static CLIPBOARD: Cell<Ptr> = const { Cell::new(std::ptr::null_mut()) };
    }

    unsafe extern "C" fn display_get_keymap(_: Ptr) -> Ptr {
        let Ok(api) = api() else {
            return std::ptr::null_mut();
        };
        KEYMAP.with(|keymap| {
            if keymap.get().is_null() {
                // SAFETY: WPE's own constructor.
                keymap.set(unsafe { (api.wpe_keymap_xkb_new)() });
            }
            keymap.get()
        })
    }

    /// A clipboard of the display's alone, which WebKit reads and writes.
    /// What reaches the system's is a copy the person asked for
    /// (`on_clipboard_changed`), and what comes in is the system's text as
    /// a paste key goes to the page (`fill`).
    unsafe extern "C" fn display_get_clipboard(display: Ptr) -> Ptr {
        let Ok(api) = api() else {
            return std::ptr::null_mut();
        };
        clipboard(api, display)
    }

    /// The display's clipboard, made the first time it is asked for and
    /// watched from then on.
    fn clipboard(api: &Api, display: Ptr) -> Ptr {
        CLIPBOARD.with(|clipboard| {
            if clipboard.get().is_null() && !display.is_null() {
                // SAFETY: the display footplate made, and the clipboard made
                // over it, which the thread keeps.
                unsafe {
                    let made = (api.wpe_clipboard_new)(display);
                    if !made.is_null() {
                        connect(
                            api,
                            made,
                            c"notify::change-count",
                            on_clipboard_changed as Ptr,
                            0,
                        );
                    }
                    clipboard.set(made);
                }
            }
            clipboard.get()
        })
    }

    thread_local! {
        /// The copy rule, over every view of the thread: one clipboard is
        /// the display's.
        static COPY: RefCell<super::CopyWatch> = RefCell::new(super::CopyWatch::default());
    }

    /// The clipboard's change count now, or none where there is no
    /// clipboard yet.
    fn change_count(api: &Api) -> i64 {
        let clipboard = clipboard(api, DISPLAY.with(Cell::get));
        match clipboard.is_null() {
            true => 0,
            // SAFETY: the thread's clipboard.
            false => unsafe { (api.wpe_clipboard_get_change_count)(clipboard) },
        }
    }

    /// The page's clipboard changed: its text goes to the system's only
    /// where the copy rule says a copy key the person pressed asked for it.
    unsafe extern "C" fn on_clipboard_changed(clipboard: Ptr, _: Ptr, _: Ptr) {
        let Ok(api) = api() else { return };
        // SAFETY: the clipboard this handler was connected on, and its
        // content and text, read in the call.
        let (count, copied) = unsafe {
            let count = (api.wpe_clipboard_get_change_count)(clipboard);
            let content = (api.wpe_clipboard_get_content)(clipboard);
            let copied = match content.is_null() {
                true => None,
                false => Some((api.wpe_clipboard_content_get_text)(content))
                    .filter(|text| !text.is_null())
                    .map(text),
            };
            (count, copied)
        };
        let has_text = copied.as_deref().is_some_and(|text| !text.is_empty());
        let carried =
            COPY.with(|watch| watch.borrow_mut().changed(count, has_text, Instant::now()));
        if let (Some(id), Some(copied)) = (carried, copied)
            && let Some(hosted) = hosted(id)
        {
            hosted.tell(Event::Copied(copied));
        }
    }

    /// Puts the system's text, or none, in the page's clipboard, just
    /// before a paste key goes to the page. The change is footplate's own,
    /// so the copy rule carries none of it.
    fn fill(api: &Api, text: Option<&str>) {
        let clipboard = clipboard(api, DISPLAY.with(Cell::get));
        if clipboard.is_null() {
            return;
        }
        COPY.with(|watch| watch.borrow_mut().disarm());
        let text = text.and_then(|text| CString::new(text).ok());
        // SAFETY: the thread's clipboard, and content made, filled, handed
        // to it (which keeps its own reference) and let go.
        unsafe {
            match text {
                Some(text) => {
                    let content = (api.wpe_clipboard_content_new)();
                    (api.wpe_clipboard_content_set_text)(content, text.as_ptr());
                    (api.wpe_clipboard_set_content)(clipboard, content);
                    (api.wpe_clipboard_content_unref)(content);
                }
                None => (api.wpe_clipboard_set_content)(clipboard, std::ptr::null_mut()),
            }
        }
    }

    thread_local! {
        /// Each view's input method context, by the view: WebKit asks for
        /// it as it makes the web view, before the view is hosted, and holds
        /// it for the web view's life. `close` lets the entry go before the
        /// web view goes.
        static INPUT: RefCell<HashMap<usize, usize>> = RefCell::new(HashMap::new());
    }

    /// A context of footplate's own for `view`, made with the view as its
    /// one property: WPE's base type is abstract, and
    /// `wpe_input_method_context_new` asks the display for it, so the
    /// display makes the subclass. It filters no key; committed text reaches
    /// WebKit through it (`commit`), and WebKit takes that only while an
    /// editable element has the focus.
    unsafe extern "C" fn display_create_input_method_context(_: Ptr, view: Ptr) -> Ptr {
        let (Ok(api), Some(types)) = (api(), TYPES.get()) else {
            return std::ptr::null_mut();
        };
        // SAFETY: footplate's context type, whose one construct property
        // named is WPEInputMethodContext's own, ended by a null.
        let context = unsafe {
            (api.g_object_new)(
                types.input,
                c"view".as_ptr(),
                view,
                std::ptr::null::<c_char>(),
            )
        };
        if !context.is_null() {
            INPUT.with(|input| input.borrow_mut().insert(view as usize, context as usize));
        }
        context
    }

    thread_local! {
        /// Each context's text in progress, by the context: what
        /// `get_preedit_string` hands WebKit. A context with none has no
        /// entry.
        static PREEDIT: RefCell<HashMap<usize, super::Preedit>> = RefCell::new(HashMap::new());
    }

    fn context_of(view: Ptr) -> Option<Ptr> {
        INPUT.with(|input| input.borrow().get(&(view as usize)).map(|c| *c as Ptr))
    }

    /// Hands `text` to the page as an input method's commit, which takes
    /// the place of any text in progress.
    fn commit(api: &Api, view: Ptr, text: &str) {
        let Some(context) = context_of(view) else {
            return;
        };
        let Ok(text) = CString::new(text) else { return };
        let composing = PREEDIT.with(|kept| kept.borrow_mut().remove(&(context as usize)));
        // SAFETY: the view's live context (its entry goes before the web
        // view that holds it), and the signal's one string argument.
        unsafe {
            (api.g_signal_emit_by_name)(context, c"committed".as_ptr(), text.as_ptr());
            if composing.is_some() {
                (api.g_signal_emit_by_name)(context, c"preedit-finished".as_ptr());
            }
        }
    }

    /// Stands `preedit` as the page's text in progress, or lets it go
    /// where it is empty, with WebKit's signals for each change.
    fn preedit(api: &Api, view: Ptr, preedit: super::Preedit) {
        let Some(context) = context_of(view) else {
            return;
        };
        let after = !preedit.text.is_empty();
        let before = PREEDIT.with(|kept| {
            let mut kept = kept.borrow_mut();
            let before = kept.contains_key(&(context as usize));
            match after {
                true => kept.insert(context as usize, preedit),
                false => kept.remove(&(context as usize)),
            };
            before
        });
        for signal in super::preedit_signals(before, after) {
            // SAFETY: the view's live context, and a signal of no argument.
            unsafe { (api.g_signal_emit_by_name)(context, signal.as_ptr()) };
        }
    }

    /// The context's text in progress, as WebKit asks for it: each out
    /// value WebKit's own to free, the text and its underlines from GLib's
    /// allocator.
    unsafe extern "C" fn input_get_preedit_string(
        context: Ptr,
        text: *mut *mut c_char,
        underlines: *mut Ptr,
        cursor: *mut c_uint,
    ) {
        let Ok(api) = api() else { return };
        let kept = PREEDIT.with(|kept| kept.borrow().get(&(context as usize)).cloned());
        let kept = kept.unwrap_or_default();
        // SAFETY: WebKit's out values, each written only where it passed
        // one; the strings and the list made by GLib for it to free.
        unsafe {
            if !text.is_null() {
                let words = CString::new(kept.text).unwrap_or_default();
                *text = (api.g_strdup)(words.as_ptr());
            }
            if !underlines.is_null() {
                let mut list: Ptr = std::ptr::null_mut();
                for (start, end) in kept.underlines {
                    list =
                        (api.g_list_append)(list, (api.wpe_input_method_underline_new)(start, end));
                }
                *underlines = list;
            }
            if !cursor.is_null() {
                *cursor = kept.cursor;
            }
        }
    }

    /// WebKit let go of the composition (a press in the page, the focus
    /// gone): the text in progress goes with it.
    unsafe extern "C" fn input_let_go(context: Ptr) {
        PREEDIT.with(|kept| kept.borrow_mut().remove(&(context as usize)));
    }

    /// Where WebKit says the caret stands, told to the pane.
    unsafe extern "C" fn input_set_cursor_area(
        context: Ptr,
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
    ) {
        let view = INPUT.with(|input| {
            (input.borrow().iter())
                .find(|(_, kept)| **kept == context as usize)
                .map(|(view, _)| *view as Ptr)
        });
        if let Some(hosted) = view.and_then(hosted_by_view) {
            hosted.tell(Event::Caret {
                x,
                y,
                width,
                height,
            });
        }
    }

    /// One page view on the thread: what WebKit made for it, and what its
    /// callbacks read.
    struct Hosted {
        cage: Cage,
        document: Vec<u8>,
        events: async_channel::Sender<Event>,
        dropped: async_channel::Receiver<Event>,
        web: Ptr,
        view: Ptr,
        toplevel: Ptr,
        session: Ptr,
        context: Ptr,
        settings: Ptr,
        store: Ptr,
        /// The frame sent and not drawn yet, held until the pane says it
        /// was: WebKit paints no other until then.
        pending: Cell<Ptr>,
        /// Whether the page's own first load was used.
        loaded: Cell<bool>,
        /// The dead proxy's port, held for the view and never answered.
        _proxy: TcpListener,
    }

    impl Hosted {
        /// Tells the pane, dropping the oldest event where it reads too
        /// slowly, as the Mac's view does.
        fn tell(&self, event: Event) {
            if let Err(async_channel::TrySendError::Full(event)) = self.events.try_send(event) {
                let _ = self.dropped.try_recv();
                let _ = self.events.try_send(event);
            }
        }
    }

    thread_local! {
        static HOSTED: RefCell<HashMap<u64, Rc<Hosted>>> = RefCell::new(HashMap::new());
        static DISPLAY: Cell<Ptr> = const { Cell::new(std::ptr::null_mut()) };
    }

    /// The view of `id`, out of the map, so that no borrow of it is held
    /// while WebKit is called (which may call back).
    fn hosted(id: u64) -> Option<Rc<Hosted>> {
        HOSTED.with(|hosted| hosted.borrow().get(&id).cloned())
    }

    fn hosted_by_view(view: Ptr) -> Option<Rc<Hosted>> {
        HOSTED.with(|hosted| hosted.borrow().values().find(|h| h.view == view).cloned())
    }

    fn id_of(data: Ptr) -> u64 {
        data as usize as u64
    }

    fn text(text: *const c_char) -> String {
        match text.is_null() {
            true => String::new(),
            // SAFETY: a C string WebKit or WPE handed for this call.
            false => unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned(),
        }
    }

    /// A frame of `buffer`: copied once out of WPE's shared memory, the
    /// buffer released to WPE at once, and held until the pane drew it.
    unsafe extern "C" fn view_render_buffer(
        view: Ptr,
        buffer: Ptr,
        _: *const c_void,
        _: c_uint,
        error: *mut *mut GError,
    ) -> c_int {
        let Ok(api) = api() else { return 0 };
        let refuse = |why: &CStr| {
            // SAFETY: WPE's error slot for this call, and static strings.
            unsafe {
                let domain = (api.g_quark_from_static_string)(c"footplate-page".as_ptr());
                (api.g_set_error_literal)(error, domain, 0, why.as_ptr());
            }
            0
        };
        let Some(hosted) = hosted_by_view(view) else {
            return refuse(c"the page view is closed");
        };
        // SAFETY: the buffer WPE hands for this call, checked to be shared
        // memory of the one format before it is read as such.
        let frame = unsafe {
            if (api.g_type_check_instance_is_a)(buffer, (api.wpe_buffer_shm_get_type)()) == 0 {
                return refuse(c"footplate draws frames of shared memory alone");
            }
            if (api.wpe_buffer_shm_get_format)(buffer) != PIXEL_FORMAT_ARGB8888 {
                return refuse(c"footplate draws frames of ARGB8888 alone");
            }
            let width = (api.wpe_buffer_get_width)(buffer).max(0) as usize;
            let height = (api.wpe_buffer_get_height)(buffer).max(0) as usize;
            let stride = (api.wpe_buffer_shm_get_stride)(buffer) as usize;
            let bytes = (api.wpe_buffer_shm_get_data)(buffer);
            let mut size = 0usize;
            let data = (api.g_bytes_get_data)(bytes, &mut size);
            let memory = match data.is_null() {
                true => &[][..],
                false => std::slice::from_raw_parts(data as *const u8, size),
            };
            super::packed(memory, stride, width, height).map(|bytes| Frame {
                width: width as u32,
                height: height as u32,
                bytes,
            })
        };
        let Some(frame) = frame else {
            return refuse(c"the frame's memory is shorter than the frame");
        };
        // SAFETY: the buffer and view of this call; the buffer is kept by a
        // reference of footplate's until it is said rendered.
        unsafe {
            (api.wpe_view_buffer_released)(view, buffer);
            let older = hosted.pending.replace((api.g_object_ref)(buffer));
            if !older.is_null() {
                (api.wpe_view_buffer_rendered)(view, older);
                (api.g_object_unref)(older);
            }
        }
        hosted.tell(Event::Frame(frame));
        1
    }

    unsafe extern "C" fn view_set_cursor_from_name(view: Ptr, name: *const c_char) {
        if let Some(hosted) = hosted_by_view(view) {
            hosted.tell(Event::Cursor(text(name)));
        }
    }

    /// Belt 1: the scheme's one document, as `webview::answer` says.
    unsafe extern "C" fn on_scheme(request: Ptr, data: Ptr) {
        let Ok(api) = api() else { return };
        // SAFETY: the request of this call.
        let url = text(unsafe { (api.webkit_uri_scheme_request_get_uri)(request) });
        let hosted = hosted(id_of(data));
        let (cage, document) = match &hosted {
            Some(hosted) => (hosted.cage, &hosted.document[..]),
            None => (Cage::PAGE, &[][..]),
        };
        let answer = crate::webview::answer(&cage, &url, document);
        // SAFETY: GLib copies the body; the stream and response are
        // footplate's until handed to WebKit, which takes the headers.
        unsafe {
            let bytes = (api.g_bytes_new)(answer.body.as_ptr() as *const c_void, answer.body.len());
            let stream = (api.g_memory_input_stream_new_from_bytes)(bytes);
            (api.g_bytes_unref)(bytes);
            let response = (api.webkit_uri_scheme_response_new)(stream, answer.body.len() as i64);
            (api.webkit_uri_scheme_response_set_status)(
                response,
                answer.status as c_uint,
                std::ptr::null(),
            );
            let headers = (api.soup_message_headers_new)(SOUP_MESSAGE_HEADERS_RESPONSE);
            for (name, value) in &answer.headers {
                let (Ok(name), Ok(value)) = (CString::new(*name), CString::new(*value)) else {
                    continue;
                };
                if name.as_bytes().eq_ignore_ascii_case(b"content-type") {
                    (api.webkit_uri_scheme_response_set_content_type)(response, value.as_ptr());
                }
                (api.soup_message_headers_append)(headers, name.as_ptr(), value.as_ptr());
            }
            (api.webkit_uri_scheme_response_set_http_headers)(response, headers);
            (api.webkit_uri_scheme_request_finish_with_response)(request, response);
            (api.g_object_unref)(response);
            (api.g_object_unref)(stream);
        }
    }

    /// Belts 6, 7 and 9: `decide` over what WebKit asks.
    unsafe extern "C" fn on_decide_policy(_: Ptr, decision: Ptr, kind: c_uint, data: Ptr) -> c_int {
        let Ok(api) = api() else { return 0 };
        let Some(hosted) = hosted(id_of(data)) else {
            // SAFETY: the decision of this call.
            unsafe { (api.webkit_policy_decision_ignore)(decision) };
            return 1;
        };
        // SAFETY: the decision of this call, of the type its kind names.
        let (policy, url) = unsafe {
            match kind {
                POLICY_RESPONSE => {
                    let main_resource =
                        (api.webkit_response_policy_decision_is_main_frame_main_resource)(decision)
                            != 0;
                    (Policy::Response { main_resource }, String::new())
                }
                POLICY_NAVIGATION_ACTION | POLICY_NEW_WINDOW_ACTION => {
                    let action =
                        (api.webkit_navigation_policy_decision_get_navigation_action)(decision);
                    let request = (api.webkit_navigation_action_get_request)(action);
                    let url = text((api.webkit_uri_request_get_uri)(request));
                    let policy = match kind {
                        POLICY_NAVIGATION_ACTION => Policy::Navigation,
                        _ => Policy::NewWindow,
                    };
                    (policy, url)
                }
                // A kind WebKit adds later is refused.
                _ => {
                    (api.webkit_policy_decision_ignore)(decision);
                    return 1;
                }
            }
        };
        #[cfg(debug_assertions)]
        if probe::downloaded(decision, policy, &url) {
            return 1;
        }
        let mut loaded = hosted.loaded.get();
        let decided = super::decide(&hosted.cage, policy, &url, &mut loaded);
        hosted.loaded.set(loaded);
        // SAFETY: the decision of this call, answered once.
        unsafe {
            match decided {
                Decision::Use => (api.webkit_policy_decision_use)(decision),
                Decision::Ignore => (api.webkit_policy_decision_ignore)(decision),
                Decision::Ask(url) => {
                    (api.webkit_policy_decision_ignore)(decision);
                    hosted.tell(Event::Asked(url));
                }
            }
        }
        1
    }

    /// Belt 7: no new window.
    unsafe extern "C" fn on_create(_: Ptr, _: Ptr, _: Ptr) -> Ptr {
        std::ptr::null_mut()
    }

    /// Belt 8: every permission denied.
    unsafe extern "C" fn on_permission_request(_: Ptr, request: Ptr, _: Ptr) -> c_int {
        if let Ok(api) = api() {
            // SAFETY: the request of this call.
            unsafe { (api.webkit_permission_request_deny)(request) };
        }
        1
    }

    /// Belt 8: no file is chosen.
    unsafe extern "C" fn on_run_file_chooser(_: Ptr, request: Ptr, _: Ptr) -> c_int {
        if let Ok(api) = api() {
            // SAFETY: the request of this call.
            unsafe { (api.webkit_file_chooser_request_cancel)(request) };
        }
        1
    }

    /// Belt 8: no fullscreen; true stops WebKit's own handling.
    /// WebKit's context menu: answered as handled, so none is shown.
    unsafe extern "C" fn on_context_menu(_: Ptr, _: Ptr, _: Ptr, _: Ptr) -> c_int {
        1
    }

    unsafe extern "C" fn on_enter_fullscreen(_: Ptr, _: Ptr) -> c_int {
        1
    }

    /// Belt 9: any download the session starts is cancelled.
    unsafe extern "C" fn on_download_started(_: Ptr, download: Ptr, data: Ptr) {
        probe::download_started(id_of(data), download);
        #[cfg(debug_assertions)]
        let kept = probe::breaks().download_kept;
        #[cfg(not(debug_assertions))]
        let kept = false;
        if kept {
            return;
        }
        if let Ok(api) = api() {
            // SAFETY: the download of this call.
            unsafe { (api.webkit_download_cancel)(download) };
        }
    }

    unsafe extern "C" fn on_web_process_terminated(_: Ptr, _: c_uint, data: Ptr) {
        if let Some(hosted) = hosted(id_of(data)) {
            hosted.tell(Event::Stopped);
        }
    }

    /// Belt 4: the rules compiled; the page loads only once they are on its
    /// view.
    unsafe extern "C" fn on_rules_saved(store: Ptr, result: Ptr, data: Ptr) {
        let Ok(api) = api() else { return };
        let mut error: *mut GError = std::ptr::null_mut();
        // SAFETY: the store and result of this call.
        let filter = unsafe {
            (api.webkit_user_content_filter_store_save_finish)(store, result, &mut error)
        };
        let Some(hosted) = hosted(id_of(data)) else {
            // SAFETY: what the call handed, freed as its header says.
            unsafe {
                if !filter.is_null() {
                    (api.webkit_user_content_filter_unref)(filter);
                }
                if !error.is_null() {
                    (api.g_error_free)(error);
                }
            }
            return;
        };
        if filter.is_null() {
            // SAFETY: the error the call set where it made no filter.
            let why = match error.is_null() {
                true => "no reason given".to_string(),
                false => unsafe {
                    let why = text((*error).message);
                    (api.g_error_free)(error);
                    why
                },
            };
            hosted.tell(Event::Failed(format!(
                "the page's content rules did not compile: {why}"
            )));
            return;
        }
        // SAFETY: the web view is the hosted one's, live while it is in
        // the map; the content manager is the view's own.
        unsafe {
            let manager = (api.webkit_web_view_get_user_content_manager)(hosted.web);
            (api.webkit_user_content_manager_add_filter)(manager, filter);
            (api.webkit_user_content_filter_unref)(filter);
            let url = CString::new(crate::webview::PAGE_URL).expect("no nul");
            (api.webkit_web_view_load_uri)(hosted.web, url.as_ptr());
        }
    }

    /// Connects `handler` to `signal` of `instance`, with the view's id as
    /// its data.
    ///
    /// SAFETY: `handler` takes the signal's arguments and then the data.
    unsafe fn connect(api: &Api, instance: Ptr, signal: &CStr, handler: Ptr, id: u64) {
        unsafe {
            (api.g_signal_connect_data)(
                instance,
                signal.as_ptr(),
                handler,
                id as usize as Ptr,
                std::ptr::null_mut(),
                0,
            )
        };
    }

    /// Makes the view of `opening` under its cage: the belts on its
    /// session, context, settings and web view, the rules compiled, and the
    /// page loaded once they are.
    fn open(
        api: &Api,
        types: Types,
        display: Ptr,
        id: u64,
        opening: Opening,
    ) -> Result<Rc<Hosted>, String> {
        if super::sandbox_off(
            std::env::var_os("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS").as_deref(),
        ) {
            return Err("WebKit's sandbox is turned off where footplate runs".into());
        }
        if super::inspector_here() {
            return Err("WebKit's remote inspector is turned on where footplate runs".into());
        }
        let folder = super::rules_folder(
            std::env::var_os("XDG_RUNTIME_DIR"),
            std::env::var_os("XDG_CACHE_HOME"),
            std::env::var_os("HOME"),
        )
        .ok_or("footplate has no folder for the page's content rules")?;
        std::fs::create_dir_all(&folder)
            .map_err(|err| format!("the page's content rules have no folder: {err}"))?;
        let folder = CString::new(folder.as_os_str().as_encoded_bytes())
            .map_err(|_| "the content rules' folder has a nul in its path")?;
        // Belt 5: a loopback port bound and never accepted on.
        let proxy = TcpListener::bind("127.0.0.1:0")
            .map_err(|err| format!("the page's dead proxy could not be bound: {err}"))?;
        let port = proxy.local_addr().map_err(|err| err.to_string())?.port();
        let proxy_uri = CString::new(super::proxy_uri(port)).expect("no nul");
        let scheme = CString::new(crate::webview::SCHEME).expect("no nul");
        let rules = opening.cage.rules;
        let Size {
            width,
            height,
            scale,
        } = opening.size;
        // SAFETY: WebKit's and WPE's constructors and setters, each over
        // what was just made; every object made here is kept by the hosted
        // view and let go in `close`.
        unsafe {
            // Belt 3: a session that keeps nothing, of this view alone.
            let session = (api.webkit_network_session_new_ephemeral)();
            #[cfg(debug_assertions)]
            let proxied = !probe::breaks().proxy_off;
            #[cfg(not(debug_assertions))]
            let proxied = true;
            if proxied {
                let settings =
                    (api.webkit_network_proxy_settings_new)(proxy_uri.as_ptr(), std::ptr::null());
                (api.webkit_network_session_set_proxy_settings)(
                    session,
                    PROXY_MODE_CUSTOM,
                    settings,
                );
                (api.webkit_network_proxy_settings_free)(settings);
            }
            connect(
                api,
                session,
                c"download-started",
                on_download_started as Ptr,
                id,
            );
            // Belt 1: the scheme, answered in this process. Belt 2: no
            // extension directory is set, and no script or message handler
            // added.
            let context = (api.webkit_web_context_new)();
            (api.webkit_web_context_register_uri_scheme)(
                context,
                scheme.as_ptr(),
                on_scheme as Ptr,
                id as usize as Ptr,
                std::ptr::null_mut(),
            );
            let settings = (api.webkit_settings_new)();
            (api.webkit_settings_set_enable_developer_extras)(settings, 0);
            (api.webkit_settings_set_javascript_can_open_windows_automatically)(settings, 0);
            (api.webkit_settings_set_enable_webrtc)(settings, 0);
            (api.webkit_settings_set_enable_media)(settings, 0);
            (api.webkit_settings_set_enable_fullscreen)(settings, 0);
            let web = (api.g_object_new)(
                (api.webkit_web_view_get_type)(),
                c"display".as_ptr(),
                display,
                c"network-session".as_ptr(),
                session,
                c"web-context".as_ptr(),
                context,
                c"settings".as_ptr(),
                settings,
                std::ptr::null::<c_char>(),
            );
            if web.is_null() {
                (api.g_object_unref)(settings);
                (api.g_object_unref)(context);
                (api.g_object_unref)(session);
                return Err("WebKit made no web view".into());
            }
            let view = (api.webkit_web_view_get_wpe_view)(web);
            let toplevel = (api.g_object_new)(
                types.toplevel,
                c"display".as_ptr(),
                display,
                c"max-views".as_ptr(),
                1 as c_uint,
                std::ptr::null::<c_char>(),
            );
            (api.wpe_toplevel_state_changed)(toplevel, TOPLEVEL_STATE_ACTIVE);
            (api.wpe_toplevel_scale_changed)(toplevel, scale);
            (api.wpe_toplevel_resized)(toplevel, width as c_int, height as c_int);
            (api.wpe_view_set_toplevel)(view, toplevel);
            (api.wpe_view_resized)(view, width as c_int, height as c_int);
            (api.wpe_view_map)(view);
            connect(api, web, c"decide-policy", on_decide_policy as Ptr, id);
            connect(api, web, c"create", on_create as Ptr, id);
            connect(
                api,
                web,
                c"permission-request",
                on_permission_request as Ptr,
                id,
            );
            connect(
                api,
                web,
                c"run-file-chooser",
                on_run_file_chooser as Ptr,
                id,
            );
            connect(
                api,
                web,
                c"enter-fullscreen",
                on_enter_fullscreen as Ptr,
                id,
            );
            connect(api, web, c"context-menu", on_context_menu as Ptr, id);
            connect(
                api,
                web,
                c"web-process-terminated",
                on_web_process_terminated as Ptr,
                id,
            );
            let store = (api.webkit_user_content_filter_store_new)(folder.as_ptr());
            let hosted = Rc::new(Hosted {
                cage: opening.cage,
                document: opening.document,
                events: opening.events,
                dropped: opening.dropped,
                web,
                view,
                toplevel,
                session,
                context,
                settings,
                store,
                pending: Cell::new(std::ptr::null_mut()),
                loaded: Cell::new(false),
                _proxy: proxy,
            });
            HOSTED.with(|map| map.borrow_mut().insert(id, hosted.clone()));
            let source = (api.g_bytes_new)(rules.as_ptr() as *const c_void, rules.len());
            (api.webkit_user_content_filter_store_save)(
                store,
                c"page".as_ptr(),
                source,
                std::ptr::null_mut(),
                on_rules_saved as Ptr,
                id as usize as Ptr,
            );
            (api.g_bytes_unref)(source);
            Ok(hosted)
        }
    }

    /// Lets go of what the view of `id` made, the web view first, which
    /// holds the rest.
    fn close(api: &Api, id: u64) {
        let Some(hosted) = HOSTED.with(|map| map.borrow_mut().remove(&id)) else {
            return;
        };
        if let Some(context) =
            INPUT.with(|input| input.borrow_mut().remove(&(hosted.view as usize)))
        {
            PREEDIT.with(|kept| kept.borrow_mut().remove(&context));
        }
        // SAFETY: each object is the hosted view's own reference.
        unsafe {
            let pending = hosted.pending.replace(std::ptr::null_mut());
            if !pending.is_null() {
                (api.g_object_unref)(pending);
            }
            (api.g_object_unref)(hosted.web);
            (api.g_object_unref)(hosted.toplevel);
            (api.g_object_unref)(hosted.settings);
            (api.g_object_unref)(hosted.context);
            (api.g_object_unref)(hosted.session);
            (api.g_object_unref)(hosted.store);
        }
    }

    fn ask(api: &Api, id: u64, ask: Ask) {
        let Some(hosted) = hosted(id) else { return };
        // SAFETY: the hosted view's own objects, live while it is in the map.
        unsafe {
            match ask {
                Ask::Size(Size {
                    width,
                    height,
                    scale,
                }) => {
                    (api.wpe_toplevel_scale_changed)(hosted.toplevel, scale);
                    (api.wpe_toplevel_resized)(hosted.toplevel, width as c_int, height as c_int);
                    (api.wpe_view_resized)(hosted.view, width as c_int, height as c_int);
                }
                Ask::Drawn => {
                    let pending = hosted.pending.replace(std::ptr::null_mut());
                    if !pending.is_null() {
                        (api.wpe_view_buffer_rendered)(hosted.view, pending);
                        (api.g_object_unref)(pending);
                    }
                }
                Ask::Shown(true) => (api.wpe_view_map)(hosted.view),
                Ask::Shown(false) => (api.wpe_view_unmap)(hosted.view),
                Ask::Input(input) => {
                    if let super::Input::Key {
                        down: true,
                        keysym,
                        modifiers,
                    } = input
                    {
                        let count = change_count(api);
                        COPY.with(|watch| {
                            watch.borrow_mut().key_down(
                                id,
                                keysym,
                                modifiers,
                                count,
                                Instant::now(),
                            )
                        });
                    }
                    post(api, hosted.view, input)
                }
                Ask::Dark(dark) => {
                    let settings = (api.wpe_display_get_settings)(DISPLAY.with(Cell::get));
                    let mut error: *mut GError = std::ptr::null_mut();
                    if !settings.is_null()
                        && (api.wpe_settings_set_boolean)(
                            settings,
                            c"/wpe-platform/dark-mode".as_ptr(),
                            c_int::from(dark),
                            SETTINGS_SOURCE_APPLICATION,
                            &mut error,
                        ) == 0
                        && !error.is_null()
                    {
                        (api.g_error_free)(error);
                    }
                }
            }
        }
    }

    /// The time an event carries, in milliseconds of the run, as WPE's
    /// own platforms stamp theirs: the press count reads clicks by it.
    fn event_time() -> u32 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_millis() as u32
    }

    // WPEEvent.h's event types and the pointer's source.
    const EVENT_POINTER_DOWN: c_uint = 1;
    const EVENT_POINTER_UP: c_uint = 2;
    const EVENT_POINTER_MOVE: c_uint = 3;
    const EVENT_KEYBOARD_KEY_DOWN: c_uint = 7;
    const EVENT_KEYBOARD_KEY_UP: c_uint = 8;
    const INPUT_SOURCE_MOUSE: c_uint = 0;
    const INPUT_SOURCE_KEYBOARD: c_uint = 2;

    /// Hands `input` to `view` as WPE's event, or as its focus or its
    /// input method's commit.
    ///
    /// SAFETY: `view` is a hosted view's own, live while it is hosted.
    unsafe fn post(api: &Api, view: Ptr, input: super::Input) {
        use super::Input;
        let time = event_time();
        // SAFETY: an event made for the view, handed to it and let go.
        let handed = |event: Ptr| unsafe {
            if !event.is_null() {
                (api.wpe_view_event)(view, event);
                (api.wpe_event_unref)(event);
            }
        };
        // SAFETY: WPE's constructors over the view, each with its header's
        // arguments.
        unsafe {
            match input {
                Input::Move { x, y, modifiers } => handed((api.wpe_event_pointer_move_new)(
                    EVENT_POINTER_MOVE,
                    view,
                    INPUT_SOURCE_MOUSE,
                    time,
                    modifiers,
                    x,
                    y,
                    0.,
                    0.,
                )),
                Input::Button {
                    down,
                    button,
                    x,
                    y,
                    modifiers,
                } => {
                    // A press counts its clicks by WPE's own rule; a release
                    // counts none, since WPE asserts on one that does.
                    let (kind, presses) = match down {
                        true => (
                            EVENT_POINTER_DOWN,
                            (api.wpe_view_compute_press_count)(view, x, y, button, time),
                        ),
                        false => (EVENT_POINTER_UP, 0),
                    };
                    handed((api.wpe_event_pointer_button_new)(
                        kind,
                        view,
                        INPUT_SOURCE_MOUSE,
                        time,
                        modifiers,
                        button,
                        x,
                        y,
                        presses,
                    ))
                }
                Input::Scroll {
                    dx,
                    dy,
                    precise,
                    x,
                    y,
                    modifiers,
                } => handed((api.wpe_event_scroll_new)(
                    view,
                    INPUT_SOURCE_MOUSE,
                    time,
                    modifiers,
                    dx,
                    dy,
                    c_int::from(precise),
                    0,
                    x,
                    y,
                )),
                Input::Key {
                    down,
                    keysym,
                    modifiers,
                } => handed((api.wpe_event_keyboard_new)(
                    match down {
                        true => EVENT_KEYBOARD_KEY_DOWN,
                        false => EVENT_KEYBOARD_KEY_UP,
                    },
                    view,
                    INPUT_SOURCE_KEYBOARD,
                    time,
                    modifiers,
                    0,
                    keysym,
                )),
                Input::Text(text) => commit(api, view, &text),
                Input::Preedit(text) => preedit(api, view, text),
                Input::Clipboard(text) => fill(api, text.as_deref()),
                Input::Focus(true) => (api.wpe_view_focus_in)(view),
                Input::Focus(false) => (api.wpe_view_focus_out)(view),
            }
        }
    }

    /// A view to open: its cage, its document and size, and where its
    /// events go.
    struct Opening {
        cage: Cage,
        document: Vec<u8>,
        size: Size,
        events: async_channel::Sender<Event>,
        dropped: async_channel::Receiver<Event>,
    }

    enum Order {
        Open(u64, Box<Opening>),
        Ask(u64, Ask),
        Close(u64),
        Probe(u64, probe::Probe),
    }

    /// The thread, as the views' handles reach it: its orders and its
    /// context, which a sender wakes.
    struct Thread {
        orders: async_channel::Sender<Order>,
        context: usize,
    }

    impl Thread {
        fn send(&self, order: Order) {
            if self.orders.try_send(order).is_ok()
                && let Ok(api) = api()
            {
                // SAFETY: GLib's one call that may be made on a context
                // from any thread; the context lives for the run.
                unsafe { (api.g_main_context_wakeup)(self.context as Ptr) };
            }
        }
    }

    /// The page thread's stack. WebKit runs on it as on a program's main
    /// thread, which Linux gives 8 MiB; Rust's 2 MiB for a thread overflowed
    /// as the first page loaded. Only what is touched is ever committed.
    const PAGE_STACK: usize = 16 << 20;

    /// The thread, started on the first view a run opens.
    fn thread() -> Result<&'static Thread, String> {
        static THREAD: OnceLock<Result<Thread, String>> = OnceLock::new();
        THREAD
            .get_or_init(|| {
                let api = api()?;
                let (orders, taken) = async_channel::unbounded();
                let (ready, started) = std::sync::mpsc::channel();
                std::thread::Builder::new()
                    .name("footplate page".into())
                    .stack_size(PAGE_STACK)
                    .spawn(move || run(api, taken, ready))
                    .map_err(|err| format!("the page thread did not start: {err}"))?;
                let context = started
                    .recv()
                    .map_err(|_| "the page thread ended as it started".to_string())??;
                Ok(Thread { orders, context })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The thread's body: its context made and pushed, the types and the
    /// display made, then orders taken and GLib's sources dispatched until
    /// the run ends.
    fn run(
        api: &'static Api,
        orders: async_channel::Receiver<Order>,
        ready: std::sync::mpsc::Sender<Result<usize, String>>,
    ) {
        // SAFETY: a context made for this thread and pushed as its default,
        // as WebKit's run loop reads it.
        let context = unsafe {
            let context = (api.g_main_context_new)();
            (api.g_main_context_push_thread_default)(context);
            context
        };
        let started = types(api).and_then(|types| {
            // SAFETY: footplate's display type, made with no property, and
            // connected (to nothing).
            let display = unsafe { (api.g_object_new)(types.display, std::ptr::null::<c_char>()) };
            let mut error: *mut GError = std::ptr::null_mut();
            if display.is_null() || unsafe { (api.wpe_display_connect)(display, &mut error) } == 0 {
                return Err("footplate's WPE display did not connect".to_string());
            }
            DISPLAY.with(|cell| cell.set(display));
            Ok(types)
        });
        let types = match started {
            Ok(types) => {
                let _ = ready.send(Ok(context as usize));
                types
            }
            Err(why) => {
                let _ = ready.send(Err(why));
                return;
            }
        };
        let display = DISPLAY.with(Cell::get);
        loop {
            while let Ok(order) = orders.try_recv() {
                match order {
                    Order::Open(id, opening) => {
                        let events = opening.events.clone();
                        if let Err(why) = open(api, types, display, id, *opening) {
                            let _ = events.try_send(Event::Failed(why));
                        }
                    }
                    Order::Ask(id, order) => ask(api, id, order),
                    Order::Close(id) => close(api, id),
                    Order::Probe(id, asked) => probe::answer(api, id, asked),
                }
            }
            // SAFETY: this thread's own context; blocks until a source is
            // ready or a sender wakes it.
            unsafe { (api.g_main_context_iteration)(context, 1) };
        }
    }

    /// A page view, as the pane holds it: what it tells the page thread,
    /// and what the thread tells it. Dropping it closes the view.
    pub struct PageView {
        id: u64,
        thread: &'static Thread,
        /// What the page tells, in order.
        pub events: async_channel::Receiver<Event>,
    }

    /// A page can tell faster than its pane reads: a bounded tail, the
    /// oldest dropped, as the Mac's view keeps.
    const EVENT_CAPACITY: usize = 32;

    impl PageView {
        /// Opens `document` under `cage` at `size`, on the page thread. The
        /// caller has made sure the sandbox check passed: WebKit aborts the
        /// process where its sandbox cannot start.
        pub fn open(cage: Cage, document: Vec<u8>, size: Size) -> Result<PageView, String> {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let thread = thread()?;
            let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let (events, told) = async_channel::bounded(EVENT_CAPACITY);
            thread.send(Order::Open(
                id,
                Box::new(Opening {
                    cage,
                    document,
                    size,
                    events,
                    dropped: told.clone(),
                }),
            ));
            Ok(PageView {
                id,
                thread,
                events: told,
            })
        }

        /// The pane's new size or scale.
        pub fn resize(&self, size: Size) {
            self.thread.send(Order::Ask(self.id, Ask::Size(size)));
        }

        /// The last frame was drawn: WebKit may paint the next.
        pub fn drawn(&self) {
            self.thread.send(Order::Ask(self.id, Ask::Drawn));
        }

        /// The page is in view, or not.
        pub fn shown(&self, shown: bool) {
            self.thread.send(Order::Ask(self.id, Ask::Shown(shown)));
        }

        /// What the person did in the page.
        pub fn input(&self, input: super::Input) {
            self.thread.send(Order::Ask(self.id, Ask::Input(input)));
        }

        /// The window is dark, or light.
        pub fn dark(&self, dark: bool) {
            self.thread.send(Order::Ask(self.id, Ask::Dark(dark)));
        }
    }

    impl Drop for PageView {
        fn drop(&mut self) {
            self.thread.send(Order::Close(self.id));
        }
    }

    /// What the proof asks of a page view (`cage_proof`), and in a debug
    /// build the switches that take a belt off for a run that must then
    /// fail (`scripts/test-page-cage-linux.sh`). Every build carries the
    /// asks, since footplate runs the proof itself on a build not proved
    /// (`proof_here`); they are answered only in a process started as the
    /// proof (`set_proving`), so a window's page thread evaluates no script
    /// in a page, posts no input of its own there and counts no download.
    /// The switches are in no release build.
    pub mod probe {
        use super::*;
        #[cfg(debug_assertions)]
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::Sender;

        /// Whether this process is the proof's.
        static PROVING: AtomicBool = AtomicBool::new(false);

        /// Marks this process as the proof's, before any view is opened:
        /// only then are its asks answered.
        pub fn set_proving() {
            PROVING.store(true, Ordering::SeqCst);
        }

        pub(super) fn proving() -> bool {
            PROVING.load(Ordering::SeqCst)
        }

        /// Belts a run takes off, to show that the proof fails without them.
        #[cfg(debug_assertions)]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Breaks {
            /// The dead proxy is bound and counted, and not set on the
            /// session: what the page sends goes where the system sends it.
            pub proxy_off: bool,
            /// `decide-policy` hands a navigation to a `blob:` or `data:`
            /// address, a download's, to WebKit as a download, where the
            /// cage ignores it: `download-started` is then reached.
            pub download_policy_off: bool,
            /// `download-started` cancels nothing.
            pub download_kept: bool,
        }

        #[cfg(debug_assertions)]
        static BREAKS: Mutex<Breaks> = Mutex::new(Breaks {
            proxy_off: false,
            download_policy_off: false,
            download_kept: false,
        });

        /// Takes the belts `breaks` names off the views opened after.
        #[cfg(debug_assertions)]
        pub fn set_breaks(breaks: Breaks) {
            *BREAKS.lock().unwrap_or_else(|e| e.into_inner()) = breaks;
        }

        #[cfg(debug_assertions)]
        pub(super) fn breaks() -> Breaks {
            *BREAKS.lock().unwrap_or_else(|e| e.into_inner())
        }

        /// What became of the downloads a view's session started.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Downloads {
            pub started: u32,
            /// Ended with an error, a cancel's among them.
            pub failed: u32,
            /// Ended, failed or not: WebKit says `finished` after `failed`.
            pub finished: u32,
        }

        impl Downloads {
            /// The downloads that finished with no failure: a file written.
            pub fn completed(&self) -> u32 {
                self.finished.saturating_sub(self.failed)
            }
        }

        thread_local! {
            static DOWNLOADS: RefCell<HashMap<u64, Downloads>> = RefCell::new(HashMap::new());
        }

        fn count(id: u64, add: impl FnOnce(&mut Downloads)) {
            DOWNLOADS.with(|d| add(d.borrow_mut().entry(id).or_default()));
        }

        /// Counts a download the view's session started, in the proof's
        /// process alone.
        pub(super) fn download_started(id: u64, download: Ptr) {
            if !proving() {
                return;
            }
            count(id, |d| d.started += 1);
            if let Ok(api) = api() {
                // SAFETY: the download of `download-started`, whose two
                // signals take the download and then the data.
                unsafe {
                    connect(api, download, c"failed", on_failed as Ptr, id);
                    connect(api, download, c"finished", on_finished as Ptr, id);
                }
            }
        }

        unsafe extern "C" fn on_failed(_: Ptr, _: Ptr, data: Ptr) {
            count(id_of(data), |d| d.failed += 1);
        }

        unsafe extern "C" fn on_finished(_: Ptr, data: Ptr) {
            count(id_of(data), |d| d.finished += 1);
        }

        /// Where the `download-policy` break is on, a navigation to a
        /// download's address is handed to WebKit as a download; true where
        /// it was.
        #[cfg(debug_assertions)]
        pub(super) fn downloaded(decision: Ptr, policy: Policy, url: &str) -> bool {
            let download = breaks().download_policy_off
                && policy == Policy::Navigation
                && (url.starts_with("blob:") || url.starts_with("data:"));
            match (download, calls()) {
                (true, Some(calls)) => {
                    // SAFETY: the decision of this call, answered once.
                    unsafe { (calls.webkit_policy_decision_download)(decision) };
                    true
                }
                _ => false,
            }
        }

        /// A pointer's move over the page, or a click of its first button.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Pointer {
            Hover,
            Click,
        }

        pub enum Probe {
            /// A script run in the page, and its value as text.
            Evaluate(String, Sender<Option<String>>),
            /// The pointer at a place of the page in logical pixels.
            Pointer(Pointer, f64, f64),
            /// The dead proxy's listener, to count what reaches it.
            Proxy(Sender<Option<TcpListener>>),
            Downloads(Sender<Downloads>),
        }

        /// The functions only a probe calls, looked up apart from the page
        /// thread's own so that a release build names none of them.
        #[allow(non_snake_case)]
        struct Calls {
            webkit_web_view_evaluate_javascript: unsafe extern "C" fn(
                Ptr,
                *const c_char,
                isize,
                *const c_char,
                *const c_char,
                Ptr,
                Ptr,
                Ptr,
            ),
            webkit_web_view_evaluate_javascript_finish:
                unsafe extern "C" fn(Ptr, Ptr, *mut *mut GError) -> Ptr,
            jsc_value_to_string: unsafe extern "C" fn(Ptr) -> *mut c_char,
            g_free: unsafe extern "C" fn(Ptr),
            #[cfg(debug_assertions)]
            webkit_policy_decision_download: unsafe extern "C" fn(Ptr),
        }

        /// The C function `name` as `T`, its signature's fn pointer.
        ///
        /// SAFETY: `T` must be the fn pointer type of the function named.
        unsafe fn take<T: Copy>(library: &Library, name: &CStr) -> Option<T> {
            assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<Ptr>());
            let address = library.symbol(name)?;
            // SAFETY: as the caller says; the sizes are checked above.
            Some(unsafe { std::mem::transmute_copy::<Ptr, T>(&address) })
        }

        fn calls() -> Option<&'static Calls> {
            static CALLS: OnceLock<Option<Calls>> = OnceLock::new();
            CALLS
                .get_or_init(|| {
                    let library = Library::open(c"libWPEWebKit-2.0.so.1")?;
                    let l = &library;
                    // SAFETY: each field's type copies its function's
                    // signature from the 2.54 header.
                    unsafe {
                        Some(Calls {
                            webkit_web_view_evaluate_javascript: take(
                                l,
                                c"webkit_web_view_evaluate_javascript",
                            )?,
                            webkit_web_view_evaluate_javascript_finish: take(
                                l,
                                c"webkit_web_view_evaluate_javascript_finish",
                            )?,
                            jsc_value_to_string: take(l, c"jsc_value_to_string")?,
                            g_free: take(l, c"g_free")?,
                            #[cfg(debug_assertions)]
                            webkit_policy_decision_download: take(
                                l,
                                c"webkit_policy_decision_download",
                            )?,
                        })
                    }
                })
                .as_ref()
        }

        /// Answers an ask in the proof's process; elsewhere drops it, and
        /// its reply with it.
        pub(super) fn answer(api: &Api, id: u64, probe: Probe) {
            if !proving() {
                return;
            }
            let hosted = hosted(id);
            match probe {
                Probe::Evaluate(script, reply) => {
                    let (Some(hosted), Some(calls), Ok(script)) =
                        (hosted, calls(), CString::new(script))
                    else {
                        let _ = reply.send(None);
                        return;
                    };
                    let data = Box::into_raw(Box::new(reply)) as Ptr;
                    // SAFETY: the hosted web view, a script that outlives
                    // the call (WebKit copies it), and the reply boxed for
                    // the callback, which takes it back.
                    unsafe {
                        (calls.webkit_web_view_evaluate_javascript)(
                            hosted.web,
                            script.as_ptr(),
                            -1,
                            std::ptr::null(),
                            std::ptr::null(),
                            std::ptr::null_mut(),
                            evaluated as Ptr,
                            data,
                        )
                    };
                }
                Probe::Pointer(how, x, y) => {
                    let Some(hosted) = hosted else { return };
                    let modifiers = match how {
                        Pointer::Hover => 0,
                        Pointer::Click => crate::wpe::MODIFIER_BUTTON1,
                    };
                    let mut inputs = vec![crate::wpe::Input::Move { x, y, modifiers: 0 }];
                    if how == Pointer::Click {
                        for down in [true, false] {
                            inputs.push(crate::wpe::Input::Button {
                                down,
                                button: crate::wpe::BUTTON_PRIMARY,
                                x,
                                y,
                                modifiers,
                            });
                        }
                    }
                    for input in inputs {
                        // SAFETY: the hosted view, live while it is hosted.
                        unsafe { post(api, hosted.view, input) };
                    }
                }
                Probe::Proxy(reply) => {
                    let _ = reply.send(hosted.and_then(|h| h._proxy.try_clone().ok()));
                }
                Probe::Downloads(reply) => {
                    let _ = reply
                        .send(DOWNLOADS.with(|d| d.borrow().get(&id).copied().unwrap_or_default()));
                }
            }
        }

        unsafe extern "C" fn evaluated(web: Ptr, result: Ptr, data: Ptr) {
            // SAFETY: the reply boxed in `answer`, taken back once.
            let reply = unsafe { Box::from_raw(data as *mut Sender<Option<String>>) };
            let Some(calls) = calls() else {
                let _ = reply.send(None);
                return;
            };
            let mut error: *mut GError = std::ptr::null_mut();
            // SAFETY: the web view and result of this call; the value and
            // its text are let go as their headers say.
            let text = unsafe {
                let value =
                    (calls.webkit_web_view_evaluate_javascript_finish)(web, result, &mut error);
                if value.is_null() {
                    if !error.is_null()
                        && let Ok(api) = api()
                    {
                        (api.g_error_free)(error);
                    }
                    None
                } else {
                    let raw = (calls.jsc_value_to_string)(value);
                    let said = (!raw.is_null()).then(|| text(raw));
                    if !raw.is_null() {
                        (calls.g_free)(raw as Ptr);
                    }
                    if let Ok(api) = api() {
                        (api.g_object_unref)(value);
                    }
                    said
                }
            };
            let _ = reply.send(text);
        }

        impl PageView {
            fn probe(&self, probe: Probe) {
                self.thread.send(Order::Probe(self.id, probe));
            }

            /// Runs `script` in the page; its value as text comes on the
            /// receiver.
            pub fn evaluate(&self, script: &str) -> std::sync::mpsc::Receiver<Option<String>> {
                let (tell, told) = std::sync::mpsc::channel();
                self.probe(Probe::Evaluate(script.to_string(), tell));
                told
            }

            /// Posts the pointer at `(x, y)` in the page's logical pixels.
            pub fn pointer(&self, how: Pointer, x: f64, y: f64) {
                self.probe(Probe::Pointer(how, x, y));
            }

            /// A clone of the dead proxy's listener.
            pub fn proxy(&self) -> std::sync::mpsc::Receiver<Option<TcpListener>> {
                let (tell, told) = std::sync::mpsc::channel();
                self.probe(Probe::Proxy(tell));
                told
            }

            /// The downloads the view's session started so far.
            pub fn downloads(&self) -> std::sync::mpsc::Receiver<Downloads> {
                let (tell, told) = std::sync::mpsc::channel();
                self.probe(Probe::Downloads(tell));
                told
            }
        }
    }

    /// Waits for the view's next event until `deadline`, answering each
    /// frame drawn so that the next is painted.
    fn next(view: &PageView, deadline: Instant) -> Option<Event> {
        while Instant::now() < deadline {
            match view.events.try_recv() {
                Ok(event) => return Some(event),
                Err(async_channel::TryRecvError::Closed) => return None,
                Err(async_channel::TryRecvError::Empty) => {
                    std::thread::sleep(Duration::from_millis(5))
                }
            }
        }
        None
    }

    /// `footplate --page-check`: an empty document under the page cage,
    /// and 0 at its first frame. Run as a child of footplate (`run_child`),
    /// since WebKit aborts the process where its sandbox cannot start. 2
    /// where nothing would be drawn on this system anyway, 1 where WebKit
    /// said it stopped or nothing came in time.
    pub fn check() -> i32 {
        let Some(found) = super::here() else {
            eprintln!("footplate: the page check: {}", super::found_line(None));
            return 2;
        };
        if !found.platform || found.sandbox_off || found.inspector {
            eprintln!(
                "footplate: the page check: {}",
                super::found_line(Some(found))
            );
            return 2;
        }
        let deadline = Instant::now() + super::CHECK_DEADLINE;
        let size = Size {
            width: 64,
            height: 64,
            scale: 1.,
        };
        let view = match PageView::open(Cage::PAGE, b"<!DOCTYPE html>".to_vec(), size) {
            Ok(view) => view,
            Err(why) => {
                eprintln!("footplate: the page check: {why}");
                return 1;
            }
        };
        loop {
            match next(&view, deadline) {
                Some(Event::Frame(_)) => return 0,
                Some(Event::Stopped) => {
                    eprintln!("footplate: the page check: WebKit's web process stopped");
                    return 1;
                }
                Some(Event::Failed(why)) => {
                    eprintln!("footplate: the page check: {why}");
                    return 1;
                }
                Some(_) => {}
                None => {
                    eprintln!("footplate: the page check: no frame in time");
                    return 1;
                }
            }
        }
    }

    /// A debug build's `footplate --page-draw <html> <png> <scale>`: the
    /// page check as a child, as a run makes it, then the file drawn at
    /// 1280 by 800 logical pixels and the scale, under the page cage, until
    /// its frames settle, and the last one written as a PNG. What it prints
    /// is for a bead's note.
    #[cfg(debug_assertions)]
    pub fn draw(args: &[String]) -> i32 {
        let [html, png, scale] = args else {
            eprintln!("usage: footplate --page-draw <html> <png> <scale>");
            return 2;
        };
        let Ok(scale) = scale.parse::<f64>() else {
            eprintln!("footplate: the scale {scale} is no number");
            return 2;
        };
        println!("{}", super::found_line(super::here()));
        if super::check_failed().is_some() {
            println!("the page check failed: no page is drawn, and footplate goes on");
            return 1;
        }
        println!("the page check passed");
        let document = match std::fs::read(html) {
            Ok(document) => document,
            Err(err) => {
                eprintln!("footplate: {html}: {err}");
                return 2;
            }
        };
        let size = Size {
            width: 1280,
            height: 800,
            scale,
        };
        let view = match PageView::open(Cage::PAGE, document, size) {
            Ok(view) => view,
            Err(why) => {
                eprintln!("footplate: {why}");
                return 1;
            }
        };
        let start = Instant::now();
        let end = start + Duration::from_secs(20);
        let mut last: Option<Frame> = None;
        let mut frames = 0;
        let mut settled = start;
        loop {
            // Settled: a second with no frame after the first, or the end.
            let wait = match &last {
                Some(_) => (settled + Duration::from_secs(1)).min(end),
                None => end,
            };
            match next(&view, wait) {
                Some(Event::Frame(frame)) => {
                    frames += 1;
                    last = Some(frame);
                    settled = Instant::now();
                    view.drawn();
                }
                Some(Event::Asked(url)) => println!("asked: {url}"),
                Some(Event::Cursor(name)) => println!("cursor: {name}"),
                Some(Event::Copied(_) | Event::Caret { .. }) => {}
                Some(Event::Stopped) => {
                    eprintln!("footplate: WebKit's web process stopped");
                    return 1;
                }
                Some(Event::Failed(why)) => {
                    eprintln!("footplate: {why}");
                    return 1;
                }
                None => break,
            }
        }
        let Some(frame) = last else {
            eprintln!("footplate: no frame in {:?}", start.elapsed());
            return 1;
        };
        println!(
            "{frames} frames; the last {}x{} at scale {scale}, after {:?}",
            frame.width,
            frame.height,
            settled - start
        );
        let rgba: Vec<u8> = frame
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[b, g, r, a]| [*r, *g, *b, *a])
            .collect();
        let Some(image) = image::RgbaImage::from_raw(frame.width, frame.height, rgba) else {
            eprintln!("footplate: the frame's bytes do not fill it");
            return 1;
        };
        if let Err(err) = image.save(png) {
            eprintln!("footplate: {png}: {err}");
            return 1;
        }
        println!("wrote {png}");
        0
    }

    /// Every call the recorders took since this was last emptied.
    static CALLED: Mutex<Vec<Call>> = Mutex::new(Vec::new());

    fn called() -> MutexGuard<'static, Vec<Call>> {
        CALLED.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What stands in a slot to note that it was called: five words, as many
    /// as any slot footplate fills takes, and an empty answer. One that is
    /// called with fewer notes what the registers held.
    type Recorder = unsafe extern "C" fn(usize, usize, usize, usize, usize) -> usize;

    /// The recorder of the slot `WORD` words into its class struct.
    unsafe extern "C" fn recorder<const WORD: usize>(
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
    ) -> usize {
        called().push(Call {
            at: WORD * size_of::<Ptr>(),
            words: [a, b, c, d, e],
        });
        0
    }

    /// Where a class of WPE's starts its own slots, in words.
    const OWN_SLOTS: usize = size_of::<GObjectClass>() / size_of::<Ptr>();

    macro_rules! recorders {
        ($($n:literal)*) => { [$(recorder::<{ OWN_SLOTS + $n }> as Recorder),*] };
    }

    const RECORDERS_HAD: usize = 45;

    /// One for each slot of the widest class past `GObjectClass`, its padding
    /// among them.
    static RECORDERS: [Recorder; RECORDERS_HAD] = recorders!(
        0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22
        23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44
    );

    /// The class of a type registered with `C`'s size: a recorder in every
    /// slot past `GObjectClass`.
    unsafe extern "C" fn record_class_init<C>(class: Ptr, _: Ptr) {
        let own = const {
            let own = size_of::<C>() / size_of::<Ptr>() - OWN_SLOTS;
            assert!(own <= RECORDERS_HAD, "a slot has no recorder");
            own
        };
        for (n, recorder) in RECORDERS.iter().take(own).enumerate() {
            // SAFETY: a slot of the class, which `register` found to be C's
            // size.
            unsafe { class.cast::<Recorder>().add(OWN_SLOTS + n).write(*recorder) };
        }
    }

    /// What the type of the layout check's own was initialized with: the
    /// data of each `class_init`, and the object of each `instance_init`.
    static CLASS_INITS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    static INSTANCE_INITS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

    unsafe extern "C" fn asked_class_init(class: Ptr, data: Ptr) {
        const CONSTRUCTED: usize = offset_of!(GObjectClass, constructed) / size_of::<Ptr>();
        CLASS_INITS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(data as usize);
        // SAFETY: the class of the type registered with more than
        // `GObjectClass`'s size.
        unsafe {
            class
                .cast::<Recorder>()
                .add(CONSTRUCTED)
                .write(recorder::<CONSTRUCTED>)
        };
    }

    unsafe extern "C" fn asked_instance_init(instance: Ptr, _: Ptr) {
        INSTANCE_INITS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(instance as usize);
    }

    /// What `g_type_query` says of a type, over a buffer longer than
    /// footplate's copy of its struct: a longer one of GLib's overwrites
    /// nothing else, and is seen.
    fn queried(api: &Api, asked: GType) -> QueryRead {
        const PATTERN: u8 = 0xa5;
        #[repr(C)]
        struct Over {
            copy: GTypeQuery,
            rest: [u8; 64],
        }
        let mut over = std::mem::MaybeUninit::<Over>::uninit();
        // SAFETY: every byte is written before the query is, and any bytes
        // are a value of `Over`, which holds numbers and a raw pointer.
        let over = unsafe {
            over.as_mut_ptr().write_bytes(PATTERN, 1);
            (api.g_type_query)(asked, over.as_mut_ptr().cast());
            over.assume_init()
        };
        QueryRead {
            g_type: over.copy.g_type,
            // The name's pointer is followed only where the type was
            // answered.
            name: match over.copy.g_type == asked {
                true => text(over.copy.type_name),
                false => String::new(),
            },
            class_size: over.copy.class_size as usize,
            instance_size: over.copy.instance_size as usize,
            rest_untouched: over.rest == [PATTERN; 64],
        }
    }

    /// `footplate --page-layout`, the proof's layout check: a line for each
    /// thing asked, and 0 where every one held, which its last line says
    /// (`LAYOUT_HELD`). 1 where one did not, with its failing line last. Run
    /// as a child (`cage_proof`), since a slot that is elsewhere may crash
    /// it. A debug build's `--changed-over` has footplate's `render_buffer`
    /// and `set_cursor_from_name` change places, to show it fail.
    pub fn layout(args: &[String]) -> i32 {
        let changed_over = cfg!(debug_assertions) && args.iter().any(|a| a == CHANGED_OVER);
        match ask_layout(changed_over) {
            Ok(asked) => {
                println!(
                    "{}{asked} things asked of this WPE and its GLib, each as footplate's copies have it",
                    super::LAYOUT_HELD
                );
                0
            }
            Err(why) => {
                println!("{}{why}", super::PROOF_WHY);
                1
            }
        }
    }

    /// The layout check's break (`layout`).
    pub const CHANGED_OVER: &str = "--changed-over";

    /// Asks the installed library, with no header of its: GLib for its own
    /// structs, by a type of footplate's registered and read back, and WPE
    /// for its class structs, by a subclass of each with a recorder in every
    /// slot, whose public functions (`SLOTS`) must each reach the slot
    /// footplate's copy has. How many things were asked, or the failing line
    /// of the first that did not hold.
    fn ask_layout(changed_over: bool) -> Result<usize, String> {
        const WORD: usize = size_of::<Ptr>();
        // `G_TYPE_OBJECT`: a fundamental type's number, in every GLib 2.
        const G_TYPE_OBJECT: GType = 20 << 2;
        static CLASS_DATA: u8 = 0;
        let api = api()?;
        let mut asked = 0;
        let mut held = |read: Layout, have: Layout| {
            super::struct_held(&read, &have).inspect_err(|_| {
                println!("read   {read:?}, where footplate has {have:?}");
            })?;
            asked += 1;
            match read {
                Layout::Size(name, bytes) => println!("asked  {name} {bytes}"),
                read => println!("asked  {}", read.name()),
            }
            Ok::<(), String>(())
        };

        // A type of footplate's own, of sizes no other type has.
        let class_size = size_of::<GObjectClass>() + 2 * WORD;
        let instance_size = size_of::<GObject>() + 3 * WORD;
        let class_data = &raw const CLASS_DATA;
        let info = GTypeInfo {
            class_size: class_size as u16,
            base_init: None,
            base_finalize: None,
            class_init: Some(asked_class_init),
            class_finalize: None,
            class_data: class_data.cast(),
            instance_size: instance_size as u16,
            n_preallocs: 0,
            instance_init: Some(asked_instance_init),
            value_table: std::ptr::null(),
        };
        let name = c"FootplateAsked";
        // SAFETY: GObject's own type as the parent, and an info that
        // outlives the call.
        let own = unsafe { (api.g_type_register_static)(G_TYPE_OBJECT, name.as_ptr(), &info, 0) };
        let made =
            |inits: &Mutex<Vec<usize>>| inits.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let info_have = |object: usize| Layout::Info {
            class_inits: vec![class_data as usize],
            instance_inits: vec![object],
            class_size,
            instance_size,
        };
        if own == 0 {
            let read = Layout::Info {
                class_inits: made(&CLASS_INITS),
                instance_inits: made(&INSTANCE_INITS),
                class_size: 0,
                instance_size: 0,
            };
            held(read, info_have(0))?;
        }
        let query = queried(api, own);
        held(
            Layout::Query(query.clone()),
            Layout::Query(QueryRead {
                g_type: own,
                name: text(name.as_ptr()),
                class_size,
                instance_size,
                rest_untouched: true,
            }),
        )?;
        let object = queried(api, G_TYPE_OBJECT);
        for (name, read, have) in [
            ("GLib's GObject", object.instance_size, size_of::<GObject>()),
            (
                "GLib's GObjectClass",
                object.class_size,
                size_of::<GObjectClass>(),
            ),
        ] {
            held(Layout::Size(name, read), Layout::Size(name, have))?;
        }
        called().clear();
        // SAFETY: the type just registered, with no property named.
        let object = unsafe { (api.g_object_new)(own, std::ptr::null::<c_char>()) } as usize;
        held(
            Layout::Info {
                class_inits: made(&CLASS_INITS),
                instance_inits: made(&INSTANCE_INITS),
                class_size: query.class_size,
                instance_size: query.instance_size,
            },
            info_have(object),
        )?;
        let constructed = called().clone();
        let mut error: *mut GError = std::ptr::null_mut();
        // SAFETY: GLib writes a new error where there is none, and its
        // message is a C string.
        let read = unsafe {
            (api.g_set_error_literal)(&mut error, 7, 11, c"footplate".as_ptr());
            Layout::Error {
                domain: (*error).domain,
                code: (*error).code,
                message: text((*error).message),
            }
        };
        held(
            read,
            Layout::Error {
                domain: 7,
                code: 11,
                message: "footplate".into(),
            },
        )?;

        // SAFETY: WPE's own type functions.
        let (display, view, toplevel, input) = unsafe {
            (
                (api.wpe_display_get_type)(),
                (api.wpe_view_get_type)(),
                (api.wpe_toplevel_get_type)(),
                (api.wpe_input_method_context_get_type)(),
            )
        };
        for (name, of, have) in [
            (
                "WPE's WPEDisplayClass",
                display,
                size_of::<WpeDisplayClass>(),
            ),
            ("WPE's WPEViewClass", view, size_of::<WpeViewClass>()),
            (
                "WPE's WPEToplevelClass",
                toplevel,
                size_of::<WpeToplevelClass>(),
            ),
            (
                "WPE's WPEInputMethodContextClass",
                input,
                size_of::<WpeInputMethodContextClass>(),
            ),
        ] {
            let read = queried(api, of).class_size;
            held(Layout::Size(name, read), Layout::Size(name, have))?;
        }
        let display = register(
            api,
            display,
            c"AskedDisplay",
            size_of::<WpeDisplayClass>(),
            record_class_init::<WpeDisplayClass>,
        )?;
        let view = register(
            api,
            view,
            c"AskedView",
            size_of::<WpeViewClass>(),
            record_class_init::<WpeViewClass>,
        )?;
        // footplate fills no slot of a toplevel's: registering is all it does.
        register(
            api,
            toplevel,
            c"AskedToplevel",
            size_of::<WpeToplevelClass>(),
            record_class_init::<WpeToplevelClass>,
        )?;
        let input = register(
            api,
            input,
            c"AskedInputMethodContext",
            size_of::<WpeInputMethodContextClass>(),
            record_class_init::<WpeInputMethodContextClass>,
        )?;

        let mut reached = |slot: &str, at: usize, args: &[Arg], calls: &[Call]| {
            super::slot_held(slot, at, args, calls).inspect_err(|_| {
                println!("read   {calls:?}, where footplate has {slot} at {at} with {args:?}");
            })?;
            asked += 1;
            println!("asked  {slot} {at}");
            Ok::<(), String>(())
        };
        reached(
            "GObjectClass.constructed",
            offset_of!(GObjectClass, constructed),
            &[Arg::Pointer(object)],
            &constructed,
        )?;

        let library = Library::open(c"libWPEWebKit-2.0.so.1")
            .ok_or_else(|| format!("{} did not open", super::LIBRARY))?;
        let find = |name: &CStr| {
            library
                .symbol(name)
                .ok_or_else(|| format!("WPE WebKit has no {}", name.to_string_lossy()))
        };
        let none = std::ptr::null::<c_char>();
        let pixels = [0u8; 16];
        // SAFETY: the types just registered, each with the one property its
        // parent is constructed with, and WPE's constructor of a buffer of
        // two by two pixels, as its header has it.
        let (display, view, input, buffer) = unsafe {
            let display = (api.g_object_new)(display, none);
            let view = (api.g_object_new)(view, c"display".as_ptr(), display, none);
            let input = (api.g_object_new)(input, c"view".as_ptr(), view, none);
            let shm_new = std::mem::transmute::<
                Ptr,
                unsafe extern "C" fn(Ptr, c_int, c_int, c_uint, Ptr, c_uint) -> Ptr,
            >(find(c"wpe_buffer_shm_new")?);
            let bytes = (api.g_bytes_new)(pixels.as_ptr().cast(), pixels.len());
            let buffer = shm_new(display, 2, 2, PIXEL_FORMAT_ARGB8888, bytes, 8);
            (display, view, input, buffer)
        };
        let [display, view, input, buffer] =
            [display, view, input, buffer].map(|made| Arg::Pointer(made as usize));
        // What a slot would write its answer to, and what it reads.
        let mut out = [0usize; 3];
        let [first, second, third] = out.each_mut().map(|o| Arg::Pointer(&raw mut *o as usize));
        let damage: [c_int; 4] = [0, 0, 2, 2];
        let damage = Arg::Pointer(damage.as_ptr() as usize);
        let cursor = Arg::Pointer(c"pointer".as_ptr() as usize);
        for (slot, function) in super::SLOTS {
            // Where the copy has the slot, and what its function is given.
            let (at, given) = match slot {
                "WPEDisplayClass.connect" => {
                    (offset_of!(WpeDisplayClass, connect), vec![display, first])
                }
                "WPEDisplayClass.create_view" => {
                    (offset_of!(WpeDisplayClass, create_view), vec![display])
                }
                "WPEDisplayClass.get_keymap" => {
                    (offset_of!(WpeDisplayClass, get_keymap), vec![display])
                }
                "WPEDisplayClass.get_clipboard" => {
                    (offset_of!(WpeDisplayClass, get_clipboard), vec![display])
                }
                "WPEDisplayClass.create_input_method_context" => (
                    offset_of!(WpeDisplayClass, create_input_method_context),
                    vec![view],
                ),
                "WPEViewClass.render_buffer" => (
                    match changed_over {
                        true => offset_of!(WpeViewClass, set_cursor_from_name),
                        false => offset_of!(WpeViewClass, render_buffer),
                    },
                    vec![view, buffer, damage, Arg::Int(1), first],
                ),
                "WPEViewClass.set_cursor_from_name" => (
                    match changed_over {
                        true => offset_of!(WpeViewClass, render_buffer),
                        false => offset_of!(WpeViewClass, set_cursor_from_name),
                    },
                    vec![view, cursor],
                ),
                "WPEInputMethodContextClass.get_preedit_string" => (
                    offset_of!(WpeInputMethodContextClass, get_preedit_string),
                    vec![input, first, second, third],
                ),
                "WPEInputMethodContextClass.focus_out" => (
                    offset_of!(WpeInputMethodContextClass, focus_out),
                    vec![input],
                ),
                "WPEInputMethodContextClass.set_cursor_area" => (
                    offset_of!(WpeInputMethodContextClass, set_cursor_area),
                    vec![input, Arg::Int(3), Arg::Int(5), Arg::Int(7), Arg::Int(9)],
                ),
                "WPEInputMethodContextClass.reset" => {
                    (offset_of!(WpeInputMethodContextClass, reset), vec![input])
                }
                other => return Err(format!("the layout check does not know how to ask {other}")),
            };
            // The one function that hands on more than it is given: the
            // view's display first.
            let args = match slot {
                "WPEDisplayClass.create_input_method_context" => vec![display, view],
                _ => given.clone(),
            };
            let mut words = [0usize; 5];
            for (word, arg) in words.iter_mut().zip(&given) {
                *word = match *arg {
                    Arg::Pointer(pointer) => pointer,
                    Arg::Int(int) => int as u32 as usize,
                };
            }
            let [a, b, c, d, e] = words;
            called().clear();
            // SAFETY: a public function of WPE's that takes these words, each
            // in a register of its own; it reads no more than it takes.
            unsafe { std::mem::transmute::<Ptr, Recorder>(find(function)?)(a, b, c, d, e) };
            let calls = called().clone();
            reached(slot, at, &args, &calls)?;
        }
        Ok(asked)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_copied_layouts_are_the_size_of_wpe_2_54_s_on_this_system() {
            let word = std::mem::size_of::<usize>();
            assert_eq!(std::mem::size_of::<GObject>(), 3 * word);
            assert_eq!(std::mem::size_of::<GObjectClass>(), 17 * word);
            assert_eq!(
                std::mem::size_of::<WpeDisplayClass>(),
                (17 + 13 + 32) * word
            );
            assert_eq!(std::mem::size_of::<WpeViewClass>(), (17 + 9 + 32) * word);
            assert_eq!(
                std::mem::size_of::<WpeToplevelClass>(),
                (17 + 7 + 32) * word
            );
            assert_eq!(
                std::mem::size_of::<WpeInputMethodContextClass>(),
                (17 + 7 + 8) * word
            );
            assert_eq!(
                std::mem::offset_of!(WpeDisplayClass, create_input_method_context),
                (17 + 10) * word
            );
            assert_eq!(
                std::mem::offset_of!(WpeViewClass, render_buffer),
                (17 + 1) * word
            );
            assert_eq!(
                std::mem::offset_of!(WpeViewClass, set_cursor_from_name),
                (17 + 4) * word
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nine files as stand-ins under `dir`, the processes beside the
    /// library or in `folder`.
    fn stand_ins(dir: &Path, folder: Option<&str>) -> Vec<PathBuf> {
        let lib = dir.join("lib");
        let bin = dir.join("bin");
        let processes = folder.map(|folder| dir.join(folder));
        std::fs::create_dir_all(lib.join("wpe-webkit-2.0/injected-bundle")).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        if let Some(processes) = &processes {
            std::fs::create_dir_all(processes).unwrap();
        }
        let webkit = lib.join(LIBRARY);
        let paths = hashed_paths(
            &webkit,
            processes.as_deref(),
            &lib.join("libsoup-3.0.so.0"),
            &lib.join("libgio-2.0.so.0"),
            &bin.join("bwrap"),
            &bin.join("xdg-dbus-proxy"),
        );
        for path in &paths {
            std::fs::write(path, path.file_name().unwrap().as_encoded_bytes()).unwrap();
        }
        paths
    }

    #[test]
    fn the_build_hash_names_the_files_bytes_and_none_where_one_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let paths = stand_ins(dir.path(), None);
        assert_eq!(paths.len(), 9);
        assert!(paths.iter().any(|p| p.ends_with("bin/xdg-dbus-proxy")));
        assert!(
            paths
                .iter()
                .any(|p| p.ends_with("lib/wpe-webkit-2.0/WPEGPUProcess"))
        );
        let first = build_hash(&paths).unwrap();
        assert_eq!(first.len(), 64);
        // The same bytes, the same hash; and elsewhere too.
        assert_eq!(build_hash(&paths).as_deref(), Some(first.as_str()));
        let other = tempfile::tempdir().unwrap();
        assert_eq!(
            build_hash(&stand_ins(other.path(), None)),
            Some(first.clone())
        );
        // Where the processes are in a folder of libexec, as openSUSE has
        // them, they are read there and the bundle still beside the library,
        // the nine in the same order: the same bytes are the same build.
        let names = |paths: &[PathBuf]| -> Vec<String> {
            paths
                .iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        let order = [
            LIBRARY,
            "WPEWebProcess",
            "WPENetworkProcess",
            "WPEGPUProcess",
            "libWPEInjectedBundle.so",
            "libsoup-3.0.so.0",
            "libgio-2.0.so.0",
            "bwrap",
            "xdg-dbus-proxy",
        ];
        let suse = tempfile::tempdir().unwrap();
        let moved = stand_ins(suse.path(), Some("libexec/libWPEWebKit-2_0-1"));
        assert_eq!(names(&paths), order);
        assert_eq!(names(&moved), order);
        for path in &moved[1..4] {
            assert_eq!(
                path.parent(),
                Some(suse.path().join("libexec/libWPEWebKit-2_0-1").as_path())
            );
        }
        assert!(moved[4].ends_with("lib/wpe-webkit-2.0/injected-bundle/libWPEInjectedBundle.so"));
        assert_eq!(build_hash(&moved), Some(first.clone()));
        // One changed byte of any of them, xdg-dbus-proxy's among them,
        // names another build.
        for path in &paths {
            let kept = std::fs::read(path).unwrap();
            let mut changed = kept.clone();
            changed[0] ^= 1;
            std::fs::write(path, &changed).unwrap();
            let hash = build_hash(&paths).unwrap();
            assert_ne!(hash, first, "{}", path.display());
            std::fs::write(path, &kept).unwrap();
        }
        assert_eq!(build_hash(&paths), Some(first.clone()));
        // The order is the hash's too.
        let mut swapped = paths.clone();
        swapped.swap(0, 1);
        assert_ne!(build_hash(&swapped), Some(first));
        // A file missing, or one that is no file, makes none.
        for (n, path) in paths.iter().enumerate() {
            let kept = std::fs::read(path).unwrap();
            std::fs::remove_file(path).unwrap();
            assert_eq!(build_hash(&paths), None, "{}", path.display());
            std::fs::create_dir(path).unwrap();
            assert_eq!(build_hash(&paths), None, "{n} a folder");
            std::fs::remove_dir(path).unwrap();
            std::fs::write(path, &kept).unwrap();
        }
    }

    #[test]
    fn a_build_is_drawn_on_by_its_exact_hash_alone() {
        let build = "9f2c55e1d0a7b3c4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c";
        let listed = [ProvedWpe {
            build,
            label: "arch x86_64: wpewebkit 2.54.5-2",
            bead: "footplate-tqr5",
            link_connections: 1,
            link_proxy_connects: 1,
        }];
        assert!(wpe_allowed(&listed, &[], "", Some(build)));
        // One digit off, at either end or in the middle, is another build.
        let off = |at: usize| {
            let mut digits = build.as_bytes().to_vec();
            digits[at] = if digits[at] == b'0' { b'1' } else { b'0' };
            String::from_utf8(digits).unwrap()
        };
        for at in [0, 31, 63] {
            assert!(!wpe_allowed(&listed, &[], "", Some(&off(at))), "digit {at}");
        }
        let upper = build.to_uppercase();
        for hash in [
            Some(upper.as_str()),
            Some(&build[..63]),
            Some(&build[1..]),
            Some(""),
            None,
        ] {
            assert!(!wpe_allowed(&listed, &[], "", hash), "{hash:?}");
        }
        assert!(!wpe_allowed(&[], &[], "", Some(build)));
        for proved in PROVED_WPE {
            assert_eq!(proved.build.len(), 64, "{proved:?}");
            assert!(wpe_allowed(PROVED_WPE, &[], "", Some(proved.build)));
        }

        // Beside the seed, a pass this machine kept: its build under the
        // proof that runs now, and no other build or proof.
        let proof = proof_hash();
        let other = "1".repeat(64);
        let kept = [kept_pass(&other, &proof)];
        assert!(wpe_allowed(&listed, &kept, &proof, Some(&other)));
        assert!(wpe_allowed(&[], &kept, &proof, Some(&other)));
        assert!(wpe_allowed(&listed, &kept, &proof, Some(build)));
        assert!(wpe_allowed(
            PROVED_WPE,
            &kept,
            &proof,
            Some(PROVED_WPE[0].build)
        ));
        assert!(!wpe_allowed(&listed, &kept, &proof, Some(&off(5))));
        assert!(!wpe_allowed(&listed, &kept, &"2".repeat(64), Some(&other)));
        assert!(!wpe_allowed(&listed, &kept, "", Some(&other)));
        assert!(!wpe_allowed(&listed, &kept, &proof, None));
        assert!(!wpe_allowed(&listed, &kept, &proof, Some("")));
    }

    fn kept_pass(build: &str, proof: &str) -> Kept {
        Kept {
            build: build.to_string(),
            proof: proof.to_string(),
            date: "2026-12-16".into(),
            link_connections: 0,
            link_proxy_connects: 5,
            label: "arch x86_64: wpewebkit 2.54.6-1, libsoup3 3.8.2-1".into(),
        }
    }

    #[test]
    fn a_pass_is_kept_and_read_back_and_nothing_else_counts() {
        let folder = tempfile::tempdir().unwrap();
        let state = folder.path().join("footplate");
        let proof = proof_hash();
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        assert_eq!(kept_in(&state), vec![]);
        keep(&state, &kept_pass(&a, &proof)).unwrap();
        assert_eq!(kept_in(&state), vec![kept_pass(&a, &proof)]);
        assert!(wpe_allowed(&[], &kept_in(&state), &proof, Some(&a)));
        // Another build, or this build under another proof, is not kept.
        assert!(!wpe_allowed(&[], &kept_in(&state), &proof, Some(&b)));
        let older = "c".repeat(64);
        assert!(!wpe_allowed(&[], &kept_in(&state), &older, Some(&a)));

        // A second pass joins the first; the same build and proof again
        // takes its place; nothing is left beside the file.
        keep(&state, &kept_pass(&b, &proof)).unwrap();
        let mut again = kept_pass(&a, &proof);
        again.date = "2026-12-17".into();
        keep(&state, &again).unwrap();
        assert_eq!(kept_in(&state), vec![kept_pass(&b, &proof), again.clone()]);
        let names: Vec<_> = std::fs::read_dir(&state)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from(KEPT_FILE)]);
        // The person's alone, whatever the umask.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(state.join(KEPT_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        // A broken line matches nothing, and the next pass drops it.
        let file = state.join(KEPT_FILE);
        let mut text = std::fs::read_to_string(&file).unwrap();
        let broken = kept_line(&kept_pass(&"d".repeat(64), &proof)).replace("\t5\t", "\tfive\t");
        text.push_str(&broken);
        text.push('\n');
        std::fs::write(&file, &text).unwrap();
        assert!(!wpe_allowed(
            &[],
            &kept_in(&state),
            &proof,
            Some(&"d".repeat(64))
        ));
        keep(&state, &kept_pass(&b, &proof)).unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("five"));
    }

    #[test]
    fn a_kept_line_parses_whole_or_not_at_all() {
        let proof = "e".repeat(64);
        let pass = kept_pass(&"f".repeat(64), &proof);
        let line = kept_line(&pass);
        assert_eq!(
            line,
            format!(
                "wpe1\t{}\t{proof}\t2026-12-16\t0\t5\tarch x86_64: wpewebkit 2.54.6-1, libsoup3 3.8.2-1",
                "f".repeat(64)
            )
        );
        assert_eq!(kept_parse(&line), Some(pass.clone()));
        // A label's tab or line break would split it: each is a space.
        let mut tabbed = pass.clone();
        tabbed.label = "arch\tx86_64\n".into();
        assert_eq!(
            kept_parse(&kept_line(&tabbed)).unwrap().label,
            "arch x86_64 "
        );
        let field = |at: usize, to: &str| {
            let mut fields: Vec<String> = line.split('\t').map(str::to_string).collect();
            fields[at] = to.to_string();
            fields.join("\t")
        };
        for broken in [
            String::new(),
            "wpe1".into(),
            field(0, "wpe2"),
            field(1, &"F".repeat(64)),
            field(1, &"f".repeat(63)),
            field(1, &format!("{}g", "f".repeat(63))),
            field(2, ""),
            field(3, "2026-12-1"),
            field(3, "2026/12/16"),
            field(3, "yesterday!"),
            field(4, "-1"),
            field(4, ""),
            field(5, "4294967296"),
            field(5, "+5"),
            field(6, ""),
            field(6, "   "),
            format!("{line}\textra"),
            line.replacen('\t', " ", 1),
            line[..line.len() - 3].to_string() + "\u{7}",
        ] {
            assert_eq!(kept_parse(&broken), None, "{broken:?}");
        }
        assert_eq!(
            kept_read(&format!("garbage\n{line}\n\n{}\n", field(0, "x"))),
            vec![pass]
        );
    }

    #[test]
    fn a_proof_is_named_by_every_part_of_it() {
        let whole = proof_hash_of("fixture", &["a", "b"], "0.30.0");
        assert_eq!(whole.len(), 64);
        assert_eq!(whole, proof_hash_of("fixture", &["a", "b"], "0.30.0"));
        for other in [
            proof_hash_of("fixture!", &["a", "b"], "0.30.0"),
            proof_hash_of("fixture", &["a", "c"], "0.30.0"),
            proof_hash_of("fixture", &["a"], "0.30.0"),
            proof_hash_of("fixture", &["a", "b"], "0.30.1"),
            // An edge moved between two parts is another proof.
            proof_hash_of("fixturea", &["", "b"], "0.30.0"),
        ] {
            assert_ne!(whole, other);
        }
        assert_eq!(proof_hash(), proof_hash());
    }

    #[test]
    fn what_keeps_the_proof_from_running_is_read_in_order() {
        let open = ProofRead {
            userns_clone: Some("1\n".into()),
            max_user_namespaces: Some("63429\n".into()),
            apparmor_userns: Some("0\n".into()),
            restart: false,
        };
        let with = |change: &dyn Fn(&mut ProofRead)| {
            let mut read = open.clone();
            change(&mut read);
            proof_blocked(&read)
        };
        let table: [(&str, Option<Blocked>); 8] = [
            ("all there", with(&|_| {})),
            // The two expected to fail (read, not measured).
            (
                "userns_clone 0",
                with(&|r| r.userns_clone = Some("0\n".into())),
            ),
            (
                "apparmor 1",
                with(&|r| r.apparmor_userns = Some("1\n".into())),
            ),
            (
                "no namespaces",
                with(&|r| r.max_user_namespaces = Some("0".into())),
            ),
            // A kernel with neither switch is no refusal.
            (
                "no switches",
                with(&|r| {
                    r.userns_clone = None;
                    r.apparmor_userns = None;
                }),
            ),
            // The namespace's switches first, then the packet sockets.
            ("restart", with(&|r| r.restart = true)),
            (
                "kernel and restart",
                with(&|r| {
                    r.userns_clone = Some("0".into());
                    r.restart = true;
                }),
            ),
            (
                "apparmor and restart",
                with(&|r| {
                    r.apparmor_userns = Some("1".into());
                    r.restart = true;
                }),
            ),
        ];
        let want = [
            None,
            Some(Blocked::UsernsOff),
            Some(Blocked::AppArmorUserns),
            Some(Blocked::UsernsOff),
            None,
            Some(Blocked::Restart),
            Some(Blocked::UsernsOff),
            Some(Blocked::AppArmorUserns),
        ];
        for ((case, got), want) in table.into_iter().zip(want) {
            assert_eq!(got, want, "{case}");
        }
        // One sentence each, and each says what was read.
        for (blocked, says) in [
            (Blocked::UsernsOff, "kernel.unprivileged_userns_clone"),
            (
                Blocked::AppArmorUserns,
                "kernel.apparmor_restrict_unprivileged_userns is 1",
            ),
            (
                Blocked::Restart,
                "the computer needs a restart to finish a system update",
            ),
        ] {
            assert!(blocked.words().contains(says), "{blocked:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn lost_packet_sockets_are_read_from_how_asking_for_one_ended() {
        for (errno, modules_gone, want) in [
            (Some(libc::EAFNOSUPPORT), true, true),
            // The modules there, or kept where footplate does not look, and
            // still none: the proof runs and says its own line.
            (Some(libc::EAFNOSUPPORT), false, false),
            // An ordinary user's answer where the kernel has them.
            (Some(libc::EPERM), false, false),
            (Some(libc::EPERM), true, false),
            (None, false, false),
            (None, true, false),
        ] {
            assert_eq!(
                packet_gone(errno, modules_gone),
                want,
                "{errno:?} {modules_gone}"
            );
        }
    }

    #[test]
    fn a_proof_s_end_is_read_from_what_became_of_it() {
        let run =
            |status: Option<i32>, signal: Option<i32>, timed_out: bool, tail: &[&str]| ChildRun {
                status,
                signal,
                timed_out,
                tail: tail.iter().map(|l| l.to_string()).collect(),
            };
        assert_eq!(
            proof_ended(&run(Some(0), None, false, &["kept  x"])),
            ProofEnd::Passed
        );
        let failed = |why: &str| ProofEnd::Failed(why.into());
        assert_eq!(
            proof_ended(&run(
                Some(1),
                None,
                false,
                &[
                    "FAIL  count  sink: 2 packets",
                    "why  count  sink: 2 packets bound off the machine",
                    "(WebKit) a late word"
                ]
            )),
            failed("count  sink: 2 packets bound off the machine")
        );
        assert_eq!(
            proof_ended(&run(Some(1), None, false, &["no word of why"])),
            failed("the check ended with exit status 1")
        );
        assert_eq!(
            proof_ended(&run(None, Some(6), false, &[])),
            failed("the check was ended by signal 6")
        );
        assert_eq!(
            proof_ended(&run(Some(0), None, true, &["why  late"])),
            failed("the check ran past its deadline and was stopped")
        );
        assert_eq!(
            proof_ended(&run(Some(1), None, false, &["why    "])),
            failed("the check ended with exit status 1")
        );
        // The layout check's own end, which the proof passes on: its word
        // that everything held, and nothing less.
        for (ran, want) in [
            (
                run(Some(0), None, false, &["asked  a", "layout  21 things"]),
                Ok("layout  21 things"),
            ),
            (
                run(Some(0), None, false, &["asked  a"]),
                Err("the layout check ended with nothing asked"),
            ),
            (
                run(
                    Some(1),
                    None,
                    false,
                    &["asked  a", "why  this WPE calls b", "(GLib) a late word"],
                ),
                Err("this WPE calls b"),
            ),
            (
                run(None, Some(11), false, &["layout  21 things"]),
                Err("the layout check was ended by signal 11"),
            ),
            (
                run(None, Some(9), true, &["asked  a"]),
                Err("the layout check ran past its deadline and was stopped"),
            ),
        ] {
            let got = layout_ended(&ran);
            assert_eq!(got.as_deref().map_err(String::as_str), want, "{ran:?}");
        }
    }

    /// Each struct the layout check asks GLib or WPE for, as footplate has
    /// it and as each reading that must fail it.
    #[test]
    fn a_struct_read_otherwise_than_the_copy_fails_by_its_name() {
        let info = |data: &[usize], objects: &[usize], class_size, instance_size| Layout::Info {
            class_inits: data.to_vec(),
            instance_inits: objects.to_vec(),
            class_size,
            instance_size,
        };
        let query = |g_type, name: &str, class_size, instance_size, rest_untouched| {
            Layout::Query(QueryRead {
                g_type,
                name: name.into(),
                class_size,
                instance_size,
                rest_untouched,
            })
        };
        let error = |domain, code, message: &str| Layout::Error {
            domain,
            code,
            message: message.into(),
        };
        let mut table = vec![
            (
                "GLib's GTypeInfo",
                info(&[64], &[4096], 152, 48),
                vec![
                    info(&[], &[4096], 152, 48),
                    info(&[64, 64], &[4096], 152, 48),
                    info(&[0], &[4096], 152, 48),
                    info(&[64], &[], 152, 48),
                    info(&[64], &[4096, 4096], 152, 48),
                    info(&[64], &[8192], 152, 48),
                    info(&[64], &[4096], 136, 48),
                    info(&[64], &[4096], 152, 24),
                ],
            ),
            (
                "GLib's GTypeQuery",
                query(1024, "FootplateAsked", 152, 48, true),
                vec![
                    query(80, "FootplateAsked", 152, 48, true),
                    query(1024, "", 152, 48, true),
                    query(1024, "FootplateAsked", 48, 48, true),
                    query(1024, "FootplateAsked", 152, 152, true),
                    query(1024, "FootplateAsked", 152, 48, false),
                ],
            ),
            (
                "GLib's GError",
                error(7, 11, "footplate"),
                vec![
                    error(11, 11, "footplate"),
                    error(7, 7, "footplate"),
                    error(7, 11, ""),
                ],
            ),
        ];
        for (name, bytes) in [
            ("GLib's GObject", 24),
            ("GLib's GObjectClass", 136),
            ("WPE's WPEDisplayClass", 496),
            ("WPE's WPEViewClass", 464),
            ("WPE's WPEToplevelClass", 448),
            ("WPE's WPEInputMethodContextClass", 256),
        ] {
            table.push((
                name,
                Layout::Size(name, bytes),
                vec![Layout::Size(name, bytes - 8), Layout::Size(name, bytes + 8)],
            ));
        }
        for (name, have, others) in table {
            assert_eq!(struct_held(&have, &have), Ok(()));
            for read in others {
                assert_eq!(
                    struct_held(&read, &have),
                    Err(format!(
                        "{name} is laid out otherwise than footplate's copy"
                    )),
                    "{read:?}"
                );
            }
        }
    }

    #[test]
    fn a_slot_reached_otherwise_than_the_copy_has_it_fails_by_its_name() {
        let call = |at, words: [usize; 5]| Call { at, words };
        let args = [Arg::Pointer(1 << 40), Arg::Int(3), Arg::Int(-5)];
        // What a register holds above an int is not the int's.
        let minus = 0xdead_beef_0000_0000 | (-5i32 as u32 as usize);
        let right = call(144, [1 << 40, 3, minus, 77, 78]);
        for (slot, library) in [
            ("WPEViewClass.render_buffer", "WPE"),
            ("GObjectClass.constructed", "GLib"),
        ] {
            let held = |calls: &[Call]| slot_held(slot, 144, &args, calls);
            assert_eq!(held(std::slice::from_ref(&right)), Ok(()));
            for (case, calls) in [
                ("another place", vec![call(136, right.words)]),
                ("twice", vec![right.clone(), right.clone()]),
                (
                    "another as well",
                    vec![right.clone(), call(168, right.words)],
                ),
                ("not at all", vec![]),
                (
                    "another pointer",
                    vec![call(144, [(1 << 40) + 8, 3, minus, 0, 0])],
                ),
                (
                    "the pointer's low half alone",
                    vec![call(144, [0, 3, minus, 0, 0])],
                ),
                (
                    "two arguments changed over",
                    vec![call(144, [1 << 40, minus, 3, 0, 0])],
                ),
            ] {
                assert_eq!(
                    held(&calls),
                    Err(format!(
                        "this {library} calls {slot} otherwise than footplate's copy has it"
                    )),
                    "{case}"
                );
            }
        }
    }

    /// A slot filled in one of WPE's classes is one the layout check asks
    /// for, and it asks for no other: read from this file, as the window's
    /// icons are read from the sources.
    #[test]
    fn every_slot_footplate_fills_is_asked_of_wpe() {
        let mut class = "";
        let mut filled = Vec::new();
        for line in include_str!("wpe.rs").lines().map(str::trim) {
            if let Some((_, named)) = line.split_once("class as *mut Wpe") {
                class = named.split(')').next().unwrap_or_default();
            }
            let slot = line
                .strip_prefix("class.")
                .and_then(|rest| rest.split_once(" ="));
            if let Some((slot, _)) = slot {
                filled.push(format!("WPE{class}.{slot}"));
            }
        }
        let mut asked: Vec<String> = SLOTS.iter().map(|(slot, _)| slot.to_string()).collect();
        filled.sort();
        asked.sort();
        assert_eq!(filled, asked);
    }

    #[test]
    fn a_failed_page_check_is_read_from_what_became_of_it() {
        let sandbox = Some(CheckFault::Sandbox);
        let stopped = Some(CheckFault::Stopped);
        let missing = |library: &str| Some(CheckFault::Missing(library.into()));
        const GONE: &str = "footplate: the page check: WebKit's web process stopped";
        // What debian:sid's WPE 2.54.6 says with no libgles2, and under
        // docker's default profile, where bubblewrap gets no namespace.
        const NO_GLES: &str = "Couldn't open libGLESv2.so.2: libGLESv2.so.2: cannot open shared object file: No such file or directory";
        let no_namespace = [
            "bwrap: No permissions to create a new namespace, likely because the kernel does not allow non-privileged user namespaces. See <https://deb.li/bubblewrap> or <file:///usr/share/doc/bubblewrap/README.Debian.gz>.",
            "",
            "** (process:5856): ERROR **: 06:54:58.876: Connection: failed to receive credentials: Expecting to read a single byte for receiving credentials but read zero bytes",
        ];
        // (exit status, signal, past its deadline, its last lines, the fault).
        type Row<'a> = (
            Option<i32>,
            Option<i32>,
            bool,
            &'a [&'a str],
            Option<CheckFault>,
        );
        let rows: Vec<Row> = vec![
            (Some(0), None, false, &[], None),
            // A library it did without is no fault.
            (Some(0), None, false, &[NO_GLES], None),
            (
                Some(1),
                None,
                false,
                &[NO_GLES, GONE],
                missing("libGLESv2.so.2"),
            ),
            (None, Some(6), false, &no_namespace, sandbox),
            // The library is named also where WebKit then aborted.
            (
                None,
                Some(6),
                false,
                &[
                    "/usr/lib/a b/libstdc++.so.6: cannot open shared object file: No such file or directory",
                ],
                missing("libstdc++.so.6"),
            ),
            (Some(1), None, false, &[GONE], stopped.clone()),
            (None, Some(9), true, &[], stopped.clone()),
            (None, Some(11), false, &[], stopped.clone()),
            // No name a library has, or none at all.
            (
                Some(1),
                None,
                false,
                &["lib<b>.so.2: cannot open shared object file: No such file or directory"],
                stopped.clone(),
            ),
            (
                Some(1),
                None,
                false,
                &["/usr/lib/: cannot open shared object file: No such file or directory"],
                stopped,
            ),
        ];
        for (status, signal, timed_out, tail, want) in rows {
            let run = ChildRun {
                status,
                signal,
                timed_out,
                tail: tail.iter().map(|line| line.to_string()).collect(),
            };
            assert_eq!(check_fault(&run), want, "{run:?}");
        }
    }

    #[test]
    fn the_proof_s_line_is_the_list_s_entry() {
        assert_eq!(
            proved_wpe_line(
                "9f2c",
                "debian aarch64: libwpewebkit-2.0-1 2.54.5-1",
                "footplate-tqr5",
                2,
                1
            ),
            r#"    ProvedWpe { build: "9f2c", label: "debian aarch64: libwpewebkit-2.0-1 2.54.5-1", bead: "footplate-tqr5", link_connections: 2, link_proxy_connects: 1 },"#
        );
    }

    #[test]
    fn the_libraries_are_found_where_the_loader_mapped_them() {
        let maps = "\
5583a1e00000-5583a1e02000 r--p 00000000 103:02 1311 /usr/bin/footplate
7f10a0000000-7f10a4000000 r-xp 00400000 103:02 2048                       /usr/lib/libWPEWebKit-2.0.so.1.6.5
7f10a4000000-7f10a4100000 r-xp 00020000 103:02 2049                       /usr/lib/x86_64-linux-gnu/lib soup.so
7f10a5000000-7f10a5100000 rw-p 00000000 00:00 0                          [heap]
7f10a6000000-7f10a6100000 rw-p 00000000 00:00 0
";
        assert_eq!(
            mapped_path(maps, 0x7f10a0001234),
            Some(PathBuf::from("/usr/lib/libWPEWebKit-2.0.so.1.6.5"))
        );
        // A path with a space keeps it.
        assert_eq!(
            mapped_path(maps, 0x7f10a4000000),
            Some(PathBuf::from("/usr/lib/x86_64-linux-gnu/lib soup.so"))
        );
        // The end is not in the range; a mapping of no file is none.
        assert_eq!(mapped_path(maps, 0x7f10a4100000), None);
        assert_eq!(mapped_path(maps, 0x7f10a5000010), None);
        assert_eq!(mapped_path(maps, 0x7f10a6000010), None);
        assert_eq!(mapped_path(maps, 0x10), None);
    }

    #[test]
    fn the_programs_webkit_starts_are_where_it_was_built_to_start_them() {
        let library = b"\x7fELF\0bwrap\0--ro-bind\0/opt/wk/bin/bwrap\0/usr/bin/xdg-dbus-proxy\0/x/bwrap-not\0";
        assert_eq!(
            built_path(library, "bwrap"),
            PathBuf::from("/opt/wk/bin/bwrap")
        );
        assert_eq!(
            built_path(library, "xdg-dbus-proxy"),
            PathBuf::from("/usr/bin/xdg-dbus-proxy")
        );
        // A string with a space or a relative one is no path; none found is
        // the usual place.
        let library = b"\0/usr/my bin/bwrap\0bin/bwrap\0";
        assert_eq!(
            built_path(library, "bwrap"),
            PathBuf::from("/usr/bin/bwrap")
        );
        assert_eq!(
            built_path(b"", "xdg-dbus-proxy"),
            PathBuf::from("/usr/bin/xdg-dbus-proxy")
        );
        // The processes' folder, among the library's other strings: Arch's
        // and Debian's beside the library, openSUSE's in libexec. The bundle's
        // folder is a string too, but the processes are not in it.
        for folder in [
            "/usr/lib/wpe-webkit-2.0",
            "/usr/lib/aarch64-linux-gnu/wpe-webkit-2.0",
            "/usr/libexec/libWPEWebKit-2_0-1",
        ] {
            let library = format!(
                "\x7fELF\0/usr/share\0{folder}/injected-bundle\0wpe-webkit-2.0\0{folder}\0/usr/bin/bwrap\0"
            );
            assert_eq!(
                built_folder(library.as_bytes(), |asked| asked == Path::new(folder)),
                Some(PathBuf::from(folder)),
                "{folder}"
            );
        }
        // The first of two is taken; a library that names no folder with
        // them has none, and only a whole absolute path is asked about.
        let library = b"\0/usr/a\0/usr/b\0usr/c\0/usr/my d\0";
        assert_eq!(
            built_folder(library, |_| true),
            Some(PathBuf::from("/usr/a"))
        );
        let asked = std::cell::RefCell::new(Vec::new());
        let none = built_folder(library, |folder| {
            asked.borrow_mut().push(folder.to_path_buf());
            false
        });
        assert_eq!(none, None);
        assert_eq!(
            asked.into_inner(),
            [PathBuf::from("/usr/a"), PathBuf::from("/usr/b")]
        );
    }

    #[test]
    fn the_system_s_id_and_the_sandbox_variable_are_read_as_written() {
        for (text, id) in [
            ("NAME=\"Arch Linux\"\nID=arch\nBUILD_ID=rolling\n", "arch"),
            (
                "PRETTY_NAME=\"Debian GNU/Linux 13\"\nID=\"debian\"\n",
                "debian",
            ),
            ("ID_LIKE=debian\nID='ubuntu'\n", "ubuntu"),
            ("NAME=x\n", ""),
            ("", ""),
        ] {
            assert_eq!(os_id(text), id, "{text:?}");
        }
        assert!(!sandbox_off(None));
        assert!(sandbox_off(Some("1".as_ref())));
        assert!(sandbox_off(Some("".as_ref())));
        assert!(sandbox_off(Some("0".as_ref())));
        assert!(!inspector_on([None, None]));
        assert!(inspector_on([Some("127.0.0.1:9222".as_ref()), None]));
        assert!(inspector_on([None, Some("".as_ref())]));
    }

    #[test]
    fn the_log_says_what_was_read() {
        assert_eq!(
            found_line(None),
            "no WPE WebKit (libWPEWebKit-2.0.so.1 did not open)"
        );
        let found = Found {
            version: "2.54.5".into(),
            platform: true,
            os: "arch".into(),
            sandbox_off: false,
            inspector: false,
            hash: Some("ab12".into()),
        };
        assert_eq!(
            found_line(Some(&found)),
            "WPE WebKit 2.54.5, WPEPlatform yes, os arch, sandbox on, inspector off, build ab12"
        );
        let found = Found {
            platform: false,
            os: String::new(),
            sandbox_off: true,
            inspector: true,
            hash: None,
            ..found
        };
        assert_eq!(
            found_line(Some(&found)),
            "WPE WebKit 2.54.5, WPEPlatform no, os unknown, sandbox off, inspector on, build not hashed"
        );
    }

    #[test]
    fn a_key_is_its_xkb_keysym_and_the_wheel_wpe_s_delta() {
        for (key, typed, sym) in [
            ("enter", None, Some(0xff0d)),
            ("escape", None, Some(0xff1b)),
            ("backspace", None, Some(0xff08)),
            ("pagedown", None, Some(0xff56)),
            ("space", Some(" "), Some(0x20)),
            ("f1", None, Some(0xffbe)),
            ("f24", None, Some(0xffd5)),
            ("f25", None, None),
            ("a", Some("A"), Some(0x41)),
            ("a", None, Some(0x61)),
            ("udiaeresis", Some("ü"), Some(0xfc)),
            ("x", Some("ж"), Some(0x0100_0436)),
            ("x", Some("😀"), Some(0x0101_f600)),
            ("tab", Some("\t"), Some(0xff09)),
            ("unknown", None, None),
            ("x", Some("\u{7}"), None),
            ("x", Some("ab"), Some(0x78)),
        ] {
            assert_eq!(keysym(key, typed), sym, "{key} {typed:?}");
        }
        // gpui's pixels go precise at what WebKit multiplies back; its lines
        // go as notches, three to one.
        assert_eq!(scroll(true, 5., -10.), (2., -4., true));
        assert_eq!(scroll(false, 0., 3.), (0., 1., false));
        assert_eq!(button_modifier(BUTTON_SECONDARY), MODIFIER_BUTTON3);
        assert_eq!(button_modifier(8), 0);
    }

    /// The keys WebKit copies, cuts and pastes on, by its own table, and
    /// none with another modifier held: a button held is no modifier.
    #[test]
    fn the_clipboard_s_keys_are_webkit_s() {
        const CTRL: u32 = MODIFIER_CONTROL;
        const SHIFT: u32 = MODIFIER_SHIFT;
        for (keysym, modifiers, clip) in [
            (0x63, CTRL, Some(ClipKey::Copy)),
            (0x43, CTRL, Some(ClipKey::Copy)),
            (0x63, CTRL | MODIFIER_BUTTON1, Some(ClipKey::Copy)),
            (0x78, CTRL, Some(ClipKey::Copy)),
            (0xff63, CTRL, Some(ClipKey::Copy)),
            (0xffff, SHIFT, Some(ClipKey::Copy)),
            (0x76, CTRL, Some(ClipKey::Paste)),
            (0x56, CTRL | SHIFT, Some(ClipKey::Paste)),
            (0xff63, SHIFT, Some(ClipKey::Paste)),
            (0x63, 0, None),
            (0x63, CTRL | SHIFT, None),
            (0x63, CTRL | MODIFIER_ALT, None),
            (0x63, MODIFIER_META, None),
            (0x78, CTRL | SHIFT, None),
            (0x76, CTRL | MODIFIER_ALT, None),
            (0xffff, 0, None),
            (0xff63, 0, None),
            (0x61, CTRL, None),
        ] {
            assert_eq!(
                clip_key(keysym, modifiers),
                clip,
                "{keysym:#x} {modifiers:#b}"
            );
        }
    }

    /// A change of the page's clipboard is carried only while a copy key
    /// it was handed is handled: not before one, not after another key,
    /// not past the hold, not twice, and not footplate's own fill; a
    /// change with no text waits for the one with text.
    #[test]
    fn only_a_copy_the_person_s_key_asked_for_is_carried() {
        const CTRL: u32 = MODIFIER_CONTROL;
        let start = std::time::Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut watch = CopyWatch::default();
        // A script's copy with no key: nothing.
        assert_eq!(watch.changed(1, true, at(0)), None);
        // The copy key, then the page's write: carried to its view, once.
        watch.key_down(7, 0x63, CTRL, 1, at(10));
        assert_eq!(watch.changed(2, true, at(30)), Some(7));
        assert_eq!(watch.changed(3, true, at(40)), None);
        // A cut is a copy; a clear before the write waits for the write.
        watch.key_down(7, 0x78, CTRL, 3, at(50));
        assert_eq!(watch.changed(4, false, at(60)), None);
        assert_eq!(watch.changed(5, true, at(70)), Some(7));
        // Past the hold, the change is a script's.
        watch.key_down(7, 0x63, CTRL, 5, at(100));
        let late = 100 + COPY_HOLD.as_millis() as u64 + 1;
        assert_eq!(watch.changed(6, true, at(late)), None);
        assert_eq!(watch.changed(7, true, at(late + 1)), None);
        // Another key after the copy key ends what it armed.
        watch.key_down(7, 0x63, CTRL, 7, at(2000));
        watch.key_down(7, 0x61, 0, 7, at(2010));
        assert_eq!(watch.changed(8, true, at(2020)), None);
        // footplate's own fill for a paste is never carried.
        watch.key_down(7, 0x63, CTRL, 8, at(3000));
        watch.disarm();
        assert_eq!(watch.changed(9, true, at(3010)), None);
        // A count that did not move carries nothing.
        watch.key_down(7, 0x63, CTRL, 9, at(4000));
        assert_eq!(watch.changed(9, true, at(4010)), None);
    }

    /// WebKit hears a composition begin, change and end in its signals'
    /// order.
    #[test]
    fn the_text_in_progress_is_told_in_webkit_s_signals() {
        assert!(preedit_signals(false, false).is_empty());
        assert_eq!(
            preedit_signals(false, true),
            [c"preedit-started", c"preedit-changed"]
        );
        assert_eq!(preedit_signals(true, true), [c"preedit-changed"]);
        assert_eq!(
            preedit_signals(true, false),
            [c"preedit-changed", c"preedit-finished"]
        );
    }

    #[test]
    fn a_frame_is_packed_out_of_wpe_s_rows_and_refused_where_its_memory_is_short() {
        // Two pixels a row, rows of 12 bytes: the last 4 of each are WPE's.
        let memory: Vec<u8> = (0..36).collect();
        let packed_rows = packed(&memory, 12, 2, 3).unwrap();
        assert_eq!(
            packed_rows,
            [&memory[0..8], &memory[12..20], &memory[24..32]].concat()
        );
        // Rows with no gap are the memory itself; the last row needs no
        // stride past it.
        assert_eq!(packed(&memory[..32], 12, 2, 3), Some(packed_rows));
        assert_eq!(packed(&memory, 8, 2, 4), Some(memory[..32].to_vec()));
        // Short memory, or rows narrower than the frame, are no frame.
        assert_eq!(packed(&memory[..31], 12, 2, 3), None);
        assert_eq!(packed(&memory, 7, 2, 3), None);
        assert_eq!(packed(&memory, usize::MAX, 2, 3), None);
        // An empty frame is empty.
        assert_eq!(packed(&[], 0, 0, 0), Some(Vec::new()));
        assert_eq!(packed(&[], 8, 2, 0), Some(Vec::new()));
    }

    #[test]
    fn only_the_page_s_first_load_and_its_own_document_are_used() {
        use crate::webview::{Cage, PAGE_URL};
        let cage = Cage::PAGE;
        let mut loaded = false;
        // Before the page loaded, an address a script set is asked about,
        // and the page is still not loaded.
        assert_eq!(
            decide(
                &cage,
                Policy::Navigation,
                "https://example.com/",
                &mut loaded
            ),
            Decision::Ask("https://example.com/".into())
        );
        assert!(!loaded);
        // A new window is never the first load, even of the page.
        assert_eq!(
            decide(&cage, Policy::NewWindow, PAGE_URL, &mut loaded),
            Decision::Ignore
        );
        assert!(!loaded);
        assert_eq!(
            decide(&cage, Policy::Navigation, PAGE_URL, &mut loaded),
            Decision::Use
        );
        assert!(loaded);
        // Once loaded, the page's own address again is refused.
        assert_eq!(
            decide(&cage, Policy::Navigation, PAGE_URL, &mut loaded),
            Decision::Ignore
        );
        for (url, decided) in [
            (
                "https://example.com/?a=b",
                Decision::Ask("https://example.com/?a=b".into()),
            ),
            (
                "mailto:jo@example.com",
                Decision::Ask("mailto:jo@example.com".into()),
            ),
            ("data:application/octet-stream,x", Decision::Ignore),
            ("javascript:alert(1)", Decision::Ignore),
            ("file:///etc/passwd", Decision::Ignore),
            ("yardr-page://page/other", Decision::Ignore),
        ] {
            for policy in [Policy::Navigation, Policy::NewWindow] {
                assert_eq!(
                    decide(&cage, policy, url, &mut loaded),
                    decided,
                    "{url} {policy:?}"
                );
            }
        }
        assert!(loaded);
        // A response is used for the page's own document alone: no part of
        // it becomes a download.
        for loaded_now in [false, true] {
            let mut loaded = loaded_now;
            assert_eq!(
                decide(
                    &cage,
                    Policy::Response {
                        main_resource: true
                    },
                    "",
                    &mut loaded
                ),
                Decision::Use
            );
            assert_eq!(
                decide(
                    &cage,
                    Policy::Response {
                        main_resource: false
                    },
                    "",
                    &mut loaded
                ),
                Decision::Ignore
            );
            assert_eq!(loaded, loaded_now);
        }
    }

    // Unix alone: the folders are Linux's, and on Windows `/run/user/1000`
    // has no drive, so it is no absolute path and the rule takes none.
    #[cfg(unix)]
    #[test]
    fn the_rules_compile_in_the_runtime_folder_and_the_proxy_is_loopback() {
        let some = |dir: &str| Some(std::ffi::OsString::from(dir));
        assert_eq!(
            rules_folder(some("/run/user/1000"), some("/c"), some("/home/jo")),
            Some(PathBuf::from("/run/user/1000/footplate/content-rules"))
        );
        // A relative folder is none, and the next is taken.
        assert_eq!(
            rules_folder(some("run"), some("/home/jo/.cache"), some("/home/jo")),
            Some(PathBuf::from("/home/jo/.cache/footplate/content-rules"))
        );
        assert_eq!(
            rules_folder(None, some(""), some("/home/jo")),
            Some(PathBuf::from("/home/jo/.cache/footplate/content-rules"))
        );
        assert_eq!(rules_folder(None, None, some("jo")), None);
        assert_eq!(rules_folder(None, None, None), None);
        assert_eq!(proxy_uri(41234), "http://127.0.0.1:41234");
    }

    #[test]
    fn a_child_s_end_is_said_with_its_last_lines() {
        let lines: Vec<String> = (1..=30).map(|n| n.to_string()).collect();
        assert_eq!(tail(&lines, 20), lines[10..].to_vec());
        assert_eq!(tail(&lines[..3], 20), lines[..3].to_vec());
        assert!(tail(&[], 20).is_empty());
        let mut kept = std::collections::VecDeque::new();
        for line in &lines {
            keep_tail(&mut kept, line.clone(), 20);
        }
        keep_tail(&mut kept, "unused".into(), 0);
        assert_eq!(kept.into_iter().collect::<Vec<_>>(), tail(&lines, 20));
        let run = |status, signal, timed_out, tail: &[&str]| ChildRun {
            status,
            signal,
            timed_out,
            tail: tail.iter().map(|line| line.to_string()).collect(),
        };
        assert!(run(Some(0), None, false, &["ok"]).passed());
        assert_eq!(
            run(Some(0), None, false, &["ok"]).line("the check"),
            "the check passed"
        );
        assert!(!run(Some(0), None, true, &[]).passed());
        assert_eq!(
            run(Some(0), None, true, &[]).line("the check"),
            "the check ran past its deadline and was stopped"
        );
        assert_eq!(
            run(Some(1), None, false, &["a", "b"]).line("the check"),
            "the check failed, exit status 1; it said: a | b"
        );
        assert_eq!(
            run(None, Some(6), false, &[]).line("the check"),
            "the check failed, ended by signal 6"
        );
        assert!(!run(None, Some(6), false, &[]).passed());
    }

    // The child is a shell, which Windows has none of.
    #[cfg(unix)]
    #[test]
    fn a_child_is_run_to_its_end_or_its_deadline_and_never_waited_for_past_it() {
        let sh = Path::new("/bin/sh");
        let long = Duration::from_secs(20);
        let ran = run_child(sh, &["-c", "echo one; echo two >&2; exit 3"], long).unwrap();
        assert_eq!(
            (ran.status, ran.signal, ran.timed_out),
            (Some(3), None, false)
        );
        let mut said = ran.tail.clone();
        said.sort();
        assert_eq!(said, ["one", "two"]);
        assert!(!ran.passed());
        // An abort, as WebKit's where its sandbox cannot start.
        let ran = run_child(sh, &["-c", "kill -ABRT $$"], long).unwrap();
        assert_eq!((ran.status, ran.signal), (None, Some(libc::SIGABRT)));
        // The last lines alone.
        let ran = run_child(
            sh,
            &[
                "-c",
                "i=1; while [ $i -le 10000 ]; do echo $i; i=$((i+1)); done",
            ],
            long,
        )
        .unwrap();
        assert!(ran.passed());
        assert_eq!(ran.tail.len(), TAIL_LINES);
        assert_eq!(ran.tail.last().map(String::as_str), Some("10000"));
        // A child past its deadline is stopped, with what it started.
        let start = std::time::Instant::now();
        let ran = run_child(
            sh,
            &["-c", "echo started; sleep 30"],
            Duration::from_millis(300),
        )
        .unwrap();
        assert!(ran.timed_out, "{ran:?}");
        assert!(!ran.passed());
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            start.elapsed()
        );
        // One that ended is not waited on for what it left holding its
        // output, as WebKit's processes may.
        let start = std::time::Instant::now();
        let ran = run_child(sh, &["-c", "sleep 5 & echo done"], long).unwrap();
        assert!(ran.passed());
        assert_eq!(ran.tail, ["done"]);
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "{:?}",
            start.elapsed()
        );
    }
}
