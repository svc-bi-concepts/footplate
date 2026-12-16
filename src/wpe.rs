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
//! The rules are plain functions, tested on any system; what calls the
//! system sits behind `cfg(target_os = "linux")`.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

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
    /// The build's hash (`build_hash`), None where a file of it could not
    /// be found or read.
    pub hash: Option<String>,
}

/// A WPE build a Linux proof passed on, by the hash of its files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvedWpe {
    /// `build_hash` of the build's files.
    pub hash: &'static str,
    /// What a person reads of it: the system and the package versions. Not
    /// matched, since a rebuild under the same versions changes the hash.
    pub label: &'static str,
    /// The bead whose note holds the proof's output.
    pub bead: &'static str,
}

/// The WPE builds a page is drawn on: none yet.
pub const PROVED_WPE: &[ProvedWpe] = &[];

/// Whether a page is drawn on the build of `hash`: an exact match against
/// `proved`. No hash is no build, and matches nothing. The list is a
/// parameter, so that a second source (a pass kept on this machine) can
/// stand beside the compiled one.
pub fn wpe_allowed(proved: &[ProvedWpe], hash: Option<&str>) -> bool {
    hash.is_some_and(|hash| !hash.is_empty() && proved.iter().any(|p| p.hash == hash))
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
/// WebKit, libsoup and libgio and the paths WebKit was built with for
/// `bwrap` and `xdg-dbus-proxy`.
pub(crate) fn hashed_paths(
    webkit: &Path,
    soup: &Path,
    gio: &Path,
    bwrap: &Path,
    dbus_proxy: &Path,
) -> Vec<PathBuf> {
    let beside = webkit
        .parent()
        .unwrap_or(Path::new("/"))
        .join("wpe-webkit-2.0");
    vec![
        webkit.to_path_buf(),
        beside.join("WPEWebProcess"),
        beside.join("WPENetworkProcess"),
        beside.join("WPEGPUProcess"),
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

/// The absolute path ending in `/<program>` that the library's bytes hold
/// as a string of their own, which is where WebKit was built to start it
/// (`BWRAP_EXECUTABLE`, `DBUS_PROXY_EXECUTABLE`); `/usr/bin/<program>`
/// where they hold none.
pub(crate) fn built_path(library: &[u8], program: &str) -> PathBuf {
    let tail = format!("/{program}");
    library
        .split(|byte| *byte == 0)
        .find(|text| {
            text.starts_with(b"/")
                && text.ends_with(tail.as_bytes())
                && text.iter().all(|byte| byte.is_ascii_graphic())
        })
        .map(|text| PathBuf::from(String::from_utf8_lossy(text).into_owned()))
        .unwrap_or_else(|| PathBuf::from("/usr/bin").join(program))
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

/// The line the log keeps of what was read, for a person to check.
pub(crate) fn found_line(found: Option<&Found>) -> String {
    match found {
        None => format!("no WPE WebKit ({LIBRARY} did not open)"),
        Some(found) => format!(
            "WPE WebKit {}, WPEPlatform {}, os {}, sandbox {}, build {}",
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
            found.hash.as_deref().unwrap_or("not hashed"),
        ),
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
    struct Library(*mut c_void);

    impl Library {
        fn open(name: &CStr) -> Option<Library> {
            // SAFETY: a C string; the handle is checked before use.
            let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            (!handle.is_null()).then_some(Library(handle))
        }

        /// The address of `symbol` in the library or one it loaded.
        fn symbol(&self, symbol: &CStr) -> Option<*mut c_void> {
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
        let bwrap = built_path(&bytes, "bwrap");
        let dbus_proxy = built_path(&bytes, "xdg-dbus-proxy");
        drop(bytes);
        build_hash(&hashed_paths(&webkit, &soup, &gio, &bwrap, &dbus_proxy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stand_ins(dir: &Path) -> Vec<PathBuf> {
        let lib = dir.join("lib");
        let bin = dir.join("bin");
        std::fs::create_dir_all(lib.join("wpe-webkit-2.0/injected-bundle")).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let webkit = lib.join(LIBRARY);
        let paths = hashed_paths(
            &webkit,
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
        let paths = stand_ins(dir.path());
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
        assert_eq!(build_hash(&stand_ins(other.path())), Some(first.clone()));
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
        let listed = [ProvedWpe {
            hash: "ab12",
            label: "arch wpewebkit 2.54.5-2",
            bead: "footplate-tqr5",
        }];
        assert!(wpe_allowed(&listed, Some("ab12")));
        for hash in [Some("ab13"), Some("AB12"), Some("ab1"), Some(""), None] {
            assert!(!wpe_allowed(&listed, hash), "{hash:?}");
        }
        assert!(!wpe_allowed(&[], Some("ab12")));
        assert!(PROVED_WPE.is_empty());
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
    fn the_sandbox_s_programs_are_where_webkit_was_built_to_start_them() {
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
            hash: Some("ab12".into()),
        };
        assert_eq!(
            found_line(Some(&found)),
            "WPE WebKit 2.54.5, WPEPlatform yes, os arch, sandbox on, build ab12"
        );
        let found = Found {
            platform: false,
            os: String::new(),
            sandbox_off: true,
            hash: None,
            ..found
        };
        assert_eq!(
            found_line(Some(&found)),
            "WPE WebKit 2.54.5, WPEPlatform no, os unknown, sandbox off, build not hashed"
        );
    }
}
