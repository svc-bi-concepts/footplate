//! The Mac Lines view launcher and its proof. The child applies Seatbelt to itself before
//! exec. The host keeps the request until the kernel answers for that pid.

use std::{
    fs::File,
    io::{self, Read},
    path::Path,
    time::{Duration, Instant},
};

/// Only the trampoline can write this pipe. A successful exec closes it.
/// A refusal fits in a single small write and must never become success
/// through an empty or unreadable diagnostic.
fn launcher_status(reader: &mut impl Read) -> io::Result<()> {
    let mut failure = [0u8; 512];
    let n = reader.read(&mut failure)?;
    if n == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "View launcher: {}",
            String::from_utf8_lossy(&failure[..n])
        )))
    }
}

fn symbol_present(name: &str, present: bool) -> Result<(), String> {
    present
        .then_some(())
        .ok_or_else(|| format!("This Mac lacks {name}."))
}

// Never unlink the lock. A waiter in another process may already have
// opened that inode. The view's cache and package can both be replaced.
fn exclusive(path: &Path, wait: Duration) -> io::Result<File> {
    let file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(std::fs::TryLockError::Error(why)) => return Err(why),
            Err(std::fs::TryLockError::WouldBlock) => {
                let left = wait.saturating_sub(start.elapsed());
                if left.is_zero() {
                    return Err(io::Error::other(
                        "This view is still open in another window or closing. Try again.",
                    ));
                }
                std::thread::sleep(left.min(Duration::from_millis(50)));
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::dispatch;
#[cfg(target_os = "macos")]
pub(crate) use mac::{View, empty, launch, lease};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Profile {
    Cpu,
    Gpu,
}

impl Profile {
    fn parse(word: &str) -> Result<Self, &'static str> {
        match word {
            "cpu" => Ok(Self::Cpu),
            "gpu" => Ok(Self::Gpu),
            _ => Err("Choose cpu or gpu for the view."),
        }
    }

    // Paths are Seatbelt parameters. A quote in a package name can never
    // become part of the program. libSystem opens / at startup. The literal
    // permits that directory alone. Property reads and executable mappings
    // need explicit denials even with deny default. `cache` is the number of
    // directories above the view's Metal cache (`UP0`..), where it has one.
    fn text(self, cache: Option<usize>, surfaces: bool) -> String {
        let mut rules = String::from(
            r#"(version 1)
(deny default)
(deny iokit-get-properties file-map-executable)
(allow process-exec (literal (param "RENDER")))
(allow file-read-data (literal "/"))
(allow file-read* (subpath (param "PACKAGE")))
(allow file-read* file-write* (subpath (param "SCRATCH")))
"#,
        );
        if surfaces {
            rules.push_str(
                r#"(allow mach-lookup (global-name (param "SERVICE")))
(allow iokit-open (iokit-user-client-class "IOSurfaceRootUserClient"))
"#,
            );
        }
        // Rust needs the page size for its stack guard, objc2 the OS
        // version, and AGX the memory size and its driver bundle. Signalbox
        // drew without IOSurface or the rest of /System (M4, macOS 26.5.1).
        if self == Self::Gpu {
            rules.push_str(
                r#"(allow sysctl-read (sysctl-name "hw.pagesize_compat" "hw.memsize"))
(allow file-read-data (literal "/System/Library/CoreServices/SystemVersion.plist"))
(allow file-read* file-map-executable
    (regex #"^/System/Library/Extensions/AGXMetal[A-Za-z0-9_]+[.]bundle(/|$)"))
(allow iokit-get-properties (iokit-property "MetalPluginName" "MetalPluginClassName"))
(allow iokit-open (iokit-user-client-class "AGXDeviceUserClient"))
(allow mach-lookup (global-name "com.apple.MTLCompilerService"))
"#,
            );
            // Metal keeps no shader cache without its per-user cache
            // directory, which dirhelper names and whose path it must stat
            // from /var down, and each pipeline then compiles cold: 12.6 s
            // to the first frame, against 4.0 s with these three rules and
            // the directory empty (footplate-qxxb, M4, macOS 26.5.1).
            if let Some(ups) = cache {
                rules.push_str(
                    r#"(allow mach-lookup (global-name "com.apple.bsd.dirhelper"))
(allow file-read* file-write* (subpath (param "CACHE")))
"#,
                );
                if ups > 0 {
                    let names: Vec<String> = (0..ups)
                        .map(|i| format!(r#"(literal (param "UP{i}"))"#))
                        .collect();
                    rules.push_str(&format!("(allow file-read-metadata {})\n", names.join(" ")));
                }
            }
        }
        rules
    }
}

/// The bundle id a view's Info.plist must name, and so the name of its
/// Metal cache directory: Metal names that directory by the bundle id.
fn cache_name(id: &str) -> String {
    format!("dev.yardr.footplate.view.{id}")
}

/// Pins the bundle id a view's Info.plist names to the view's own id, so
/// that no view can name another's cache. The id is a catalog id's shape.
fn pin(id: &str, bundle: &str) -> Result<String, &'static str> {
    let shaped = (1..=48).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !shaped || bundle != cache_name(id) {
        return Err("The view's bundle names another view.");
    }
    Ok(bundle.to_owned())
}

// The cache stands in the per-user cache directory, under its own name,
// and holds neither home nor the view's other paths.
fn check_cache(root: &Path, cache: &Path, others: &[&Path]) -> Result<(), &'static str> {
    let named = cache
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(&cache_name("")) && name != cache_name(""));
    if cache.parent() != Some(root) || !named {
        return Err("The view's cache must be its own, in the system cache directory.");
    }
    if others
        .iter()
        .any(|other| other.starts_with(cache) || cache.starts_with(other))
    {
        return Err("The view's cache overlaps another of its directories.");
    }
    Ok(())
}

/// What the view must stat to reach its cache: each directory above the
/// resolved cache but /, and each link on the way as the system names it
/// (/var, a link to /private/var), in that order and once each.
fn lookups(cache: &Path, links: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    let mut paths: Vec<std::path::PathBuf> = cache
        .ancestors()
        .skip(1)
        .filter(|up| up.parent().is_some())
        .map(Path::to_path_buf)
        .collect();
    for link in links {
        if !paths.contains(link) {
            paths.push(link.clone());
        }
    }
    paths
}

// All paths have been resolved, including /var's link to /private/var.
fn check_paths(
    home: &Path,
    temp: &Path,
    scratch: &Path,
    package: &Path,
) -> Result<(), &'static str> {
    if home.join("Library").starts_with(package) {
        return Err("The view package would expose your home or Library.");
    }
    if scratch.starts_with(home) || home.starts_with(scratch) {
        return Err("The view's scratch directory overlaps your home.");
    }
    if scratch.parent() != Some(temp) {
        return Err("The view needs a private directory in the system temporary directory.");
    }
    Ok(())
}

// sandbox_check returns 1 for a sandbox, 1 for a denial and 0 for
// an allow. An error (-1) proves none of these.
#[derive(Clone, Copy, Debug)]
struct Checks {
    sandboxed: i32,
    outbound: i32,
    home: i32,
    library: i32,
    scratch: i32,
}

impl Checks {
    fn verify(&self) -> Result<(), &'static str> {
        if self.sandboxed != 1 {
            Err("The view did not start in a sandbox.")
        } else if self.outbound != 1 {
            Err("Could not confirm the view is blocked from the network.")
        } else if self.home != 1 || self.library != 1 {
            Err("Could not confirm the view is blocked from your home and Library.")
        } else if self.scratch != 0 {
            Err("Could not confirm the view can read its scratch directory.")
        } else {
            Ok(())
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::env;
    use std::ffi::{CStr, CString, OsStr};
    use std::io::Write;
    use std::os::fd::{AsRawFd, RawFd};
    use std::os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, PermissionsExt},
        process::CommandExt,
    };
    use std::path::PathBuf;
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::ptr;

    use crate::plugins::Result;
    use crate::view_surface::Service;
    type Init = unsafe extern "C" fn(*const i8, u64, *const *const i8, *mut *mut i8) -> i32;
    type Check = unsafe extern "C" fn(libc::pid_t, *const i8, i32, ...) -> i32;

    // Private SPI. A removed symbol must disable views without keeping
    // Footplate itself from loading.
    fn symbol(name: &CStr) -> Result<*mut libc::c_void> {
        let address = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
        symbol_present(&name.to_string_lossy(), !address.is_null())?;
        Ok(address)
    }

    fn path(name: &Path) -> Result<CString> {
        Ok(CString::new(name.as_os_str().as_bytes())?)
    }

    // Neither the host's HOME nor the child's is evidence of whose files
    // must be out of reach. Copy pw_dir while its backing buffer is live.
    fn home() -> Result<PathBuf> {
        let mut buf = [0i8; 16384];
        let mut entry = std::mem::MaybeUninit::uninit();
        let mut found = ptr::null_mut();
        unsafe {
            if libc::getpwuid_r(
                libc::getuid(),
                entry.as_mut_ptr(),
                buf.as_mut_ptr(),
                buf.len(),
                &mut found,
            ) != 0
                || found.is_null()
                || (*found).pw_dir.is_null()
            {
                return Err("Could not find your home directory.".into());
            }
            let name = Path::new(OsStr::from_bytes(
                CStr::from_ptr((*found).pw_dir).to_bytes(),
            ));
            if !name.is_absolute() {
                return Err("No absolute home directory.".into());
            }
            Ok(name.to_owned())
        }
    }

    // The per-user directory confstr names, as the system names it (on
    // /var, a link): the temporary one or the cache.
    fn user_dir(name: libc::c_int) -> Result<PathBuf> {
        let mut buf = [0u8; libc::PATH_MAX as usize];
        let len = unsafe { libc::confstr(name, buf.as_mut_ptr().cast(), buf.len()) };
        if len < 2 || len > buf.len() {
            return Err("Could not find the system's directories for you.".into());
        }
        Ok(PathBuf::from(OsStr::from_bytes(&buf[..len - 1])))
    }

    fn temp() -> Result<PathBuf> {
        Ok(user_dir(libc::_CS_DARWIN_USER_TEMP_DIR)?.canonicalize()?)
    }

    // The cache root resolved, and the links on the way to it.
    fn cache_root() -> Result<(PathBuf, Vec<PathBuf>)> {
        let named = user_dir(libc::_CS_DARWIN_USER_CACHE_DIR)?;
        let links = named
            .ancestors()
            .filter(|up| std::fs::symlink_metadata(up).is_ok_and(|m| m.file_type().is_symlink()))
            .map(Path::to_path_buf)
            .collect();
        Ok((named.canonicalize()?, links))
    }

    pub(crate) struct Lease {
        id: String,
        _file: File,
    }

    // The Metal cache is per user, even for a proof or a window with
    // another HOME. Its sibling lock must be shared by those too.
    pub(crate) fn lease(id: &str, wait: Duration) -> Result<Lease> {
        let name = pin(id, &cache_name(id))?;
        let (root, _) = cache_root()?;
        let file = exclusive(&root.join(format!(".{name}.lock")), wait)
            .map_err(|why| format!("Could not lock the view. {why}"))?;
        Ok(Lease {
            id: id.to_owned(),
            _file: file,
        })
    }

    // Metal names its cache by the main bundle's CFBundleIdentifier, read
    // here as NSBundle reads it. The plist is sealed by the bundle's
    // signature, which view_install checks before a launch.
    fn bundle_id(package: &Path) -> Result<String> {
        use objc2_foundation::{NSBundle, NSString};
        let bundle = package.join(BUNDLE);
        let bundle = NSString::from_str(bundle.to_str().ok_or("Invalid view path.")?);
        let id = NSBundle::bundleWithPath(&bundle)
            .and_then(|bundle| bundle.bundleIdentifier())
            .ok_or("The view's bundle names no identifier.")?;
        Ok(id.to_string())
    }

    // Removes what stands at `dir`, never following a link there. A view
    // can make its cache directories read-only, so make each real directory
    // traversable and removable before descending into it.
    pub(crate) fn empty(dir: &Path) -> io::Result<()> {
        let metadata = match std::fs::symlink_metadata(dir) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        if metadata.file_type().is_dir() {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
            for entry in std::fs::read_dir(dir)? {
                empty(&entry?.path())?;
            }
            std::fs::remove_dir(dir)
        } else {
            std::fs::remove_file(dir)
        }
    }

    /// A GPU view's Metal cache, made empty for one launch and emptied
    /// again when the view ends, so that nothing of it outlives the view.
    pub(crate) struct Cache {
        dir: PathBuf,
    }

    impl Cache {
        fn new(package: &Path, id: &str, home: &Path, scratch: &Path) -> Result<Self> {
            let name = pin(id, &bundle_id(package)?)?;
            let (root, _) = cache_root()?;
            let dir = root.join(name);
            check_cache(&root, &dir, &[home, scratch, package])?;
            empty(&dir).map_err(|why| format!("Could not empty the view's cache: {why}"))?;
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&dir)
                .map_err(|why| format!("Could not make the view's cache: {why}"))?;
            Ok(Self { dir })
        }

        fn clear(&mut self) -> io::Result<()> {
            empty(&self.dir)
        }
    }

    impl Drop for Cache {
        fn drop(&mut self) {
            if let Err(why) = self.clear() {
                eprintln!("footplate: could not clear the view's cache: {why}");
            }
        }
    }

    fn checker() -> Result<Check> {
        Ok(unsafe { std::mem::transmute::<*mut libc::c_void, Check>(symbol(c"sandbox_check")?) })
    }

    fn verify(check: Check, child: &Child, home: &Path, scratch: &Path) -> Result<()> {
        // The variadic argument for SANDBOX_FILTER_PATH is the path's
        // C string. SANDBOX_FILTER_NONE takes no argument.
        let pid = child.id() as libc::pid_t;
        let read = |name: &Path| -> Result<i32> {
            Ok(unsafe { check(pid, c"file-read-data".as_ptr(), 1, path(name)?.as_ptr()) })
        };
        let checks = Checks {
            sandboxed: unsafe { check(pid, ptr::null(), 0) },
            outbound: unsafe { check(pid, c"network-outbound".as_ptr(), 0) },
            home: read(home)?,
            library: read(&home.join("Library"))?,
            scratch: read(scratch)?,
        };
        eprintln!(
            "pid {pid} before request, pw_dir {}, scratch {}, {checks:?}",
            home.display(),
            scratch.display()
        );
        Ok(checks.verify()?)
    }

    pub(crate) struct View {
        pub(crate) child: Child,
        pub(crate) service: Option<Service>,
        _scratch: tempfile::TempDir,
        _cache: Option<Cache>,
        // Fields drop in order, after Drop has reaped the child.
        _lease: Option<Lease>,
    }

    impl View {
        // Normal shutdown reports cleanup errors to the caller. Drop remains
        // the fallback for every early return and still reports a failure.
        pub(crate) fn finish(&mut self) -> io::Result<ExitStatus> {
            let status = self.child.wait()?;
            if let Some(cache) = &mut self._cache {
                cache.clear()?;
            }
            Ok(status)
        }
    }

    // A failed check, a broken pipe and the normal end of a view all
    // reap the child before releasing the directories it could write to.
    impl Drop for View {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn environment(command: &mut Command, dir: &Path, fd: RawFd, service: Option<&str>) {
        command
            .env_clear()
            .env("HOME", dir)
            .env("TMPDIR", dir)
            .env("PATH", "/usr/bin:/bin")
            .env(STATUS, fd.to_string());
        if let Some(name) = service {
            command.env(SERVICE, name);
        }
    }

    /// A GPU view with a lease gets its own Metal cache. The cage proof
    /// has no catalog id and gets no cache.
    pub(crate) fn launch(
        name: &str,
        package: &Path,
        lease: Option<Lease>,
        service: Option<Service>,
        stderr: Stdio,
    ) -> Result<View> {
        let profile = Profile::parse(name)?;
        let check = checker()?;
        let home = home()?.canonicalize()?;
        let temp = temp()?;
        let scratch = tempfile::Builder::new()
            .prefix("view-")
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir_in(&temp)?;
        let dir = scratch.path().canonicalize()?;
        let package = package.canonicalize()?;
        check_paths(&home, &temp, &dir, &package)?;
        let render = package.join(RENDER);
        if render.canonicalize()? != render || !render.is_file() {
            return Err("The view needs its own render executable.".into());
        }
        let cache = match (profile, &lease) {
            (Profile::Gpu, Some(lease)) => Some(Cache::new(&package, &lease.id, &home, &dir)?),
            _ => None,
        };

        let (mut reader, writer) = io::pipe()?;
        let fd = writer.as_raw_fd();
        let mut command = Command::new(env::current_exe()?);
        command
            .args(["--view-cage", name, "--package"])
            .arg(&package);
        if let Some(cache) = &cache {
            command.arg("--cache").arg(&cache.dir);
        }
        command
            .arg("--")
            .arg(render)
            .current_dir(&package)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr);
        environment(
            &mut command,
            &dir,
            fd,
            service.as_ref().map(|s| s.name.as_str()),
        );
        // The writer must survive just the first exec. Change its flag
        // only in the forked child so another spawn cannot inherit it.
        unsafe {
            command.pre_exec(move || {
                if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut view = View {
            child: command.spawn()?,
            service,
            _scratch: scratch,
            _cache: cache,
            _lease: lease,
        };
        drop(writer);
        let mut poll = libc::pollfd {
            fd: reader.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut poll, 1, 10000) } != 1 {
            return Err("No answer from the view launcher.".into());
        }
        launcher_status(&mut reader)?;
        verify(check, &view.child, &home, &dir)?;
        if view.child.try_wait()?.is_some() {
            return Err("The view stopped before the first request.".into());
        }
        Ok(view)
    }

    const RENDER: &str = "Render.app/Contents/MacOS/render";
    const BUNDLE: &str = "Render.app";
    const SERVICE: &str = "FOOTPLATE_CAGE_SERVICE";
    const STATUS: &str = "FOOTPLATE_CAGE_STATUS";

    // The descriptor limit can be lowered after opening a file. Inspect
    // the actual table in the single-threaded trampoline and refuse a
    // truncated list. Only stdio and the close-on-exec writer may stay.
    fn close_others(status: RawFd) -> Result<()> {
        let mut files = [libc::proc_fdinfo {
            proc_fd: 0,
            proc_fdtype: 0,
        }; 256];
        let capacity = size_of_val(&files) as i32;
        let bytes = unsafe {
            libc::proc_pidinfo(
                libc::getpid(),
                libc::PROC_PIDLISTFDS,
                0,
                files.as_mut_ptr().cast(),
                capacity,
            )
        };
        if bytes <= 0 || bytes >= capacity || bytes % libc::PROC_PIDLISTFD_SIZE != 0 {
            return Err("Could not list the view launcher's open files.".into());
        }
        for file in &files[..(bytes / libc::PROC_PIDLISTFD_SIZE) as usize] {
            let fd = file.proc_fd;
            if fd > 2 && fd != status && unsafe { libc::close(fd) } != 0 {
                return Err(io::Error::last_os_error().into());
            }
        }
        Ok(())
    }

    fn trampoline(fd: RawFd, args: &[String]) -> Result<()> {
        if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
            return Err(io::Error::last_os_error().into());
        }
        let (name, flag, package, cache, dash, render) = match args {
            [name, flag, package, dash, render] => (name, flag, package, None, dash, render),
            [name, flag, package, word, cache, dash, render] if word == "--cache" => {
                (name, flag, package, Some(cache), dash, render)
            }
            _ => return Err("Expected a profile, package and executable.".into()),
        };
        let profile = Profile::parse(name)?;
        let package = Path::new(package).canonicalize()?;
        let render = Path::new(render).canonicalize()?;
        if flag != "--package" || dash != "--" || render != package.join(RENDER) {
            return Err("The executable must belong to this view.".into());
        }
        let scratch = PathBuf::from(env::var("HOME")?).canonicalize()?;
        let person = home()?.canonicalize()?;
        check_paths(&person, &temp()?, &scratch, &package)?;
        // The host made the cache. It must be a directory, not a link, in
        // the cache root, and only a GPU view's.
        let mut named = vec![
            (c"PACKAGE".to_owned(), path(&package)?),
            (c"RENDER".to_owned(), path(&render)?),
            (c"SCRATCH".to_owned(), path(&scratch)?),
        ];
        // The launcher starts with env_clear. Only the host sets this
        // parameter, and the final exec's environment omits it.
        let service = env::var_os(SERVICE);
        if let Some(name) = &service {
            named.push((c"SERVICE".to_owned(), CString::new(name.as_bytes())?));
        }
        let mut ups = None;
        if let Some(cache) = cache {
            let cache = Path::new(cache);
            let (root, links) = cache_root()?;
            if profile != Profile::Gpu
                || !std::fs::symlink_metadata(cache).is_ok_and(|m| m.is_dir())
                || cache.canonicalize()? != cache
            {
                return Err("The view's cache must be a GPU view's own directory.".into());
            }
            check_cache(&root, cache, &[&person, &scratch, &package])?;
            let up = lookups(cache, &links);
            ups = Some(up.len());
            named.push((c"CACHE".to_owned(), path(cache)?));
            for (i, dir) in up.iter().enumerate() {
                named.push((CString::new(format!("UP{i}"))?, path(dir)?));
            }
        }
        let scratch = path(&scratch)?;
        let render = path(&render)?;
        let mut params: Vec<*const i8> = named
            .iter()
            .flat_map(|(key, value)| [key.as_ptr(), value.as_ptr()])
            .collect();
        params.push(ptr::null());
        let rules = CString::new(profile.text(ups, service.is_some()))?;
        let init = unsafe {
            std::mem::transmute::<*mut libc::c_void, Init>(symbol(c"sandbox_init_with_parameters")?)
        };
        let home = CString::new(format!("HOME={}", scratch.to_str()?))?;
        let tmp = CString::new(format!("TMPDIR={}", scratch.to_str()?))?;
        // Signalbox uses Bevy, which otherwise looks beside the
        // executable. B1 seals the kit in Contents/Resources.
        let assets = CString::new(format!(
            "BEVY_ASSET_ROOT={}/Render.app/Contents/Resources",
            package.to_str().ok_or("Invalid view path.")?
        ))?;
        let env = [
            c"PATH=/usr/bin:/bin".as_ptr(),
            home.as_ptr(),
            tmp.as_ptr(),
            assets.as_ptr(),
            ptr::null(),
        ];
        let argv = [render.as_ptr(), ptr::null()];

        close_others(fd)?;
        unsafe {
            if init(rules.as_ptr(), 0, params.as_ptr(), ptr::null_mut()) != 0 {
                return Err("Seatbelt refused the view profile.".into());
            }
            libc::execve(render.as_ptr(), argv.as_ptr(), env.as_ptr());
        }
        Err(io::Error::last_os_error().into())
    }

    // B2 drives a single request. The frame bytes belong to the caller.
    fn proof(args: &[String]) -> Result<()> {
        let [name, flag, package] = args else {
            return Err("Expected cpu or gpu and --package DIR.".into());
        };
        if flag != "--package" {
            return Err("Expected --package DIR.".into());
        }
        let mut view = launch(name, Path::new(package), None, None, Stdio::inherit())?;
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        view.child
            .stdin
            .take()
            .unwrap()
            .write_all(line.as_bytes())?;
        io::copy(&mut view.child.stdout.take().unwrap(), &mut io::stdout())?;
        let exit = view.finish()?;
        if !exit.success() {
            return Err(format!("The view stopped with {exit}.").into());
        }
        Ok(())
    }

    pub fn dispatch() {
        let flag = env::args_os().nth(1);
        let cage = flag.as_deref() == Some(OsStr::new("--view-cage"));
        if !cage && flag.as_deref() != Some(OsStr::new("--view-proof")) {
            return;
        }
        let args = env::args_os()
            .skip(2)
            .map(|arg| {
                arg.into_string()
                    .map_err(|_| "Invalid view argument.".into())
            })
            .collect::<Result<Vec<_>>>();
        let result = if cage {
            let fd = env::var(STATUS)
                .ok()
                .and_then(|s| s.parse::<RawFd>().ok())
                .filter(|&fd| fd > 2);
            match fd {
                Some(fd) => {
                    let result = args.and_then(|args| trampoline(fd, &args));
                    let message = match &result {
                        Err(why) => why.to_string(),
                        Ok(()) => "The view did not start.".to_owned(),
                    };
                    let bytes = if message.is_empty() {
                        b"Unknown failure".as_slice()
                    } else {
                        message.as_bytes()
                    };
                    unsafe {
                        libc::write(fd, bytes.as_ptr().cast(), bytes.len().min(512));
                    }
                    result
                }
                None => Err("Missing view status pipe.".into()),
            }
        } else {
            args.and_then(|args| proof(&args))
        };
        if let Err(why) = result {
            eprintln!("footplate: {why}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }

    #[test]
    fn an_uncaged_child_is_refused_before_the_first_request() {
        let mut command = Command::new("/bin/cat");
        for service in [Some("dev.yardr.footplate.lines.1.2"), None] {
            environment(&mut command, Path::new("/scratch"), 3, service);
            let lookup = command
                .get_envs()
                .find(|(key, _)| *key == SERVICE)
                .and_then(|(_, value)| value);
            assert_eq!(lookup, service.map(OsStr::new));
        }
        let mut child = command.env_clear().stdin(Stdio::piped()).spawn().unwrap();
        let result = verify(
            checker().unwrap(),
            &child,
            &home().unwrap(),
            &temp().unwrap(),
        );
        child.wait().unwrap();
        assert_eq!(
            result.unwrap_err().to_string(),
            "The view did not start in a sandbox."
        );
    }

    #[test]
    fn cache_emptying_removes_read_only_tree_without_following_links() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let parent = tempfile::tempdir().unwrap();
        let cache = parent.path().join("cache");
        let metal = cache.join("com.apple.metal");
        std::fs::create_dir_all(&metal).unwrap();
        std::fs::write(metal.join("shader.bin"), b"shader").unwrap();

        let outside = parent.path().join("outside");
        std::fs::write(&outside, b"keep").unwrap();
        symlink(&outside, metal.join("outside-link")).unwrap();
        std::fs::set_permissions(&metal, std::fs::Permissions::from_mode(0o400)).unwrap();
        std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o500)).unwrap();

        empty(&cache).unwrap();

        assert!(!cache.exists());
        assert_eq!(std::fs::read(&outside).unwrap(), b"keep");

        for (name, succeeds) in [("true", true), ("false", false)] {
            let cache = parent.path().join(format!("cache-{name}"));
            std::fs::create_dir(&cache).unwrap();
            std::fs::write(cache.join("shader.bin"), b"shader").unwrap();
            let child = Command::new(format!("/usr/bin/{name}")).spawn().unwrap();
            let mut view = View {
                child,
                service: None,
                _scratch: tempfile::tempdir().unwrap(),
                _cache: Some(Cache { dir: cache.clone() }),
                _lease: None,
            };
            assert_eq!(view.finish().unwrap().success(), succeeds);
            assert!(!cache.exists());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_metal_gets_the_gpu() {
        assert!(Profile::parse("auto").is_err());
        for (name, cache) in [
            ("cpu", None),
            ("cpu", Some(2)),
            ("gpu", None),
            ("gpu", Some(2)),
        ] {
            let profile = Profile::parse(name).unwrap();
            let rules = profile.text(cache, false);
            let extra = concat!(
                "(allow mach-lookup (global-name (param \"SERVICE\")))\n",
                "(allow iokit-open (iokit-user-client-class \"IOSurfaceRootUserClient\"))\n"
            );
            assert!(!rules.contains("SERVICE"));
            assert_eq!(profile.text(cache, true).replacen(extra, "", 1), rules);
            assert!(profile.text(cache, true).contains(extra));
            assert!(rules.starts_with("(version 1)\n(deny default)"));
            assert!(rules.contains(r#"(allow process-exec (literal (param "RENDER")))"#));
            // A GPU view with a cache writes there as well, and stats only
            // the directories above it: never all file-read-metadata.
            let cached = name == "gpu" && cache.is_some();
            assert_eq!(rules.matches("file-write").count(), 1 + cached as usize);
            assert!(rules.contains(r#"file-write* (subpath (param "SCRATCH"))"#));
            assert_eq!(
                rules.contains(r#"(allow file-read* file-write* (subpath (param "CACHE")))"#),
                cached
            );
            assert_eq!(rules.contains("com.apple.bsd.dirhelper"), cached);
            assert_eq!(
                rules.contains(
                    r#"(allow file-read-metadata (literal (param "UP0")) (literal (param "UP1")))"#
                ),
                cached
            );
            assert!(!rules.contains("UP2"));
            assert_eq!(rules.matches("file-read-metadata").count(), cached as usize);
            for forbidden in [
                "network",
                "process-fork",
                "pasteboard",
                "windowserver",
                "IOSurface",
                "/Users",
            ] {
                assert!(!rules.contains(forbidden));
            }
            for metal in ["(allow iokit", "AGXDeviceUserClient", "MTLCompilerService"] {
                assert_eq!(rules.contains(metal), name == "gpu");
            }
        }
    }

    #[test]
    fn a_scratch_directory_is_private_and_outside_home() {
        let home = Path::new("people/me");
        let temp = Path::new("people/me_tmp");
        let package = home.join("Library/Views/dist");
        let scratch = temp.join("new");
        assert!(check_paths(home, temp, &scratch, &package).is_ok());
        for exposed in [home, Path::new("people"), Path::new("people/me/Library")] {
            assert!(check_paths(home, temp, &scratch, exposed).is_err());
        }
        for bad in [
            home,
            temp,
            Path::new("people"),
            Path::new("people/me/tmp"),
            Path::new("another/new"),
        ] {
            assert!(check_paths(home, temp, bad, &package).is_err());
        }
    }

    #[test]
    fn a_cache_is_the_view_s_own_and_named_by_its_id() {
        assert_eq!(
            pin("signalbox", "dev.yardr.footplate.view.signalbox").unwrap(),
            "dev.yardr.footplate.view.signalbox"
        );
        for (id, bundle) in [
            ("signalbox", "dev.yardr.footplate.view.other"),
            ("signalbox", "com.apple.Safari"),
            ("", "dev.yardr.footplate.view."),
            ("../x", "dev.yardr.footplate.view.../x"),
            ("a.b", "dev.yardr.footplate.view.a.b"),
            ("Box", "dev.yardr.footplate.view.Box"),
        ] {
            assert!(pin(id, bundle).is_err(), "{id} {bundle}");
        }

        let root = Path::new("/private/var/folders/xy/z/C");
        let cache = root.join("dev.yardr.footplate.view.signalbox");
        let home = Path::new("/Users/me");
        assert!(check_cache(root, &cache, &[home]).is_ok());
        for bad in [
            root.to_path_buf(),
            root.join("dev.yardr.footplate.view."),
            root.join("com.apple.metal"),
            root.join("x/dev.yardr.footplate.view.signalbox"),
            Path::new("/Users/me/dev.yardr.footplate.view.signalbox").to_path_buf(),
        ] {
            assert!(check_cache(root, &bad, &[home]).is_err(), "{bad:?}");
        }
        assert!(check_cache(root, &cache, &[&cache.join("scratch")]).is_err());
        assert!(check_cache(root, &cache, &[root]).is_err());

        let dir = tempfile::tempdir().unwrap();
        let lock = |id| exclusive(&dir.path().join(cache_name(id)), Duration::ZERO);
        let held = lock("signalbox").unwrap();
        assert!(
            lock("signalbox")
                .unwrap_err()
                .to_string()
                .contains("still open")
        );
        assert!(lock("another").is_ok());
        drop(held);
        // A child forked by another test can keep the lock until exec.
        exclusive(
            &dir.path().join(cache_name("signalbox")),
            Duration::from_secs(5),
        )
        .unwrap();

        // (r) of footplate-qxxb: /var, /private, down to C, and no more.
        let ups = lookups(&cache, &[Path::new("/var").to_path_buf()]);
        let want: Vec<&Path> = [
            "/private/var/folders/xy/z/C",
            "/private/var/folders/xy/z",
            "/private/var/folders/xy",
            "/private/var/folders",
            "/private/var",
            "/private",
            "/var",
        ]
        .into_iter()
        .map(Path::new)
        .collect();
        assert_eq!(ups, want);
        assert_eq!(lookups(&cache, &[root.to_path_buf()]).len(), 6);
    }

    #[test]
    fn every_check_must_answer() {
        let good = Checks {
            sandboxed: 1,
            outbound: 1,
            home: 1,
            library: 1,
            scratch: 0,
        };
        assert!(good.verify().is_ok());
        for bad in [-1, 0, 2] {
            for failed in [
                Checks {
                    sandboxed: bad,
                    ..good
                },
                Checks {
                    outbound: bad,
                    ..good
                },
                Checks { home: bad, ..good },
                Checks {
                    library: bad,
                    ..good
                },
            ] {
                assert!(failed.verify().is_err());
            }
        }
        for bad in [-1, 1, 2] {
            let failed = Checks {
                scratch: bad,
                ..good
            };
            assert!(failed.verify().is_err());
        }
    }

    #[test]
    fn launcher_status_waits_for_eof_or_a_refusal() {
        let mut exec_succeeded = std::io::Cursor::new([]);
        launcher_status(&mut exec_succeeded).unwrap();
        for symbol in ["sandbox_check", "sandbox_init_with_parameters"] {
            let why = symbol_present(symbol, false).unwrap_err();
            assert!(why.contains(symbol));
            let err = launcher_status(&mut why.as_bytes()).unwrap_err();
            assert!(err.to_string().contains(&why));
        }
        assert!(launcher_status(&mut &[1u8][..]).is_err());
    }
}
