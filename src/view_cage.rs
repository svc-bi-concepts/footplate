//! The Mac Lines view proof. The child applies Seatbelt to itself before
//! exec. The host keeps the request until the kernel answers for that pid.

use std::path::Path;

fn launcher_failed(reader: &mut impl std::io::Read) -> std::io::Result<bool> {
    let mut failure = [0u8; 1];
    Ok(reader.read(&mut failure)? != 0)
}

#[cfg(target_os = "macos")]
pub use mac::dispatch;
// The install proof (view_install.rs) starts its view through this cage.
#[cfg(target_os = "macos")]
pub(crate) use mac::launch;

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
    // need explicit denials even with deny default.
    fn text(self) -> String {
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
        }
        rules
    }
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
    use std::io::{self, Write};
    use std::os::fd::{AsRawFd, RawFd};
    use std::os::unix::{ffi::OsStrExt, process::CommandExt};
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::ptr;

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
    type Init = unsafe extern "C" fn(*const i8, u64, *const *const i8, *mut *mut i8) -> i32;
    type Check = unsafe extern "C" fn(libc::pid_t, *const i8, i32, ...) -> i32;

    // Private SPI. A removed symbol must disable views without keeping
    // Footplate itself from loading.
    fn symbol(name: &CStr) -> Result<*mut libc::c_void> {
        let address = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
        if address.is_null() {
            return Err(format!("This Mac lacks {}.", name.to_string_lossy()).into());
        }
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

    fn temp() -> Result<PathBuf> {
        let mut buf = [0u8; libc::PATH_MAX as usize];
        let len = unsafe {
            libc::confstr(
                libc::_CS_DARWIN_USER_TEMP_DIR,
                buf.as_mut_ptr().cast(),
                buf.len(),
            )
        };
        if len < 2 || len > buf.len() {
            return Err("Could not find the system temporary directory.".into());
        }
        Ok(Path::new(OsStr::from_bytes(&buf[..len - 1])).canonicalize()?)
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
        _scratch: tempfile::TempDir,
    }

    // A failed check, a broken pipe and the normal end of a view all
    // reap the child before releasing the directory it could write to.
    impl Drop for View {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    pub(crate) fn launch(name: &str, package: &Path) -> Result<View> {
        Profile::parse(name)?;
        let check = checker()?;
        let home = home()?;
        let temp = temp()?;
        let scratch = tempfile::Builder::new()
            .prefix("view-")
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir_in(&temp)?;
        let dir = scratch.path().canonicalize()?;
        let package = package.canonicalize()?;
        check_paths(&home.canonicalize()?, &temp, &dir, &package)?;
        let render = package.join(RENDER);
        if render.canonicalize()? != render || !render.is_file() {
            return Err("The view needs its own render executable.".into());
        }

        let (mut reader, writer) = io::pipe()?;
        let fd = writer.as_raw_fd();
        let mut command = Command::new(env::current_exe()?);
        command
            .args(["--view-cage", name, "--package"])
            .arg(&package)
            .arg("--")
            .arg(render)
            .env_clear()
            .env("HOME", &dir)
            .env("TMPDIR", &dir)
            .env("PATH", "/usr/bin:/bin")
            .env(STATUS, fd.to_string())
            .current_dir(&package)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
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
            _scratch: scratch,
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
        if launcher_failed(&mut reader)? {
            return Err("The view launcher could not sandbox or start the view.".into());
        }
        verify(check, &view.child, &home, &dir)?;
        if view.child.try_wait()?.is_some() {
            return Err("The view stopped before the first request.".into());
        }
        Ok(view)
    }

    const RENDER: &str = "Render.app/Contents/MacOS/render";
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
        let [name, flag, package, dash, render] = args else {
            return Err("Expected a profile, package and executable.".into());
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
        let package = path(&package)?;
        let render = path(&render)?;
        let scratch = path(&scratch)?;
        let params = [
            c"PACKAGE".as_ptr(),
            package.as_ptr(),
            c"RENDER".as_ptr(),
            render.as_ptr(),
            c"SCRATCH".as_ptr(),
            scratch.as_ptr(),
            ptr::null(),
        ];
        let rules = CString::new(profile.text())?;
        let init = unsafe {
            std::mem::transmute::<*mut libc::c_void, Init>(symbol(c"sandbox_init_with_parameters")?)
        };
        let home = CString::new(format!("HOME={}", scratch.to_str()?))?;
        let tmp = CString::new(format!("TMPDIR={}", scratch.to_str()?))?;
        let env = [
            c"PATH=/usr/bin:/bin".as_ptr(),
            home.as_ptr(),
            tmp.as_ptr(),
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
        let mut view = launch(name, Path::new(package))?;
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        view.child
            .stdin
            .take()
            .unwrap()
            .write_all(line.as_bytes())?;
        io::copy(&mut view.child.stdout.take().unwrap(), &mut io::stdout())?;
        let exit = view.child.wait()?;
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
                    unsafe {
                        libc::write(fd, [1u8].as_ptr().cast(), 1);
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
        let mut child = Command::new("/bin/cat")
            .env_clear()
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_metal_gets_the_gpu() {
        assert!(Profile::parse("auto").is_err());
        for name in ["cpu", "gpu"] {
            let rules = Profile::parse(name).unwrap().text();
            assert!(rules.starts_with("(version 1)\n(deny default)"));
            assert!(rules.contains(r#"(allow process-exec (literal (param "RENDER")))"#));
            assert_eq!(rules.matches("file-write").count(), 1);
            assert!(rules.contains(r#"file-write* (subpath (param "SCRATCH"))"#));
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
    fn launcher_status_waits_for_eof_or_a_failure_byte() {
        let mut exec_succeeded = std::io::Cursor::new([]);
        assert!(!launcher_failed(&mut exec_succeeded).unwrap());

        let mut exec_failed = std::io::Cursor::new([1]);
        assert!(launcher_failed(&mut exec_failed).unwrap());
    }
}
