//! The Mac Lines view install proof (B4 of
//! docs/design/2026-12-18-footplate-ge80-plugins-mac.md). It is the
//! reference install path: the signed catalog, the `FPLVIEW1` envelope,
//! the checksum and the unpack. Three things are added: the Mac's
//! `compatible` and `safe_name` arms, and a code-signature check of the
//! bundle after minisign's. It installs a package in one of the two
//! layouts of open question 3 and, by open question 2, quarantines it or
//! not. It then starts the view twice through B2's cage and times each
//! step from the download to the first frame read whole. The rules are
//! plain functions, tested on any system; what needs the Mac is in `mac`.

use serde::Deserialize;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Cursor},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const MAX: u64 = 25 * 1024 * 1024;
const INDEX: u64 = 256 * 1024;
const SIGNATURE: u64 = 8192;
const UNPACKED: u64 = 128 * 1024 * 1024;
const FILES: usize = 512;
/// mckean's Developer ID team: B1's `Render.app` is signed by it.
const TEAM: &str = "BEV9284CFF";
const BUNDLE: &str = "Render.app";
const RENDER: &str = "Render.app/Contents/MacOS/render";

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    manifest: u32,
    api: String,
    id: String,
    version: String,
    label: String,
    description: String,
    icon: String,
    permissions: Vec<String>,
}

impl Manifest {
    fn allows(&self, capability: &str) -> bool {
        self.permissions.iter().any(|p| p == capability)
    }

    fn valid(&self) -> bool {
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
struct Entry {
    view: Manifest,
    platform: String,
    size: u64,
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
        "linux" | "macos" => platform == format!("{os}-{arch}"),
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

/// The envelope: a magic, two lengths and the entry's index (LE u32), the
/// exact catalog, its detached signature, then the ZIP that entry names.
/// Answers the entry and the ZIP, checked against the catalog's checksum.
fn checked<'a>(bytes: &'a [u8], pin: &str, os: &str, arch: &str) -> Result<(Entry, &'a [u8])> {
    let total = bytes.len() as u64;
    let head = bytes.get(..20).ok_or("Invalid .fpview package.")?;
    let number = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap()) as u64;
    let (n, s, i) = (number(8), number(12), number(16));
    if &head[..8] != b"FPLVIEW1" || total > MAX || n > INDEX || s > SIGNATURE || n + s + 20 >= total
    {
        return Err("Invalid .fpview package.".into());
    }
    let (data, sig) = bytes[20..(20 + n + s) as usize].split_at(n as usize);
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
    let zip = &bytes[(total - e.size) as usize..];
    if crate::fetch::sha256(zip) != e.sha256 {
        return Err("View checksum mismatch.".into());
    }
    Ok((e, zip))
}

/// The names a package may hold. Linux's are the executable and its
/// assets. The Mac's are the manifest and the one bundle, whose assets
/// live inside it so that its code signature seals them.
fn safe_name(name: &str, os: &str) -> bool {
    let shape = match os {
        "linux" => matches!(name, "render" | "view.json") || name.starts_with("assets/"),
        "macos" => name == "view.json" || name.starts_with("Render.app/Contents/"),
        _ => false,
    };
    shape
        && !name.contains(['\\', '\0', ':'])
        && name.split('/').all(|p| !matches!(p, "" | "." | ".."))
}

/// The mode a file of a Mac package is written with: only the bundle's
/// executable runs.
fn mode(name: &str) -> u32 {
    if name == RENDER { 0o755 } else { 0o644 }
}

/// Expands a Mac package's ZIP into `dir`, which must be empty. Only
/// regular files are taken, so no symbolic link, and so no framework, can
/// come in. The manifest must be the catalog's.
fn expand(dir: &Path, zip: &[u8], view: &Manifest) -> Result<()> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip))?;
    if archive.len() > FILES {
        return Err("Too many view files.".into());
    }
    let mut left = UNPACKED;
    for i in 0..archive.len() {
        let file = archive.by_index(i)?;
        let name = file.name()?.into_owned();
        if !safe_name(&name, "macos") || file.unix_mode().is_some_and(|m| m & 0o170000 != 0o100000)
        {
            return Err("Unexpected path or file type in view.".into());
        }
        let path = dir.join(&name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut output = File::create_new(&path)?;
        let n = io::copy(&mut io::Read::take(file, left + 1), &mut output)?;
        left = left
            .checked_sub(n)
            .ok_or("View exceeds unpacked size limit.")?;
        #[cfg(unix)]
        fs::set_permissions(
            &path,
            std::os::unix::fs::PermissionsExt::from_mode(mode(&name)),
        )?;
    }
    let manifest: Manifest = serde_json::from_slice(&fs::read(dir.join("view.json"))?)?;
    if &manifest != view || !dir.join(RENDER).is_file() {
        return Err("View contents differ from the catalog.".into());
    }
    Ok(())
}

/// Makes an expanded view read-only, deepest first, so that its own
/// directories close last.
#[cfg(unix)]
fn seal(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    for item in fs::read_dir(dir)? {
        let item = item?;
        let kind = item.file_type()?;
        if kind.is_dir() {
            seal(&item.path())?;
        } else {
            let was = item.metadata()?.permissions().mode();
            fs::set_permissions(item.path(), fs::Permissions::from_mode(was & 0o555))?;
        }
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o555))
}

/// The flag a downloading app sets: 0x0083 is "downloaded, and Gatekeeper
/// checks it", as Safari writes it, with the time in hex and the agent.
fn quarantine_value(seconds: u64) -> String {
    format!("0083;{seconds:x};footplate;")
}

/// The code requirement a view's bundle must meet: signed through Apple's
/// Developer ID CA, by mckean's team, as this view.
fn requirement(id: &str) -> String {
    format!(
        "anchor apple generic and certificate leaf[subject.OU] = \"{TEAM}\" \
         and identifier \"dev.yardr.footplate.view.{id}\" \
         and certificate 1[field.1.2.840.113635.100.6.2.6] exists"
    )
}

/// Where a view is installed when it is expanded once: a directory of its
/// own, so that the cage's read of its package reaches nothing else.
fn installed_name(view: &Manifest) -> String {
    format!("{}-{}", view.id, view.version)
}

#[cfg(target_os = "macos")]
pub use mac::dispatch;

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::{
        env,
        ffi::{CString, OsStr, c_void},
        io::{Read, Write},
        os::unix::ffi::OsStrExt,
        path::PathBuf,
        time::{Instant, SystemTime, UNIX_EPOCH},
    };

    type CFTypeRef = *const c_void;
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFURLCreateFromFileSystemRepresentation(
            alloc: CFTypeRef,
            buffer: *const u8,
            length: isize,
            directory: u8,
        ) -> CFTypeRef;
        fn CFStringCreateWithBytes(
            alloc: CFTypeRef,
            bytes: *const u8,
            length: isize,
            encoding: u32,
            external: u8,
        ) -> CFTypeRef;
        fn CFRelease(item: CFTypeRef);
    }
    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecStaticCodeCreateWithPath(path: CFTypeRef, flags: u32, code: *mut CFTypeRef) -> i32;
        fn SecRequirementCreateWithString(
            text: CFTypeRef,
            flags: u32,
            requirement: *mut CFTypeRef,
        ) -> i32;
        fn SecStaticCodeCheckValidity(code: CFTypeRef, flags: u32, requirement: CFTypeRef) -> i32;
    }
    const UTF8: u32 = 0x0800_0100;
    const CHECK_ALL_ARCHITECTURES: u32 = 1 << 0;
    const STRICT_VALIDATE: u32 = 1 << 4;
    const MAX_FRAME_BYTES: u64 = 128 * 1024 * 1024;

    /// Releases a Core Foundation object when it goes.
    struct Owned(CFTypeRef);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) }
            }
        }
    }

    /// Checks the bundle's code signature against `requirement`, every
    /// file of it and strictly: after minisign, which stays the trust
    /// root, this proves the bundle on disk is the one mckean signed.
    fn check_code(bundle: &Path, id: &str) -> Result<()> {
        let path = bundle.as_os_str().as_bytes();
        let text = requirement(id);
        unsafe {
            let url = Owned(CFURLCreateFromFileSystemRepresentation(
                std::ptr::null(),
                path.as_ptr(),
                path.len() as isize,
                1,
            ));
            let words = Owned(CFStringCreateWithBytes(
                std::ptr::null(),
                text.as_ptr(),
                text.len() as isize,
                UTF8,
                0,
            ));
            if url.0.is_null() || words.0.is_null() {
                return Err("Could not name the view's bundle.".into());
            }
            let mut code = std::ptr::null();
            let status = SecStaticCodeCreateWithPath(url.0, 0, &mut code);
            let code = Owned(code);
            if status != 0 {
                return Err(format!("The view's bundle has no code ({status}).").into());
            }
            let mut wanted = std::ptr::null();
            let status = SecRequirementCreateWithString(words.0, 0, &mut wanted);
            let wanted = Owned(wanted);
            if status != 0 {
                return Err(format!("The view's code requirement is invalid ({status}).").into());
            }
            let status = SecStaticCodeCheckValidity(
                code.0,
                STRICT_VALIDATE | CHECK_ALL_ARCHITECTURES,
                wanted.0,
            );
            if status != 0 {
                return Err(
                    format!("The view's code signature is not mckean's ({status}).").into(),
                );
            }
        }
        Ok(())
    }

    /// Sets the quarantine flag on every file and directory under `dir`,
    /// as a browser's download would carry it.
    fn quarantine(dir: &Path, value: &CString) -> Result<()> {
        let name = c"com.apple.quarantine";
        let mut stack = vec![dir.to_path_buf()];
        while let Some(path) = stack.pop() {
            let c = CString::new(path.as_os_str().as_bytes())?;
            let bytes = value.as_bytes();
            if unsafe {
                libc::setxattr(
                    c.as_ptr(),
                    name.as_ptr(),
                    bytes.as_ptr().cast(),
                    bytes.len(),
                    0,
                    libc::XATTR_NOFOLLOW,
                )
            } != 0
            {
                return Err(io::Error::last_os_error().into());
            }
            if path.symlink_metadata()?.is_dir() {
                for item in fs::read_dir(&path)? {
                    stack.push(item?.path());
                }
            }
        }
        Ok(())
    }

    fn ms(since: Instant) -> f64 {
        since.elapsed().as_secs_f64() * 1000.0
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Layout {
        Once,
        Each,
    }

    struct Plan {
        key: String,
        from: String,
        store: PathBuf,
        layout: Layout,
        quarantined: bool,
        request: Vec<u8>,
        launches: usize,
    }

    fn plan(args: &[String]) -> Result<Plan> {
        let mut words = args.iter();
        let (mut key, mut from, mut store, mut layout, mut quarantined, mut request) =
            (None, None, None, None, None, None);
        let mut launches = 2;
        while let Some(flag) = words.next() {
            let value = words.next().ok_or("Each flag takes a value.")?;
            match flag.as_str() {
                "--key" => key = Some(value.clone()),
                "--from" => from = Some(value.clone()),
                "--store" => store = Some(PathBuf::from(value)),
                "--expand" => {
                    layout = Some(match value.as_str() {
                        "once" => Layout::Once,
                        "each" => Layout::Each,
                        _ => return Err("Expand once or each.".into()),
                    })
                }
                "--quarantine" => quarantined = Some(value == "yes"),
                "--request" => request = Some(fs::read(value)?),
                "--launches" => launches = value.parse()?,
                _ => return Err(format!("Unknown flag {flag}.").into()),
            }
        }
        Ok(Plan {
            key: key.ok_or("--key")?,
            from: from.ok_or("--from")?,
            store: store.ok_or("--store")?,
            layout: layout.ok_or("--expand")?,
            quarantined: quarantined.ok_or("--quarantine")?,
            request: request.ok_or("--request")?,
            launches,
        })
    }

    /// Reads one lines-v1 frame whole: its header's length, its header,
    /// then the pixels the header's size names.
    fn frame(out: &mut impl Read) -> Result<(u64, u64)> {
        let mut length = [0u8; 4];
        out.read_exact(&mut length)?;
        let length = u32::from_le_bytes(length) as usize;
        if length > 1024 * 1024 {
            return Err("The frame's header is too long.".into());
        }
        let mut head = vec![0; length];
        out.read_exact(&mut head)?;
        let head: serde_json::Value = serde_json::from_slice(&head)?;
        let size = |i: usize| head["size"][i].as_u64().ok_or("The frame has no size.");
        let (w, h) = (size(0)?, size(1)?);
        let bytes = w
            .checked_mul(h)
            .and_then(|pixels| pixels.checked_mul(4))
            .filter(|bytes| *bytes > 0 && *bytes <= MAX_FRAME_BYTES)
            .ok_or("The frame has an invalid size.")?;
        let read = io::copy(&mut out.take(bytes), &mut io::sink())?;
        if read != bytes {
            return Err("The frame's pixels are incomplete.".into());
        }
        Ok((w, h))
    }

    #[test]
    fn frame_requires_all_pixels_and_a_safe_size() {
        fn encoded(size: [u64; 2], pixels: &[u8]) -> Vec<u8> {
            let head = serde_json::to_vec(&serde_json::json!({ "size": size })).unwrap();
            [
                (head.len() as u32).to_le_bytes().as_slice(),
                head.as_slice(),
                pixels,
            ]
            .concat()
        }

        assert_eq!(
            frame(&mut Cursor::new(encoded([1, 1], &[0; 4]))).unwrap(),
            (1, 1)
        );
        assert!(frame(&mut Cursor::new(encoded([1, 1], &[0; 3]))).is_err());
        assert!(frame(&mut Cursor::new(encoded([u64::MAX, 2], &[]))).is_err());
    }

    fn run(args: &[String]) -> Result<()> {
        let plan = plan(args)?;
        let (os, arch) = (env::consts::OS, env::consts::ARCH);
        fs::create_dir_all(&plan.store)?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let flag = CString::new(quarantine_value(stamp))?;

        let start = Instant::now();
        // The site is everything before the path, which starts at the
        // first slash after the scheme's.
        let after = plan.from.find("://").ok_or("--from is no address")? + 3;
        let (site, path) = plan
            .from
            .split_at(after + plan.from[after..].find('/').ok_or("--from names no file")?);
        let bytes = crate::fetch::get(&crate::api::Address::parse(site)?, path, MAX)?;
        println!("fetch {:.1} ms ({} bytes)", ms(start), bytes.len());

        let step = Instant::now();
        let (entry, zip) = checked(&bytes, &plan.key, os, arch)?;
        println!("verify {:.1} ms (minisign, sha256)", ms(step));
        let profile = if entry.view.allows("gpu") {
            "gpu"
        } else {
            "cpu"
        };

        // Expanded once: a read-only directory of its own, made aside and
        // moved into place whole. On each launch: only the checked package
        // is kept, as Linux keeps it, and expanded again for each start.
        let kept = plan.store.join(format!("{}.fpview", entry.view.id));
        let installed = plan.store.join(installed_name(&entry.view));
        let step = Instant::now();
        match plan.layout {
            Layout::Once => {
                let aside = tempfile::Builder::new()
                    .prefix(".install-")
                    .tempdir_in(&plan.store)?;
                expand(aside.path(), zip, &entry.view)?;
                let expanded = ms(step);
                if plan.quarantined {
                    quarantine(aside.path(), &flag)?;
                }
                seal(aside.path())?;
                fs::rename(aside.keep(), &installed)?;
                println!(
                    "install {:.1} ms (expand {expanded:.1}, quarantine and seal {:.1})",
                    ms(step),
                    ms(step) - expanded
                );
            }
            Layout::Each => {
                fs::write(&kept, &bytes)?;
                println!("install {:.1} ms (package kept)", ms(step));
            }
        }
        let installed_at = ms(start);
        drop(bytes);

        for launch in 1..=plan.launches {
            let begin = Instant::now();
            let step = Instant::now();
            let stage;
            let package = match plan.layout {
                Layout::Once => installed.clone(),
                Layout::Each => {
                    let bytes = fs::read(&kept)?;
                    let (entry, zip) = checked(&bytes, &plan.key, os, arch)?;
                    stage = tempfile::Builder::new()
                        .prefix(".stage-")
                        .tempdir_in(&plan.store)?;
                    expand(stage.path(), zip, &entry.view)?;
                    if plan.quarantined {
                        quarantine(stage.path(), &flag)?;
                    }
                    stage.path().to_path_buf()
                }
            };
            let staged = ms(step);
            let step = Instant::now();
            check_code(&package.join(BUNDLE), &entry.view.id)?;
            let signed = ms(step);
            let step = Instant::now();
            let mut view = crate::view_cage::launch(profile, &package, Some(&entry.view.id))
                .map_err(|why| why.to_string())?;
            let caged = ms(step);
            let step = Instant::now();
            let mut input = view.child.stdin.take().unwrap();
            input.write_all(&plan.request)?;
            input.flush()?;
            let (w, h) = frame(view.child.stdout.as_mut().unwrap())?;
            let drawn = ms(step);
            let total = ms(begin);
            println!(
                "launch {launch}: stage {staged:.1} ms, codesign {signed:.1} ms, cage {caged:.1} ms, \
                 first frame {w}x{h} {drawn:.1} ms; launch to frame {total:.1} ms{}",
                if launch == 1 {
                    format!(", fetch to frame {:.1} ms", installed_at + total)
                } else {
                    String::new()
                }
            );
            drop(input);
            let exit = view.finish()?;
            if !exit.success() {
                return Err(format!("The view stopped with {exit} after its first frame.").into());
            }
        }
        Ok(())
    }

    pub fn dispatch() {
        if env::args_os().nth(1).as_deref() != Some(OsStr::new("--view-install")) {
            return;
        }
        let result = env::args_os()
            .skip(2)
            .map(|arg| arg.into_string().map_err(|_| "Invalid argument.".into()))
            .collect::<Result<Vec<_>>>()
            .and_then(|args| run(&args));
        if let Err(why) = result {
            eprintln!("footplate: {why}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }

    #[test]
    fn a_bundle_signed_by_no_one_fails_the_requirement() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join(BUNDLE);
        fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        fs::copy("/bin/echo", bundle.join("Contents/MacOS/render")).unwrap();
        // /bin/echo is Apple's, not mckean's: a bundle around it is not
        // a view, whatever its signature.
        let why = check_code(&bundle, "signalbox").unwrap_err().to_string();
        assert!(why.starts_with("The view's"), "{why}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> Manifest {
        serde_json::from_str(
            r#"{"manifest":1,"api":"lines-v1","id":"signalbox","label":"Signalbox",
            "description":"Explore depots and flows as a 3D railway.","icon":"cabin",
            "version":"0.1.0","permissions":["rail.view","selection.read","lines.read",
            "beads.read","beads.open","gpu"]}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_platform_is_its_own_system_and_arch() {
        assert!(compatible("macos-aarch64", "macos", "aarch64"));
        assert!(compatible("linux-x86_64", "linux", "x86_64"));
        for (platform, os, arch) in [
            ("macos-x86_64", "macos", "aarch64"),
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
    fn only_the_executable_runs_and_the_check_names_the_view() {
        assert_eq!(mode(RENDER), 0o755);
        assert_eq!(mode("Render.app/Contents/Info.plist"), 0o644);
        assert_eq!(mode("view.json"), 0o644);
        assert_eq!(
            requirement("signalbox"),
            "anchor apple generic and certificate leaf[subject.OU] = \"BEV9284CFF\" \
             and identifier \"dev.yardr.footplate.view.signalbox\" \
             and certificate 1[field.1.2.840.113635.100.6.2.6] exists"
        );
        assert_eq!(quarantine_value(0x6b2685fa), "0083;6b2685fa;footplate;");
        assert_eq!(installed_name(&view()), "signalbox-0.1.0");
        assert!(view().valid());
    }

    fn zipped(files: &[(&str, &[u8], u32)]) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut out);
        for (name, bytes, mode) in files {
            let options = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
            // A link is written as one, its target as its bytes.
            if mode & 0o170000 == 0o120000 {
                let target = std::str::from_utf8(bytes).unwrap();
                zip.add_symlink(*name, target, options).unwrap();
                continue;
            }
            zip.start_file(*name, options).unwrap();
            io::Write::write_all(&mut zip, bytes).unwrap();
        }
        zip.finish().unwrap();
        out.into_inner()
    }

    #[cfg(unix)]
    #[test]
    fn a_package_expands_to_its_bundle_and_seals() {
        use std::os::unix::fs::PermissionsExt;
        let manifest = serde_json::to_vec(&serde_json::json!({
            "manifest":1,"api":"lines-v1","id":"signalbox","label":"Signalbox",
            "description":"Explore depots and flows as a 3D railway.","icon":"cabin",
            "version":"0.1.0","permissions":["rail.view","selection.read","lines.read",
            "beads.read","beads.open","gpu"]}))
        .unwrap();
        let good = zipped(&[
            ("view.json", &manifest, 0o644),
            (RENDER, b"code", 0o755),
            ("Render.app/Contents/Resources/assets/a.png", b"png", 0o755),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let into = dir.path().join("signalbox-0.1.0");
        fs::create_dir(&into).unwrap();
        expand(&into, &good, &view()).unwrap();
        let mode = |name: &str| fs::metadata(into.join(name)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(RENDER), 0o755);
        assert_eq!(mode("Render.app/Contents/Resources/assets/a.png"), 0o644);
        seal(&into).unwrap();
        assert_eq!(mode(RENDER), 0o555);
        assert_eq!(mode("Render.app/Contents/Resources/assets/a.png"), 0o444);
        assert_eq!(mode("Render.app/Contents"), 0o555);
        assert!(File::create_new(into.join("more")).is_err());
        // Open it again so the temporary directory can go.
        let mut stack = vec![into.clone()];
        while let Some(path) = stack.pop() {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            if path.is_dir() {
                stack.extend(fs::read_dir(&path).unwrap().map(|i| i.unwrap().path()));
            }
        }

        for bad in [
            zipped(&[("view.json", &manifest, 0o644)]),
            zipped(&[("view.json", &manifest, 0o644), ("render", b"code", 0o755)]),
            zipped(&[
                ("view.json", &manifest, 0o644),
                (RENDER, b"code", 0o755),
                ("Render.app/Contents/Frameworks/Current", b"A", 0o120777),
            ]),
            zipped(&[(RENDER, b"code", 0o755), ("view.json", b"{}", 0o644)]),
        ] {
            let into = tempfile::tempdir().unwrap();
            assert!(expand(into.path(), &bad, &view()).is_err());
        }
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
}
