//! The Mac Lines view installer and the Mac and Linux proofs (B4 of
//! docs/design/2026-12-18-footplate-ge80-plugins-mac.md). It is the
//! reference install path: the signed catalog, the `FPLVIEW1` envelope,
//! the checksum and the unpack, all shared with Settings in `plugins`.
//! The Mac proof checks the bundle's code signature after minisign's.
//! It tries the two layouts of open question 3, with and without
//! quarantine (open question 2). It starts the view twice through B2's
//! cage and times each step from download to the first complete frame.
//! Linux uses the same store and bubblewrap launcher as Settings.
//! The rules are tested on any system. Mac-only calls live in `mac`.

#[cfg(any(target_os = "macos", test))]
use crate::plugins::Manifest;
#[cfg(all(unix, any(target_os = "macos", test)))]
use crate::plugins::expand;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::plugins::{MAX, Result, checked};
#[cfg(all(test, unix))]
use std::io::Cursor;
#[cfg(unix)]
use std::{fs, io, path::Path};

/// mckean's Developer ID team: B1's `Render.app` is signed by it.
#[cfg(any(target_os = "macos", test))]
const TEAM: &str = "BEV9284CFF";
#[cfg(target_os = "macos")]
const BUNDLE: &str = "Render.app";

/// Makes an expanded view read-only, deepest first, so that its own
/// directories close last.
#[cfg(all(unix, any(target_os = "macos", test)))]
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

/// The Developer ID requirement names a view, not a version. Match
/// every byte to this catalog entry without writing another copy. No
/// link or extra file may enter the sandbox's package read.
#[cfg(all(unix, any(target_os = "macos", test)))]
fn matches_package(dir: &Path, zip: &[u8]) -> crate::plugins::Result<()> {
    use crate::plugins::{FILES, UNPACKED};
    use std::{collections::HashSet, io::Read, os::unix::fs::MetadataExt};
    let mut archive = zip::ZipArchive::new(io::Cursor::new(zip))?;
    if archive.len() > FILES {
        return Err("Too many view files.".into());
    }
    let mut expected = HashSet::new();
    for name in archive.file_names() {
        let name = name?;
        if !crate::plugins::safe_name(&name, "macos") {
            return Err("Unexpected path in view.".into());
        }
        let path = dir.join(name.as_ref());
        expected.extend(
            path.ancestors()
                .take_while(|p| *p != dir)
                .map(Path::to_owned),
        );
    }
    let mut stack = vec![dir.to_owned()];
    while let Some(path) = stack.pop() {
        let meta = path.symlink_metadata()?;
        if meta.mode() & 0o222 != 0 || !(meta.is_dir() || meta.is_file() && meta.nlink() == 1) {
            return Err("The view must contain only read-only files and directories.".into());
        }
        if meta.is_dir() {
            for item in fs::read_dir(&path)? {
                let child = item?.path();
                if !expected.remove(&child) {
                    return Err("Unexpected file in the view.".into());
                }
                stack.push(child);
            }
        }
    }
    if !expected.is_empty() {
        return Err("Missing files in the view.".into());
    }
    let mut left = UNPACKED;
    let mut buf = [0; 32768];
    let mut disk = [0; 32768];
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let mut installed = fs::File::open(dir.join(file.name()?.as_ref()))?;
        loop {
            let n = file.read(&mut buf)?;
            left = left
                .checked_sub(n as u64)
                .ok_or("View exceeds unpacked size limit.")?;
            installed.read_exact(&mut disk[..n])?;
            if disk[..n] != buf[..n] || (n == 0 && installed.read(&mut disk)? != 0) {
                return Err("The installed view differs from its signed package.".into());
            }
            if n == 0 {
                break;
            }
        }
    }
    Ok(())
}

/// The flag a downloading app sets: 0x0083 is "downloaded, and Gatekeeper
/// checks it", as Safari writes it, with the time in hex and the agent.
#[cfg(any(target_os = "macos", test))]
fn quarantine_value(seconds: u64) -> String {
    format!("0083;{seconds:x};footplate;")
}

/// The code requirement a view's bundle must meet: signed through Apple's
/// Developer ID CA, by mckean's team, as this view.
#[cfg(any(target_os = "macos", test))]
fn requirement(id: &str) -> String {
    format!(
        "anchor apple generic and certificate leaf[subject.OU] = \"{TEAM}\" \
         and identifier \"dev.yardr.footplate.view.{id}\" \
         and certificate 1[field.1.2.840.113635.100.6.2.6] exists"
    )
}

/// Where a view is installed when it is expanded once: a directory of its
/// own, so that the cage's read of its package reaches nothing else.
#[cfg(any(target_os = "macos", test))]
fn installed_name(view: &Manifest) -> String {
    format!("{}-{}", view.id, view.version)
}

#[cfg(target_os = "macos")]
pub(crate) use mac::{install, remove, verify};
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use proof::dispatch;

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::{
        ffi::{CString, c_void},
        os::unix::ffi::OsStrExt,
        time::{SystemTime, UNIX_EPOCH},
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
    pub(super) fn check_code(bundle: &Path, id: &str) -> Result<()> {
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
    pub(super) fn quarantine(dir: &Path, value: &CString) -> Result<()> {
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

    pub(crate) fn verify(dir: &Path, zip: &[u8], id: &str) -> Result<()> {
        matches_package(dir, zip).map_err(|why| format!("Check the installed view: {why}"))?;
        check_code(&dir.join(BUNDLE), id)
    }

    // Sealing closes the directories to TempDir's usual cleanup. On an
    // update the old tree ends up here, on refusal the new one does.
    struct Aside(tempfile::TempDir);
    impl Drop for Aside {
        fn drop(&mut self) {
            if let Err(why) = crate::view_cage::empty(self.0.path()) {
                eprintln!("footplate: could not remove the staged view: {why}");
            }
        }
    }

    fn exchange(a: &Path, b: &Path) -> io::Result<()> {
        let a = CString::new(a.as_os_str().as_bytes())?;
        let b = CString::new(b.as_os_str().as_bytes())?;
        if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    // The signed envelope is outside the package allow, like the switch
    // marker and locks. Publish it last. No launcher can read between the
    // two renames, and a failed persist puts the old tree back.
    fn publish(
        aside: &Path,
        installed: &Path,
        envelope: tempfile::NamedTempFile,
        path: &Path,
    ) -> Result<()> {
        let replacing = match installed.symlink_metadata() {
            Ok(m) if m.is_dir() => true,
            Ok(_) => return Err("The installed view must have its own directory.".into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e.into()),
        };
        if replacing {
            exchange(aside, installed)?;
        } else {
            fs::rename(aside, installed)?;
        }
        if let Err(why) = envelope.persist(path) {
            if replacing {
                exchange(aside, installed)?;
            } else {
                fs::rename(installed, aside)?;
            }
            return Err(why.into());
        }
        Ok(())
    }

    pub(crate) fn install(
        path: &Path,
        envelope: tempfile::NamedTempFile,
        zip: &[u8],
        view: &Manifest,
    ) -> Result<()> {
        let root = path.parent().unwrap();
        let aside = Aside(
            tempfile::Builder::new()
                .prefix(".install-")
                .tempdir_in(root)?,
        );
        let dir = aside.0.path();
        expand(dir, zip, view, "macos")?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        quarantine(dir, &CString::new(quarantine_value(stamp))?)
            .map_err(|why| format!("Could not quarantine the view: {why}"))?;
        seal(dir)?;
        check_code(&dir.join(BUNDLE), &view.id)?;
        let _lease = crate::view_cage::lease(&view.id, std::time::Duration::ZERO)?;
        publish(dir, &root.join(&view.id), envelope, path)
    }

    pub(crate) fn remove(path: &Path, view: &Manifest) -> Result<()> {
        let _lease = crate::view_cage::lease(&view.id, std::time::Duration::ZERO)?;
        crate::view_cage::empty(&path.with_file_name(&view.id))?;
        Ok(())
    }

    #[test]
    fn a_bundle_signed_by_no_one_fails_the_requirement() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join(BUNDLE);
        fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        fs::copy("/bin/echo", bundle.join("Contents/MacOS/render")).unwrap();
        // /bin/echo is Apple's, not mckean's: a bundle around it is not
        // a view, whatever its signature.
        let why = check_code(&bundle, "signalbox").unwrap_err().to_string();
        assert!(why.starts_with("The view's"), "{why}");

        // Swapping a sealed tree never puts the envelope or the switch
        // within the package read. Drop cleans the displaced tree.
        let root = dir.path();
        let path = root.join("signalbox.fpview");
        let installed = root.join("signalbox");
        let marker = path.with_extension("disabled");
        fs::write(&marker, []).unwrap();
        for version in ["old", "new"] {
            let aside = Aside(tempfile::tempdir_in(root).unwrap());
            let stage = aside.0.path().to_owned();
            fs::write(stage.join("view.json"), version).unwrap();
            fs::create_dir(stage.join(BUNDLE)).unwrap();
            seal(&stage).unwrap();
            let mut envelope = tempfile::NamedTempFile::new_in(root).unwrap();
            envelope.write_all(version.as_bytes()).unwrap();
            publish(&stage, &installed, envelope, &path).unwrap();
            drop(aside);
            assert!(!stage.exists());
            assert_eq!(fs::read_dir(&installed).unwrap().count(), 2);
            assert_eq!(
                fs::read_to_string(installed.join("view.json")).unwrap(),
                version
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), version);
            assert!(marker.exists());
        }
        // A failure publishing the envelope must restore the previous tree.
        let bad = Aside(tempfile::tempdir_in(root).unwrap());
        let envelope = tempfile::NamedTempFile::new_in(root).unwrap();
        assert!(
            publish(
                bad.0.path(),
                &installed,
                envelope,
                &root.join("missing/file")
            )
            .is_err()
        );
        assert_eq!(
            fs::read_to_string(installed.join("view.json")).unwrap(),
            "new"
        );
        crate::view_cage::empty(&installed).unwrap();
        assert!(!installed.exists());
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod proof {
    use super::*;
    use std::{
        env,
        ffi::OsStr,
        io::{Read, Write},
        path::PathBuf,
        time::Instant,
    };
    const MAX_FRAME_BYTES: u64 = 128 * 1024 * 1024;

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
        /// Where each launch writes its frame's pixels, BGRA as sent, for
        /// the Linux proof's picture. Only the Linux launch reads it.
        #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
        frame: Option<PathBuf>,
    }

    fn plan(args: &[String], linux: bool) -> Result<Plan> {
        let mut words = args.iter();
        let (mut key, mut from, mut store, mut layout, mut quarantined, mut request) =
            (None, None, None, None, None, None);
        if linux {
            layout = Some(Layout::Each);
            quarantined = Some(false);
        }
        let mut launches = 2;
        let mut frame = None;
        while let Some(flag) = words.next() {
            let value = words.next().ok_or("Each flag takes a value.")?;
            match flag.as_str() {
                "--key" => key = Some(value.clone()),
                "--from" => from = Some(value.clone()),
                "--store" => store = Some(PathBuf::from(value)),
                "--expand" => {
                    layout = Some(match value.as_str() {
                        "once" if linux => return Err(
                            "--expand once is only available on macOS. Use --expand each on Linux."
                                .into(),
                        ),
                        "once" => Layout::Once,
                        "each" => Layout::Each,
                        _ => return Err("Expand once or each.".into()),
                    })
                }
                "--quarantine" if linux => {
                    return Err("--quarantine is only available on macOS.".into());
                }
                "--quarantine" => quarantined = Some(value == "yes"),
                "--request" => request = Some(fs::read(value)?),
                "--launches" => launches = value.parse()?,
                "--frame" if !linux => return Err("--frame is only available on Linux.".into()),
                "--frame" => frame = Some(PathBuf::from(value)),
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
            frame,
        })
    }

    #[test]
    fn linux_expands_each_time_without_quarantine() {
        for flags in [
            ["--expand", "once"],
            ["--quarantine", "no"],
            ["--quarantine", "yes"],
        ] {
            let args = flags.map(String::from);
            let why = plan(&args, true).err().unwrap().to_string();
            assert!(why.contains(&args[0]) && why.contains("macOS"));
        }
        let args = "--key k --from f --store s --request Cargo.toml --expand each"
            .split_whitespace()
            .map(String::from)
            .collect::<Vec<_>>();
        let linux = plan(&args, true).unwrap();
        assert!(linux.layout == Layout::Each && !linux.quarantined && linux.frame.is_none());
        assert_eq!(
            plan(&args, false).err().unwrap().to_string(),
            "--quarantine"
        );
        // The frame's pixels are for the Linux proof's picture alone.
        let mut picture = args.clone();
        picture.extend(["--frame", "frame.bgra"].map(String::from));
        assert_eq!(
            plan(&picture, true).unwrap().frame,
            Some(PathBuf::from("frame.bgra"))
        );
        assert_eq!(
            plan(&picture, false).err().unwrap().to_string(),
            "--frame is only available on Linux."
        );
    }

    /// Reads one lines-v1 frame whole: its header's length, its header,
    /// then the pixels the header's size names, which go to `pixels`.
    fn frame(
        out: &mut impl Read,
        pixels: &mut impl Write,
    ) -> Result<(u64, u64, serde_json::Value)> {
        let mut length = [0u8; 4];
        out.read_exact(&mut length)?;
        let length = u32::from_le_bytes(length) as usize;
        if length > 1024 * 1024 {
            return Err("The frame's header is too long.".into());
        }
        let mut head = vec![0; length];
        out.read_exact(&mut head)?;
        let head: serde_json::Value = serde_json::from_slice(&head)?;
        let [w, h]: [u64; 2] = serde_json::from_value(head["size"].clone())
            .map_err(|_| "The frame has no valid size.")?;
        let bytes = w
            .checked_mul(h)
            .and_then(|pixels| pixels.checked_mul(4))
            .filter(|bytes| *bytes > 0 && *bytes <= MAX_FRAME_BYTES)
            .ok_or("The frame has an invalid size.")?;
        let read = io::copy(&mut out.take(bytes), pixels)?;
        if read != bytes {
            return Err("The frame's pixels are incomplete.".into());
        }
        Ok((w, h, head))
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn launch_frame(
        out: &mut impl Read,
        capture: bool,
    ) -> Result<(u64, u64, serde_json::Value, Option<Vec<u8>>)> {
        if capture {
            let mut pixels = Vec::new();
            let (width, height, head) = frame(out, &mut pixels)?;
            Ok((width, height, head, Some(pixels)))
        } else {
            let (width, height, head) = frame(out, &mut io::sink())?;
            Ok((width, height, head, None))
        }
    }

    #[test]
    fn frame_requires_all_pixels_and_a_safe_size() {
        fn encoded<const N: usize>(size: [u64; N], pixels: &[u8]) -> Vec<u8> {
            let head = serde_json::to_vec(&serde_json::json!({ "size": &size[..] })).unwrap();
            [
                (head.len() as u32).to_le_bytes().as_slice(),
                head.as_slice(),
                pixels,
            ]
            .concat()
        }

        fn whole(bytes: Vec<u8>) -> Result<(u64, u64, serde_json::Value)> {
            frame(&mut Cursor::new(bytes), &mut io::sink())
        }

        assert_eq!(
            whole(encoded([1, 1], &[0; 4])).unwrap(),
            (1, 1, serde_json::json!({"size":[1,1]}))
        );
        assert!(whole(encoded([1, 1], &[0; 3])).is_err());
        assert!(whole(encoded([1, 1, 1], &[0; 4])).is_err());
        assert!(whole(encoded([u64::MAX, 2], &[])).is_err());
        // It hands on the pixels it read, those and no more.
        let sent = encoded([2, 1], &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let (_, _, _, pixels) = launch_frame(&mut Cursor::new(sent.clone()), true).unwrap();
        assert_eq!(pixels.unwrap(), [1, 2, 3, 4, 5, 6, 7, 8]);
        let (_, _, _, pixels) = launch_frame(&mut Cursor::new(sent), false).unwrap();
        assert!(pixels.is_none());
    }

    fn fetch(from: &str) -> Result<Vec<u8>> {
        // A local package needs no server or copy of the signing material.
        #[cfg(target_os = "linux")]
        if !from.contains("://") {
            return crate::plugins::read(Path::new(from), MAX);
        }
        // The site is everything before the path, which starts at the
        // first slash after the scheme's.
        let after = from.find("://").ok_or("--from is no address")? + 3;
        let (site, path) =
            from.split_at(after + from[after..].find('/').ok_or("--from names no file")?);
        Ok(crate::fetch::get(
            &crate::api::Address::parse(site)?,
            path,
            MAX,
        )?)
    }

    fn run(args: &[String]) -> Result<()> {
        let plan = plan(args, cfg!(target_os = "linux"))?;
        let (os, arch) = (env::consts::OS, env::consts::ARCH);
        fs::create_dir_all(&plan.store)?;
        let start = Instant::now();
        let bytes = fetch(&plan.from)?;
        println!("fetch {:.1} ms ({} bytes)", ms(start), bytes.len());

        let step = Instant::now();
        let (entry, zip) = checked(&bytes, &plan.key, os, arch)?;
        println!("verify {:.1} ms (minisign, sha256)", ms(step));
        #[cfg(target_os = "linux")]
        {
            let _ = zip;
            launch(plan, &bytes, entry)
        }
        #[cfg(target_os = "macos")]
        launch(plan, &bytes, entry, zip, start)
    }

    #[cfg(target_os = "linux")]
    fn launch(plan: Plan, bytes: &[u8], entry: crate::plugins::Entry) -> Result<()> {
        debug_assert!(plan.layout == Layout::Each && !plan.quarantined);
        let step = Instant::now();
        let start = crate::plugins::proof_install(&plan.store, bytes, &entry, &plan.key)?;
        println!("install {:.1} ms (package kept)", ms(step));
        for launch in 1..=plan.launches {
            let begin = Instant::now();
            let mut view = start()?;
            let stage = view.stage().to_owned();
            if !stage.is_dir() {
                return Err("The view has no stage.".into());
            }
            let mut input = view.child.stdin.take().unwrap();
            input.write_all(&plan.request)?;
            if !plan.request.ends_with(b"\n") {
                input.write_all(b"\n")?;
            }
            input.flush()?;
            // Kept in memory only when requested, so writing the file is no
            // part of the time and ordinary proof runs do not buffer frames.
            let (w, h, head, pixels) =
                launch_frame(view.child.stdout.as_mut().unwrap(), plan.frame.is_some())?;
            let elapsed = ms(begin);
            if let (Some(path), Some(pixels)) = (&plan.frame, pixels) {
                fs::write(path, pixels)?;
            }
            drop(input);
            let exit = view.child.wait()?;
            drop(view);
            if !exit.success() {
                return Err(format!("The view stopped with {exit} after its first frame.").into());
            }
            // Report only the probe rows and the fields the driver checks.
            let result = serde_json::json!({
                "view": entry.view.id, "api": head["api"], "id": head["id"],
                "size": [w,h], "probe": head["probe"], "stage": stage,
                "ms": elapsed,
            });
            println!("launch {launch}: {result}");
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn launch(
        plan: Plan,
        bytes: &[u8],
        entry: crate::plugins::Entry,
        zip: &[u8],
        start: Instant,
    ) -> Result<()> {
        use super::mac::{check_code, quarantine};
        use std::{
            ffi::CString,
            time::{SystemTime, UNIX_EPOCH},
        };
        let (os, arch) = (env::consts::OS, env::consts::ARCH);
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let flag = CString::new(quarantine_value(stamp))?;
        let profile = entry.view.profile();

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
                expand(aside.path(), zip, &entry.view, os)?;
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
                fs::write(&kept, bytes)?;
                println!("install {:.1} ms (package kept)", ms(step));
            }
        }
        let installed_at = ms(start);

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
                    expand(stage.path(), zip, &entry.view, os)?;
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
            let mut view = crate::view_cage::launch(
                profile,
                &package,
                Some(crate::view_cage::lease(
                    &entry.view.id,
                    std::time::Duration::from_secs(15),
                )?),
                None,
                std::process::Stdio::inherit(),
            )?;
            let caged = ms(step);
            let step = Instant::now();
            let mut input = view.child.stdin.take().unwrap();
            input.write_all(&plan.request)?;
            input.flush()?;
            let (w, h, _) = frame(view.child.stdout.as_mut().unwrap(), &mut io::sink())?;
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{RENDER, mode};
    #[cfg(all(unix, any(target_os = "macos", test)))]
    use std::fs::File;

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
        assert_eq!(view().profile(), "gpu");
    }

    #[cfg(all(unix, any(target_os = "macos", test)))]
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

    #[cfg(all(unix, any(target_os = "macos", test)))]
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
        expand(&into, &good, &view(), "macos").unwrap();
        let mode = |name: &str| fs::metadata(into.join(name)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(RENDER), 0o755);
        assert_eq!(mode("Render.app/Contents/Resources/assets/a.png"), 0o644);
        seal(&into).unwrap();
        assert_eq!(mode(RENDER), 0o555);
        assert_eq!(mode("Render.app/Contents/Resources/assets/a.png"), 0o444);
        assert_eq!(mode("Render.app/Contents"), 0o555);
        // No file mode holds root.
        if !crate::yard::running_as_root() {
            assert!(File::create_new(into.join("more")).is_err());
        }
        matches_package(&into, &good).unwrap();
        fs::set_permissions(&into, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches_package(&into, &good).is_err());
        fs::write(into.join("more"), []).unwrap();
        seal(&into).unwrap();
        assert!(matches_package(&into, &good).is_err());
        fs::set_permissions(&into, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_file(into.join("more")).unwrap();
        fs::set_permissions(into.join(RENDER), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(into.join(RENDER), b"fake").unwrap();
        seal(&into).unwrap();
        assert!(matches_package(&into, &good).is_err());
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
            assert!(expand(into.path(), &bad, &view(), "macos").is_err());
        }
    }
}
