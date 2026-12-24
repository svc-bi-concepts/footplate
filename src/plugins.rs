//! The signed Lines catalog and package format shared by Settings and
//! the install proofs. A package must match its signed catalog entry
//! before any of its files are expanded.

use crate::{api::Address, fetch};
use serde::Deserialize;
use std::{
    collections::HashSet,
    env,
    fs::{self, File},
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tempfile::{NamedTempFile, TempDir};

pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const RELEASE: &str = "RWSzUPGBbv7MDqH+nnbNmYdOm20UTkuk7eC5e6XuVtYRwZtaEZRlV/WB";
pub(crate) const MAX: u64 = 25 * 1024 * 1024;
const INDEX: u64 = 256 * 1024;
const SIGNATURE: u64 = 8192;
pub(crate) const UNPACKED: u64 = 128 * 1024 * 1024;
pub(crate) const FILES: usize = 512;
pub(crate) const RENDER: &str = "Render.app/Contents/MacOS/render";

fn key() -> &'static str {
    #[cfg(debug_assertions)]
    if let Some(k) = option_env!("FOOTPLATE_DEMO_PLUGIN_KEY") {
        return k;
    }
    RELEASE
}

#[cfg(not(target_os = "linux"))]
const NO_LAUNCHER: &str = "This build has no launcher for views on this system";

#[cfg(any(target_os = "linux", test, all(debug_assertions, unix)))]
const NAMESPACES_REFUSED: &str =
    "Views need bubblewrap 0.8 or later and permission to create user namespaces";

/// Only opening the view needs a launcher. Its signed package can still
/// be inspected, installed and managed.
pub fn supported() -> std::result::Result<(), &'static str> {
    #[cfg(all(debug_assertions, unix))]
    if crate::shot::view_refused() {
        return Err(NAMESPACES_REFUSED);
    }
    #[cfg(target_os = "linux")]
    return linux::supported();
    #[cfg(not(target_os = "linux"))]
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Ok(())
    } else {
        Err(NO_LAUNCHER)
    }
}

#[cfg(target_os = "macos")]
use crate::view_cage::View;
#[cfg(not(target_os = "macos"))]
pub(crate) struct View {
    pub child: std::process::Child,
    #[cfg(target_os = "linux")]
    _stage: Stage,
}

#[cfg(target_os = "linux")]
impl Drop for View {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(crate) fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    if !path.symlink_metadata()?.is_file() {
        return Err("Choose a regular package file.".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("The file is too large.".into());
    }
    Ok(bytes)
}

const NO_CATALOG: &str = "the list of views could not be read. Install From File… still works";

fn not_installed(label: &str) -> String {
    format!("{label} was not installed")
}

fn fetch_error(refusal: &fetch::Refusal, then: &str) -> String {
    format!("{}, so {then}.", refusal.cause())
}

fn get(name: &str, limit: u64, then: &str) -> Result<Vec<u8>> {
    #[cfg(debug_assertions)]
    if option_env!("FOOTPLATE_DEMO_PLUGIN_KEY").is_some() {
        return read(
            &env::current_exe()?.with_file_name("catalog").join(name),
            limit,
        );
    }
    if cfg!(test) {
        return Err("No network in tests".into());
    }
    let site = Address::parse(fetch::SITE)?;
    fetch::get(&site, &format!("/footplate/plugins/v1/{name}"), limit)
        .map_err(|refusal| fetch_error(&refusal, then).into())
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    manifest: u32,
    api: String,
    pub id: String,
    pub version: String,
    pub label: String,
    pub description: String,
    pub icon: String,
    permissions: Vec<String>,
}

impl Manifest {
    pub(crate) fn allows(&self, capability: &str) -> bool {
        self.permissions.iter().any(|p| p == capability)
    }

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn profile(&self) -> &'static str {
        if self.allows("gpu") { "gpu" } else { "cpu" }
    }

    pub fn newer_than(&self, old: &Self) -> bool {
        semver::Version::parse(&self.version).unwrap()
            > semver::Version::parse(&old.version).unwrap()
    }
    pub(crate) fn valid(&self) -> bool {
        let base = ["rail.view", "selection.read", "lines.read", "beads.read"];
        self.manifest == 1
            && self.api == "lines-v1"
            && (1..=48).contains(&self.id.len())
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !matches!(self.id.as_str(), "chat" | "decisions" | "timetable")
            && matches!(self.icon.as_str(), "cabin" | "track")
            && !self.label.trim().is_empty()
            && self.label.chars().count() <= 12
            && self.description.len() <= 256
            && !self.description.trim().is_empty()
            && !self
                .label
                .chars()
                .chain(self.description.chars())
                .any(char::is_control)
            && semver::Version::parse(&self.version)
                .is_ok_and(|v| v.pre.is_empty() && v.build.is_empty())
            && base.iter().all(|p| self.allows(p))
            && self
                .permissions
                .iter()
                .all(|p| base.contains(&p.as_str()) || matches!(p.as_str(), "beads.open" | "gpu"))
            && self.permissions.iter().collect::<HashSet<_>>().len() == self.permissions.len()
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub view: Manifest,
    platform: String,
    pub size: u64,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    catalog: u32,
    entries: Vec<Entry>,
}

/// Whether a catalog's platform is this system's. Rust's `ARCH` on Apple
/// silicon is `aarch64`, which B1's packages carry.
fn compatible(platform: &str, os: &str, arch: &str) -> bool {
    match os {
        "linux" => platform == format!("{os}-{arch}"),
        "macos" => arch == "aarch64" && platform == "macos-aarch64",
        _ => false,
    }
}

fn verify(data: &[u8], sig: &[u8], pin: &str) -> Result<Vec<Entry>> {
    use minisign_verify::{PublicKey, Signature};
    let signature =
        Signature::decode(std::str::from_utf8(sig)?).map_err(|_| "Invalid view signature.")?;
    PublicKey::from_base64(pin)?
        .verify(data, &signature, false)
        .map_err(|_| "Could not verify the view signature.")?;
    let c: Catalog = serde_json::from_slice(data)?;
    let mut seen = HashSet::new();
    if c.catalog != 1
        || c.entries.iter().any(|e| {
            !e.view.valid()
                || !seen.insert((&e.view.id, &e.platform))
                || !(1..=MAX).contains(&e.size)
                || e.sha256.len() != 64
                || !e
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    {
        return Err("Invalid catalog or unsupported view API.".into());
    }
    Ok(c.entries)
}

pub fn available() -> Result<Vec<Entry>> {
    let list = verify(
        &get("catalog.json", INDEX, NO_CATALOG)?,
        &get("catalog.json.minisig", SIGNATURE, NO_CATALOG)?,
        key(),
    )?;
    Ok(list
        .into_iter()
        .filter(|e| compatible(&e.platform, env::consts::OS, env::consts::ARCH))
        .collect())
}

/// The envelope: a magic, two lengths and the entry's index (LE u32), the
/// exact catalog, its detached signature, then the ZIP that entry names.
/// Listing installed views only reads this signed header.
fn header(mut file: impl Read, total: u64, pin: &str, os: &str, arch: &str) -> Result<Entry> {
    let mut head = [0; 20];
    if total < 20 {
        return Err("Invalid .fpview package.".into());
    }
    file.read_exact(&mut head)?;
    let number = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap()) as u64;
    let (n, s, i) = (number(8), number(12), number(16));
    if &head[..8] != b"FPLVIEW1" || total > MAX || n > INDEX || s > SIGNATURE || n + s + 20 >= total
    {
        return Err("Invalid .fpview package.".into());
    }
    let mut proof = vec![0; (n + s) as usize];
    file.read_exact(&mut proof)?;
    let (data, sig) = proof.split_at(n as usize);
    let e = verify(data, sig, pin)?
        .into_iter()
        .nth(i as usize)
        .ok_or("Missing view entry.")?;
    if !compatible(&e.platform, os, arch) {
        return Err("This view is for another platform.".into());
    }
    if n + s + 20 + e.size != total {
        return Err("Incomplete view package.".into());
    }
    Ok(e)
}

/// Check the payload too, before any use of the ZIP.
pub(crate) fn checked<'a>(
    bytes: &'a [u8],
    pin: &str,
    os: &str,
    arch: &str,
) -> Result<(Entry, &'a [u8])> {
    let e = header(bytes, bytes.len() as u64, pin, os, arch)?;
    let zip = &bytes[bytes.len() - e.size as usize..];
    if fetch::sha256(zip) != e.sha256 {
        return Err("View checksum mismatch.".into());
    }
    Ok((e, zip))
}

pub fn inspect(path: &Path) -> Result<Entry> {
    Ok(checked(&read(path, MAX)?, key(), env::consts::OS, env::consts::ARCH)?.0)
}

/// The names a package may hold. Linux's are the executable and its
/// assets. The Mac's are the manifest and the one bundle, whose assets
/// live inside it so that its code signature seals them.
pub(crate) fn safe_name(name: &str, os: &str) -> bool {
    let shape = match os {
        "linux" => matches!(name, "render" | "view.json") || name.starts_with("assets/"),
        "macos" => name == "view.json" || name.starts_with("Render.app/Contents/"),
        _ => false,
    };
    shape
        && !name.contains(['\\', '\0', ':'])
        && name.split('/').all(|p| !matches!(p, "" | "." | ".."))
}

/// Only the view's executable runs.
#[cfg(any(unix, test))]
pub(crate) fn mode(name: &str) -> u32 {
    match name {
        RENDER => 0o755,
        "render" => 0o700,
        _ => 0o644,
    }
}

/// Expands a view package's ZIP into `dir`, which must be empty. Only
/// regular files are taken, so no symbolic link, and so no framework, can
/// come in. The manifest must be the catalog's.
pub(crate) fn expand(dir: &Path, zip: &[u8], view: &Manifest, os: &str) -> Result<()> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip))?;
    if archive.len() > FILES {
        return Err("Too many view files.".into());
    }
    let mut left = UNPACKED;
    for i in 0..archive.len() {
        let file = archive.by_index(i)?;
        let name = file.name()?.into_owned();
        if !safe_name(&name, os) || file.unix_mode().is_some_and(|m| m & 0o170000 != 0o100000) {
            return Err("Unexpected path or file type in view.".into());
        }
        let path = dir.join(&name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut output = File::create_new(&path)?;
        let n = io::copy(&mut file.take(left + 1), &mut output)?;
        left = left
            .checked_sub(n)
            .ok_or("View exceeds unpacked size limit.")?;
        #[cfg(unix)]
        fs::set_permissions(
            &path,
            std::os::unix::fs::PermissionsExt::from_mode(mode(&name)),
        )?;
    }
    let manifest: Manifest = serde_json::from_slice(&read(&dir.join("view.json"), 4096)?)?;
    let executable = if os == "macos" { RENDER } else { "render" };
    if &manifest != view || !dir.join(executable).is_file() {
        return Err("View contents differ from the catalog.".into());
    }
    Ok(())
}

// On forced exit the worker cannot run TempDir's destructor. Reclaim
// abandoned staging directories on the next change or launch. Only our
// marked directories qualify. Other Footplate windows hold their own leases.
pub struct Stage {
    _dir: TempDir,
    _lease: FileLock,
}

fn reclaim(root: &Path) -> Result<()> {
    for item in fs::read_dir(root)?.flatten() {
        if item.file_name().to_string_lossy().starts_with(".stage-")
            && item.file_type().is_ok_and(|t| t.is_dir())
            && let Ok(lease) = File::options().write(true).open(item.path().join(".lease"))
            && lease.try_lock().is_ok()
        {
            let _ = fs::remove_dir_all(item.path());
        }
    }
    Ok(())
}

fn unpack(root: &Path, zip: &[u8], view: &Manifest, os: &str) -> Result<Stage> {
    let guard = lock(root)?;
    reclaim(root)?;
    let dir = tempfile::Builder::new()
        .prefix(".stage-")
        .tempdir_in(root)?;
    let lease = File::create_new(dir.path().join(".lease"))?;
    lease.try_lock()?;
    let lease = FileLock(lease);
    drop(guard);
    expand(dir.path(), zip, view, os)?;
    Ok(Stage {
        _dir: dir,
        _lease: lease,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub struct Plugin {
    pub entry: Entry,
    pub enabled: bool,
    path: PathBuf,
    #[cfg(test)]
    launch_refusal: Option<&'static str>,
}

impl std::ops::Deref for Plugin {
    type Target = Manifest;
    fn deref(&self) -> &Manifest {
        &self.entry.view
    }
}

fn root() -> Result<PathBuf> {
    if cfg!(test) {
        return Err("Use a temporary plugin store in tests".into());
    }
    let absolute = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let data = match env::consts::OS {
        "macos" => absolute("HOME").map(|p| p.join("Library/Application Support")),
        "windows" => absolute("LOCALAPPDATA"),
        _ => absolute("XDG_DATA_HOME").or_else(|| absolute("HOME").map(|p| p.join(".local/share"))),
    }
    .ok_or("Cannot find the view directory.")?;
    Ok(data.join("footplate/plugins/v1"))
}

/// The same trust and platform checks apply to a listing, a replacement
/// and a change. Tests use a discarded key and the fixtures' target.
#[derive(Clone, Copy)]
struct Packages<'a> {
    pin: &'a str,
    os: &'static str,
    arch: &'static str,
}

fn packages() -> Packages<'static> {
    Packages {
        pin: key(),
        os: env::consts::OS,
        arch: env::consts::ARCH,
    }
}

impl Packages<'_> {
    fn installed_at(self, path: &Path) -> Result<Plugin> {
        let meta = path.symlink_metadata()?;
        if !meta.is_file() {
            return Err("Expected a regular view file.".into());
        }
        let entry = header(File::open(path)?, meta.len(), self.pin, self.os, self.arch)?;
        if path.file_stem() != Some(entry.view.id.as_ref()) {
            return Err("Incorrect view filename.".into());
        }
        Ok(Plugin {
            enabled: !path.with_extension("disabled").try_exists()?,
            entry,
            path: path.into(),
            #[cfg(test)]
            launch_refusal: None,
        })
    }

    fn installed(self, root: &Path) -> Vec<Arc<Plugin>> {
        let mut views = vec![];
        if let Ok(dir) = fs::read_dir(root) {
            for item in dir.flatten() {
                let path = item.path();
                if path.extension() == Some("fpview".as_ref())
                    && let Ok(p) = self.installed_at(&path)
                {
                    views.push(Arc::new(p));
                }
            }
        }
        views.sort_by(|a, b| a.id.cmp(&b.id));
        views
    }

    fn store(self, dir: &Path, bytes: &[u8], expected: &Entry) -> Result<()> {
        let (e, zip) = checked(bytes, self.pin, self.os, self.arch)?;
        if &e != expected {
            return Err("The package changed. Check again.".into());
        }
        if self.os != "macos" {
            unpack(dir, zip, &e.view, self.os)?;
        }
        let _lock = lock(dir)?;
        let path = dir.join(format!("{}.fpview", e.view.id));
        if path.try_exists()? && !e.view.newer_than(&self.installed_at(&path)?.entry.view) {
            return Err("Only a newer version can replace this view.".into());
        }
        let mut tmp = NamedTempFile::new_in(dir)?;
        tmp.write_all(bytes)?;
        tmp.as_file().sync_all()?;
        #[cfg(target_os = "macos")]
        if self.os == "macos" {
            return crate::view_install::install(&path, tmp, zip, &e.view);
        }
        tmp.persist(path)?;
        Ok(())
    }
}

pub fn installed() -> Vec<Arc<Plugin>> {
    root()
        .map(|dir| packages().installed(&dir))
        .unwrap_or_default()
}

/// How long a change of the views waits for the lock: another window may hold
/// it for a moment.
const LOCK_WAIT: Duration = Duration::from_millis(500);

// A lock held on a file: the views lock, or a stage's lease.
#[derive(Debug)]
struct FileLock(File);

impl Drop for FileLock {
    fn drop(&mut self) {
        // A child forked by another thread can keep the file open until
        // exec. Release the lock even while that descriptor still exists.
        let _ = self.0.unlock();
    }
}

fn lock(dir: &Path) -> Result<FileLock> {
    fs::create_dir_all(dir)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".lock"))?;
    let start = Instant::now();
    while let Err(why) = file.try_lock() {
        if let fs::TryLockError::Error(why) = why {
            return Err(why.into());
        }
        if start.elapsed() >= LOCK_WAIT {
            return Err("Another window is changing views. Try again.".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(FileLock(file))
}

pub fn install(e: &Entry, local: Option<&Path>) -> Result<()> {
    let bytes = if let Some(path) = local {
        read(path, MAX)?
    } else {
        get(
            &format!("{}-{}-{}.fpview", e.view.id, e.view.version, e.platform),
            MAX,
            &not_installed(&e.view.label),
        )?
    };
    packages().store(&root()?, &bytes, e)
}

// The proof supplies its own signing key and directory. Keep both local
// to this install and its launches, including the second payload check.
#[cfg(target_os = "linux")]
pub(crate) fn proof_install<'a>(
    dir: &Path,
    bytes: &[u8],
    entry: &Entry,
    pin: &'a str,
) -> Result<impl Fn() -> Result<View> + 'a> {
    let source = Packages { pin, ..packages() };
    source.store(dir, bytes, entry)?;
    let plugin = source.installed_at(&dir.join(format!("{}.fpview", entry.view.id)))?;
    Ok(move || plugin.launch_from(source, || false))
}

#[cfg(target_os = "linux")]
impl View {
    pub(crate) fn stage(&self) -> &Path {
        self._stage._dir.path()
    }
}

impl Plugin {
    // None removes the package. A disabled marker survives updates.
    fn change_at(&self, enabled: Option<bool>, source: Packages<'_>) -> Result<()> {
        let _lock = lock(self.path.parent().unwrap())?;
        if source.installed_at(&self.path)?.entry != self.entry {
            return Err("The view changed. Check again.".into());
        }
        let marker = self.path.with_extension("disabled");
        if enabled == Some(false) {
            File::create_new(marker)?;
        } else {
            if enabled.is_none() {
                #[cfg(target_os = "macos")]
                if source.os == "macos" {
                    crate::view_install::remove(&self.path, self)?;
                }
                fs::remove_file(&self.path)?;
                reclaim(self.path.parent().unwrap())?;
            }
            if marker.try_exists()? {
                fs::remove_file(marker)?;
            }
        }
        Ok(())
    }

    pub fn change(&self, enabled: Option<bool>) -> Result<()> {
        self.change_at(enabled, packages())
    }

    // Listing checks just the signed header. A replacement since then
    // must never run with the listed view's permissions or projection.
    #[cfg(any(target_os = "macos", target_os = "linux", test))]
    fn payload<'a>(&self, source: Packages<'_>, bytes: &'a [u8]) -> Result<&'a [u8]> {
        let (entry, zip) = checked(bytes, source.pin, source.os, source.arch)?;
        if entry != self.entry
            || !self.enabled
            || self.path.with_extension("disabled").try_exists()?
        {
            return Err("The view changed. Check again.".into());
        }
        Ok(zip)
    }

    #[cfg(any(target_os = "linux", test))]
    fn command(
        &self,
        source: Packages<'_>,
        nodes: &[linux::RenderNode],
    ) -> Result<(std::process::Command, Stage)> {
        let bytes = read(&self.path, MAX)?;
        let zip = self.payload(source, &bytes)?;
        let stage = unpack(self.path.parent().unwrap(), zip, self, source.os)?;
        let command = linux::command(self, stage._dir.path(), nodes, |path| {
            fs::read_link(path).ok()
        })?;
        Ok((command, stage))
    }

    pub fn launch(&self, closed: impl Fn() -> bool) -> Result<View> {
        self.launch_from(packages(), closed)
    }

    fn launch_from(&self, source: Packages<'_>, closed: impl Fn() -> bool) -> Result<View> {
        if closed() {
            return Err("The view was closed.".into());
        }
        #[cfg(test)]
        if let Some(why) = self.launch_refusal {
            return Err(why.into());
        }
        supported()?;
        if !compatible(&self.entry.platform, env::consts::OS, env::consts::ARCH) {
            return Err("This view is for another platform.".into());
        }
        #[cfg(target_os = "macos")]
        {
            let lease = crate::view_cage::lease(&self.id, Duration::from_secs(15))?;
            let bytes = read(&self.path, MAX)?;
            let zip = self.payload(source, &bytes)?;
            let dir = self.path.with_file_name(&self.id);
            crate::view_install::verify(&dir, zip, &self.id)?;
            // A pane can close during the lease wait or the disk check.
            // Never give the child the window's own stderr descriptor.
            if closed() {
                return Err("The view was closed.".into());
            }
            crate::view_cage::launch(
                self.profile(),
                &dir,
                Some(lease),
                crate::view_surface::Service::open(),
                std::process::Stdio::null(),
            )
        }
        #[cfg(target_os = "linux")]
        {
            let nodes = if self.allows("gpu") {
                linux::render_nodes()
            } else {
                Vec::new()
            };
            let (mut command, stage) = self.command(source, &nodes)?;
            linux::check()?;
            if closed() {
                return Err("The view was closed.".into());
            }
            Ok(View {
                child: command.spawn()?,
                _stage: stage,
            })
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let _ = source;
            Err(NO_LAUNCHER.into())
        }
    }
}

#[cfg(any(target_os = "linux", test))]
mod linux {
    use super::Manifest;
    use std::{
        path::{Path, PathBuf},
        process::{Command, Stdio},
    };

    const BWRAP: &str = "/usr/bin/bwrap";

    pub(super) enum Probe {
        Ready,
        Missing,
        Refused,
        TimedOut,
        Failed,
    }

    impl Probe {
        pub(super) fn result(&self) -> Result<(), &'static str> {
            match self {
                Self::Ready => Ok(()),
                Self::Missing => Err("Install bubblewrap at /usr/bin/bwrap to run views"),
                Self::Refused => Err(super::NAMESPACES_REFUSED),
                Self::TimedOut => Err("The bubblewrap check timed out"),
                Self::Failed => Err("Could not run the bubblewrap check"),
            }
        }
    }

    #[cfg(target_os = "linux")]
    static PROBE: std::sync::OnceLock<Probe> = std::sync::OnceLock::new();

    // Settings and the pane ask while drawing. Only the worker starts
    // the probe or waits for another worker to finish it.
    #[cfg(target_os = "linux")]
    pub(super) fn supported() -> Result<(), &'static str> {
        // Only the presence check can be made to fail. Neither command
        // ever takes its executable from the environment.
        let path = BWRAP;
        #[cfg(debug_assertions)]
        let path = if std::env::var_os("FOOTPLATE_VIEW_BWRAP_MISSING").is_some() {
            "/dev/null/bwrap"
        } else {
            path
        };
        if !Path::new(path).is_file() {
            return Probe::Missing.result();
        }
        PROBE.get().map_or(Ok(()), Probe::result)
    }

    #[cfg(target_os = "linux")]
    pub(super) fn check() -> Result<(), &'static str> {
        PROBE.get_or_init(probe).result()
    }

    // --unshare-all alone only tries to create a user namespace. Require
    // one and forbid nesting, both for the check and for every view.
    fn bubblewrap() -> Command {
        let mut cmd = Command::new(BWRAP);
        cmd.env_clear().args([
            "--unshare-all",
            "--unshare-user",
            "--disable-userns",
            "--die-with-parent",
        ]);
        cmd
    }

    pub(super) fn probe_command() -> Command {
        let mut cmd = bubblewrap();
        cmd.args(["--ro-bind", "/", "/", "/bin/true"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd
    }

    #[cfg(target_os = "linux")]
    fn probe() -> Probe {
        use std::time::{Duration, Instant};

        let mut child = match probe_command().spawn() {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Probe::Missing,
            Err(_) => return Probe::Failed,
        };
        let start = Instant::now();
        let failure = loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Probe::Ready,
                Ok(Some(_)) => return Probe::Refused,
                Ok(None) if start.elapsed() >= Duration::from_secs(3) => break Probe::TimedOut,
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => break Probe::Failed,
            }
        };
        let _ = child.kill();
        let _ = child.wait();
        failure
    }

    pub(super) struct RenderNode {
        path: PathBuf,
        char_link: PathBuf,
        render: PathBuf,
        device: PathBuf,
    }

    pub(super) fn render_node(
        name: &str,
        major: u32,
        minor: u32,
        canonical: impl Fn(&Path) -> Option<PathBuf>,
    ) -> Option<RenderNode> {
        let digits = name.strip_prefix("renderD")?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let char_link = PathBuf::from(format!("/sys/dev/char/{major}:{minor}"));
        let render = canonical(&char_link)?;
        let device = canonical(&char_link.join("device"))?;
        // Never substitute an ancestor or a different device if the
        // render node disappeared or its links don't match.
        let devices = Path::new("/sys/devices");
        if device == devices
            || !device.starts_with(devices)
            || render != device.join("drm").join(name)
        {
            return None;
        }
        Some(RenderNode {
            // A Linux path, written whole: `join` would put the separator of
            // whatever system built this in it, and the tests run on Windows.
            path: PathBuf::from(format!("/dev/dri/{name}")),
            char_link,
            render,
            device,
        })
    }

    #[cfg(target_os = "linux")]
    pub(super) fn render_nodes() -> Vec<RenderNode> {
        use std::os::unix::fs::{FileTypeExt, MetadataExt};

        let Ok(entries) = std::fs::read_dir("/dev/dri") else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|item| {
                let metadata = item.metadata().ok()?;
                if !metadata.file_type().is_char_device() {
                    return None;
                }
                let dev = metadata.rdev();
                render_node(
                    item.file_name().to_str()?,
                    libc::major(dev),
                    libc::minor(dev),
                    |path| path.canonicalize().ok(),
                )
            })
            .collect()
    }

    pub(super) fn command(
        view: &Manifest,
        stage: &Path,
        nodes: &[RenderNode],
        read_link: impl Fn(&str) -> Option<PathBuf>,
    ) -> Result<Command, &'static str> {
        let mut cmd = bubblewrap();
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .args(["--new-session", "--clearenv"])
            .args(["--ro-bind", "/usr/lib", "/usr/lib"])
            .args(["--ro-bind-try", "/usr/lib64", "/usr/lib64"])
            .args(["--ro-bind", "/usr/share", "/usr/share"]);
        // Keep the loader's paths on merged and split /usr systems without
        // bringing in the host's program directories.
        for (path, bind) in [("/lib", "--ro-bind"), ("/lib64", "--ro-bind-try")] {
            if let Some(target) = read_link(path) {
                cmd.arg("--symlink").arg(target).arg(path);
            } else {
                cmd.args([bind, path, path]);
            }
        }
        cmd.args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"])
            .args(["--dir", "/home/view"])
            .args(["--setenv", "HOME", "/home/view"])
            .args(["--setenv", "XDG_RUNTIME_DIR", "/tmp"]);
        if view.allows("gpu") {
            if nodes.is_empty() {
                return Err(
                    "This view needs a GPU render node in /dev/dri with a matching sysfs entry",
                );
            }
            for node in nodes {
                // A bind at the char link itself would move the render
                // directory and break its relative link back to the device.
                cmd.arg("--ro-bind").arg(&node.device).arg(&node.device);
                cmd.arg("--symlink").arg(&node.render).arg(&node.char_link);
                cmd.arg("--dev-bind").arg(&node.path).arg(&node.path);
            }
        }
        cmd.arg("--ro-bind")
            .arg(stage)
            .args(["/view", "--chdir", "/view", "--", "/view/render"]);
        Ok(cmd)
    }
}

// The discarded fixture key checks only the embedded Stops package in
// a shot. Neither the store nor the launcher accepts it.
#[cfg(any(test, all(debug_assertions, unix)))]
const TEST: &str = "RWTjZAdanprjnIeZPXkiTPmv65ikZAPX0M0ayUy5Ejd43s2OT90A6f+v";
#[cfg(any(test, all(debug_assertions, unix)))]
const OLD: &[u8] = include_bytes!("plugins/old.fpview");

#[cfg(any(test, debug_assertions))]
fn missing_catalog() -> fetch::Refusal {
    fetch::Refusal::Answered {
        site: fetch::SITE.into(),
        path: "/footplate/plugins/v1/catalog.json".into(),
        status: 404,
    }
}

#[cfg(any(test, debug_assertions))]
fn site_down() -> fetch::Refusal {
    fetch::Refusal::Down {
        site: fetch::SITE.into(),
        err: io::ErrorKind::ConnectionRefused.into(),
    }
}

#[cfg(debug_assertions)]
pub(crate) fn shot_catalog_error() -> Option<String> {
    let refusal = match env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("settings-catalog-missing") => missing_catalog(),
        Ok("settings-catalog-down") => site_down(),
        _ => return None,
    };
    Some(fetch_error(&refusal, NO_CATALOG))
}

#[cfg(all(debug_assertions, unix))]
pub(crate) fn shot_view() -> Arc<Plugin> {
    Arc::new(Plugin {
        entry: checked(OLD, TEST, "linux", "x86_64").unwrap().0,
        enabled: true,
        // The picture harness is a test build, which has no store: the
        // view is refused before its file is read.
        path: root()
            .unwrap_or_else(|_| env::temp_dir())
            .join("stops.fpview"),
        #[cfg(test)]
        launch_refusal: None,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn a_failed_fetch_names_the_list_or_the_view() {
        assert_eq!(
            fetch_error(&missing_catalog(), NO_CATALOG),
            "https://yardr.dev did not serve /footplate/plugins/v1/catalog.json directly (status 404), \
             so the list of views could not be read. Install From File… still works."
        );
        assert_eq!(
            fetch_error(&site_down(), &not_installed("Stops")),
            "https://yardr.dev does not answer (connection refused), so Stops was not installed."
        );
    }

    #[test]
    fn a_platform_is_its_own_system_and_arch() {
        assert!(compatible("macos-aarch64", "macos", "aarch64"));
        assert!(compatible("linux-x86_64", "linux", "x86_64"));
        for (platform, os, arch) in [
            ("macos-x86_64", "macos", "aarch64"),
            ("macos-x86_64", "macos", "x86_64"),
            ("macos-universal", "macos", "aarch64"),
            ("linux-aarch64", "macos", "aarch64"),
            ("macos-aarch64", "linux", "aarch64"),
            ("windows-x86_64", "windows", "x86_64"),
            ("macos-aarch64", "ios", "aarch64"),
        ] {
            assert!(!compatible(platform, os, arch), "{platform} on {os}-{arch}");
        }
    }

    #[test]
    fn each_system_takes_its_own_names() {
        for name in [
            "view.json",
            "Render.app/Contents/Info.plist",
            "Render.app/Contents/MacOS/render",
            "Render.app/Contents/CodeResources",
            "Render.app/Contents/_CodeSignature/CodeResources",
            "Render.app/Contents/Resources/assets/kit/city/building-m.glb",
        ] {
            assert!(safe_name(name, "macos"), "{name}");
        }
        for name in ["render", "assets/a.png"] {
            assert!(safe_name(name, "linux"), "{name}");
            assert!(!safe_name(name, "macos"), "{name}");
        }
        for name in [
            "Render.app/Contents/../../x",
            "Render.app/Contents//MacOS/render",
            "Render.app/Contents/./render",
            "Render.app/Info.plist",
            "Render.app/Contents",
            "Other.app/Contents/MacOS/render",
            "Render.app/Contents/a:b",
            "Render.app/Contents/a\\b",
            "/view.json",
        ] {
            assert!(!safe_name(name, "macos"), "{name}");
        }
        assert!(!safe_name("view.json", "windows"));
    }

    #[test]
    fn an_envelope_is_refused_before_its_signature_is_read() {
        let pin = "RWQVgBVd1juHWSdIynZoOF1Yh89aYoZRt8q69UQcvD4Wh2Et2hyhnqd/";
        for bad in [
            Vec::new(),
            b"FPLVIEW1".to_vec(),
            [b"FPLVIEW2".as_slice(), &[0; 40]].concat(),
            [b"FPLVIEW1".as_slice(), &u32::MAX.to_le_bytes(), &[0; 40]].concat(),
        ] {
            assert_eq!(
                checked(&bad, pin, "macos", "aarch64")
                    .unwrap_err()
                    .to_string(),
                "Invalid .fpview package."
            );
        }
    }
    const NEW: &[u8] = include_bytes!("plugins/new.fpview");
    const SOURCE: Packages<'static> = Packages {
        pin: TEST,
        os: "linux",
        arch: "x86_64",
    };
    pub(crate) fn installed_fixture(dir: &Path) -> Vec<Arc<Plugin>> {
        let entry = checked(OLD, TEST, SOURCE.os, SOURCE.arch).unwrap().0;
        SOURCE.store(dir, OLD, &entry).unwrap();
        let mut installed = SOURCE.installed(dir);
        for plugin in &mut installed {
            Arc::get_mut(plugin).unwrap().launch_refusal = Some(fixture_refusal());
        }
        installed
    }

    // Keep the UI fixture's refusal stable without starting bubblewrap.
    pub(crate) fn fixture_refusal() -> &'static str {
        #[cfg(target_os = "linux")]
        return NAMESPACES_REFUSED;
        #[cfg(not(target_os = "linux"))]
        supported()
            .err()
            .unwrap_or(if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
                "Could not verify the view signature."
            } else {
                "This view is for another platform."
            })
    }

    /// A lock another holds is waited for, and refused in words only once
    /// the wait is over.
    #[test]
    fn a_lock_let_go_of_in_a_moment_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let held = lock(dir.path()).unwrap();
        assert_eq!(
            lock(dir.path()).unwrap_err().to_string(),
            "Another window is changing views. Try again."
        );
        let gone = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(40));
            drop(held);
        });
        assert!(lock(dir.path()).is_ok());
        gone.join().unwrap();
    }

    #[test]
    fn signed_install_update_and_remove() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        // Keep a duplicate open across the install, as a fork would.
        let guard = lock(dir).unwrap();
        let inherited = guard.0.try_clone().unwrap();
        assert!(lock(dir).is_err());
        drop(guard);
        let path = dir.join("stops.fpview");
        let old = checked(OLD, TEST, "linux", "x86_64").unwrap().0;
        let new = checked(NEW, TEST, "linux", "x86_64").unwrap().0;
        let listed = installed_fixture(dir);
        drop(inherited);
        let p = SOURCE.installed_at(&path).unwrap();
        assert!(p.enabled);
        assert_eq!(listed[0].entry, p.entry);
        assert_eq!(listed[0].enabled, p.enabled);
        assert_eq!(listed[0].path, p.path);
        assert_eq!(p.profile(), "cpu");
        assert_eq!(
            p.launch(|| true).err().unwrap().to_string(),
            "The view was closed."
        );
        assert_eq!(
            listed[0].launch(|| false).err().unwrap().to_string(),
            fixture_refusal()
        );
        let (command, stage) = p.command(SOURCE, &[]).unwrap();
        assert!(stage._dir.path().join("render").is_file());
        assert!(command.get_args().any(|a| a == stage._dir.path()));
        drop(stage);
        assert!(p.payload(SOURCE, OLD).is_ok());
        assert!(p.payload(SOURCE, NEW).is_err());
        let mut damaged = OLD.to_vec();
        *damaged.last_mut().unwrap() ^= 1;
        fs::write(&path, &damaged).unwrap();
        assert_eq!(SOURCE.installed_at(&path).unwrap(), p);
        assert_eq!(
            p.command(SOURCE, &[]).err().unwrap().to_string(),
            "View checksum mismatch."
        );
        fs::write(&path, OLD).unwrap();
        assert!(checked(OLD, TEST, "macos", "aarch64").is_err());
        p.change_at(Some(false), SOURCE).unwrap();
        assert!(p.command(SOURCE, &[]).is_err());
        assert!(SOURCE.store(dir, NEW, &old).is_err());
        assert_eq!(fs::read(&path).unwrap(), OLD);
        SOURCE.store(dir, NEW, &new).unwrap();
        assert!(SOURCE.store(dir, OLD, &old).is_err());
        assert!(SOURCE.store(dir, NEW, &new).is_err());
        assert!(p.change_at(None, SOURCE).is_err());
        let p = SOURCE.installed_at(&path).unwrap();
        assert!(!p.enabled);
        p.change_at(Some(true), SOURCE).unwrap();
        assert!(p.command(SOURCE, &[]).is_err());
        assert!(listed[0].command(SOURCE, &[]).is_err());
        assert!(SOURCE.installed_at(&path).unwrap().enabled);
        p.change_at(None, SOURCE).unwrap();
        assert!(!path.exists());
        assert!(SOURCE.installed(dir).is_empty());
    }

    #[test]
    fn bubblewrap_refusals_say_which_check_failed() {
        use linux::Probe;
        let cmd = linux::probe_command();
        assert_eq!(cmd.get_program(), "/usr/bin/bwrap");
        assert_eq!(cmd.get_envs().count(), 0);
        assert!(
            cmd.get_args().eq(
                "--unshare-all --unshare-user --disable-userns --die-with-parent
                --ro-bind / / /bin/true"
                    .split_whitespace()
            )
        );
        assert_eq!(Probe::Ready.result(), Ok(()));
        for (outcome, words) in [
            (Probe::Missing, "Install bubblewrap at /usr/bin/bwrap"),
            (Probe::Refused, "bubblewrap 0.8 or later"),
            (Probe::Refused, "user namespaces"),
            (Probe::TimedOut, "timed out"),
            (Probe::Failed, "Could not run"),
        ] {
            assert!(outcome.result().unwrap_err().contains(words));
        }
    }

    #[test]
    fn only_a_gpu_view_gets_render_nodes_and_it_needs_one() {
        let mut view = checked(OLD, TEST, SOURCE.os, SOURCE.arch).unwrap().0.view;
        let stage = Path::new("/private/stage");
        let node = |name: &str, minor, device: &str| {
            linux::render_node(name, 226, minor, |path| {
                let char_link = PathBuf::from(format!("/sys/dev/char/226:{minor}"));
                if path == char_link {
                    Some(format!("{device}/drm/{name}").into())
                } else {
                    assert_eq!(path, char_link.join("device"));
                    Some(device.into())
                }
            })
        };
        let first = "/sys/devices/pci0000:00/0000:00:02.0";
        for name in ["card0", "renderD", "renderD+1", "renderD0/foo"] {
            assert!(node(name, 128, first).is_none());
        }
        for path in ["/sys/devices", "/sys/devices-other", "/sys/class/drm"] {
            assert!(node("renderD128", 128, path).is_none());
        }
        assert!(linux::render_node("renderD128", 226, 128, |_| None).is_none());
        assert!(linux::render_node("renderD128", 226, 128, |_| Some(first.into())).is_none());
        let nodes = [
            node("renderD128", 128, first).unwrap(),
            node("renderD130", 131, "/sys/devices/pci0000:00/0000:00:03.0").unwrap(),
        ];
        let args = |view: &Manifest, merged: bool| {
            let command = linux::command(view, stage, &nodes, |path| match (merged, path) {
                (true, "/lib") => Some("usr/lib".into()),
                (true, "/lib64") => Some("/usr/lib64".into()),
                _ => None,
            })
            .unwrap();
            assert_eq!(command.get_program(), "/usr/bin/bwrap");
            assert_eq!(command.get_envs().count(), 0);
            command
                .get_args()
                .map(|a| a.to_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let common = "--unshare-all --unshare-user --disable-userns --die-with-parent
            --new-session --clearenv
            --ro-bind /usr/lib /usr/lib --ro-bind-try /usr/lib64 /usr/lib64
            --ro-bind /usr/share /usr/share";
        let split = "--ro-bind /lib /lib --ro-bind-try /lib64 /lib64";
        let merged = "--symlink usr/lib /lib --symlink /usr/lib64 /lib64";
        let private = "--proc /proc --dev /dev --tmpfs /tmp --dir /home/view
            --setenv HOME /home/view --setenv XDG_RUNTIME_DIR /tmp";
        let gpu =
            "--ro-bind /sys/devices/pci0000:00/0000:00:02.0 /sys/devices/pci0000:00/0000:00:02.0
            --symlink /sys/devices/pci0000:00/0000:00:02.0/drm/renderD128 /sys/dev/char/226:128
            --dev-bind /dev/dri/renderD128 /dev/dri/renderD128
            --ro-bind /sys/devices/pci0000:00/0000:00:03.0 /sys/devices/pci0000:00/0000:00:03.0
            --symlink /sys/devices/pci0000:00/0000:00:03.0/drm/renderD130 /sys/dev/char/226:131
            --dev-bind /dev/dri/renderD130 /dev/dri/renderD130";
        let run = "--ro-bind /private/stage /view --chdir /view -- /view/render";
        let expected = |libs: &str, extra: &str| {
            [common, libs, private, extra, run]
                .into_iter()
                .flat_map(str::split_whitespace)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(args(&view, false), expected(split, ""));
        assert_eq!(args(&view, true), expected(merged, ""));
        view.permissions.push("gpu".into());
        assert_eq!(args(&view, false), expected(split, gpu));
        assert_eq!(args(&view, true), expected(merged, gpu));
        assert_eq!(
            linux::command(&view, stage, &[], |_| None).unwrap_err(),
            "This view needs a GPU render node in /dev/dri with a matching sysfs entry"
        );
    }
    #[test]
    fn staging_survives_another_launch_and_is_reclaimed_after_a_crash() {
        let root = tempfile::tempdir().unwrap();
        let (e, zip) = checked(NEW, TEST, "linux", "x86_64").unwrap();
        let stage = unpack(root.path(), zip, &e.view, "linux").unwrap();
        reclaim(root.path()).unwrap();
        assert!(stage._dir.path().join("render").exists());
        let path = stage._dir.keep();
        // Keep a duplicate open across the reclaim, as a fork would.
        let inherited = stage._lease.0.try_clone().unwrap();
        drop(stage._lease);
        reclaim(root.path()).unwrap();
        assert!(!path.exists());
        drop(inherited);
    }
    // The clone stands for the copy a child holds while it is started.
    #[test]
    fn a_lock_let_go_is_free_while_a_copy_of_its_file_is_open() {
        let root = tempfile::tempdir().unwrap();
        let guard = lock(root.path()).unwrap();
        let _copy = guard.0.try_clone().unwrap();
        assert!(lock(root.path()).is_err());
        drop(guard);
        drop(lock(root.path()).unwrap());

        let (e, zip) = checked(NEW, TEST, "linux", "x86_64").unwrap();
        let stage = unpack(root.path(), zip, &e.view, "linux").unwrap();
        let _copy = stage._lease.0.try_clone().unwrap();
        let path = stage._dir.keep();
        drop(stage._lease);
        reclaim(root.path()).unwrap();
        assert!(!path.exists());
    }
    #[test]
    fn rejects_tampering_wrong_signer_and_unsafe_paths() {
        assert!(checked(NEW, RELEASE, "linux", "x86_64").is_err());
        for i in [0, 10, 15, 19, 45, NEW.len() - 1] {
            let mut bad = NEW.to_vec();
            bad[i] ^= 1;
            assert!(checked(&bad, TEST, "linux", "x86_64").is_err());
        }
        for path in [
            "../render",
            "assets/a/../../etc",
            "/render",
            "assets/a\\x",
            "assets//x",
            "assets/./x",
            "secret",
        ] {
            assert!(!safe_name(path, "linux"));
        }
        let (mut e, zip) = checked(NEW, TEST, "linux", "x86_64").unwrap();
        assert!(e.view.valid());
        e.view.permissions.push("yard.write".into());
        assert!(!e.view.valid());
        let root = tempfile::tempdir().unwrap();
        assert!(unpack(root.path(), zip, &e.view, "linux").is_err());
        e.view.permissions.pop();
        e.view.api = "lines-v2".into();
        assert!(!e.view.valid());
        e.platform = "other".into();
        assert!(!compatible(&e.platform, "linux", "x86_64"));
    }
}
