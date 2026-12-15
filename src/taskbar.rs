//! The icon and the name a Linux desktop shows for the window, in its
//! taskbar, dock or window list. gpui's window options have no icon, and a
//! Linux desktop takes one from two places, so both are filled when the
//! window opens:
//!
//! - the desktop entry whose id is the window's (`footplate`), with the icon
//!   it names. A Wayland compositor has nothing else to go by, and GNOME and
//!   KDE go by it under X11 too. There is no installer to put it there, so
//!   the program does, under the person's own data directory. An entry
//!   already there that shows in the menu of applications is left alone: the
//!   person put it there, as the Linux archive has them do. So is the place
//!   of one that a package put in a system data directory and that shows: the
//!   program's own would hide it, so it is not written, and one from an
//!   earlier start is taken away.
//! - under X11, the window's `_NET_WM_ICON` property, which is all a panel
//!   that reads no desktop entries has.
//!
//! What can be said without a desktop is in plain functions, tested on any
//! system; the rest is for Linux only.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};

/// The icon as a file is this size: assets/icon-512.png.
const ICON_SIZE: u32 = 512;

/// Linux desktop themes expect the installed icon in the conventional
/// 512px hicolor directory: the full tile (assets/footplate.svg), rendered
/// at that size.
pub const ICON: &[u8] = include_bytes!("../assets/icon-512.png");

/// The small tile (assets/footplate-small.svg) rendered at 16 and at 32
/// pixels: the line 112 thick where the full tile's is 80, so that it does
/// not go faint. The style guide draws those two sizes from it and every
/// size above from the full tile, so the 16 and 32 pixel hicolor directories
/// hold these, and so does the window's 32 pixel icon under X11.
const ICON_SMALL_16: &[u8] = include_bytes!("../assets/icon-small-16.png");
const ICON_SMALL_32: &[u8] = include_bytes!("../assets/icon-small-32.png");

/// Where a person's own desktop entries and icons are: `$XDG_DATA_HOME`
/// when it is an absolute path, `~/.local/share` otherwise (the XDG base
/// directory specification, which has a relative one ignored).
pub fn data_home(xdg_data_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let absolute = |dir: OsString| Some(PathBuf::from(dir)).filter(|dir| dir.is_absolute());
    xdg_data_home
        .and_then(absolute)
        .or_else(|| Some(home.and_then(absolute)?.join(".local/share")))
}

/// The system data directories, in the order they are searched:
/// `$XDG_DATA_DIRS` split at the colons, its relative entries ignored (the
/// XDG base directory specification), `/usr/local/share:/usr/share` where it
/// is unset or empty.
pub fn data_dirs(xdg_data_dirs: Option<OsString>) -> Vec<PathBuf> {
    let set = xdg_data_dirs.filter(|dirs| !dirs.is_empty());
    let dirs = set.unwrap_or_else(|| OsString::from("/usr/local/share:/usr/share"));
    std::env::split_paths(&dirs)
        .filter(|dir| dir.is_absolute())
        .collect()
}

/// The desktop entry of the program at `exe`, or none for a path a desktop
/// entry cannot hold. A desktop finds it by the window's id, which is the
/// file's name and `StartupWMClass`. It is for the window that is open, not
/// for a launcher (`NoDisplay`): the binary is wherever it was built, and an
/// entry in the menu is the Linux archive's to offer
/// (`assets/linux/footplate.desktop`), for the person to copy into their data
/// directory.
pub fn entry(name: &str, exe: &Path) -> Option<String> {
    let exec = exec(exe)?;
    Some(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Comment=Talk with the crew of a yardr yard\n\
         Exec={exec}\n\
         Icon={name}\n\
         Terminal=false\n\
         Categories=Network;Chat;\n\
         StartupWMClass={name}\n\
         NoDisplay=true\n"
    ))
}

/// A program's path as the `Exec` key takes it: in double quotes, with a
/// backslash before each character that means something within them, those
/// backslashes doubled as in every string of a desktop entry, and `%`, which
/// starts a field code, doubled too.
fn exec(exe: &Path) -> Option<String> {
    let path = exe.to_str()?;
    if path.contains(['\n', '\r']) {
        return None;
    }
    let mut quoted = String::from("\"");
    for letter in path.chars() {
        match letter {
            '"' | '`' | '$' => quoted.push_str("\\\\"),
            '\\' => quoted.push_str("\\\\\\"),
            '%' => quoted.push('%'),
            _ => {}
        }
        quoted.push(letter);
    }
    quoted.push('"');
    Some(quoted)
}

/// Whether `text` is a desktop entry that shows in the menu of applications.
/// The program's own is `NoDisplay`; one that is not was put there on purpose.
/// A file that is no entry at all (a copy that did not finish) shows nothing,
/// and is made over.
fn shown(text: &str) -> bool {
    let (desktop_entry, no_display, _) = flags(text);
    desktop_entry && !no_display
}

/// Whether `text` is a desktop entry that shows in the menu of applications
/// as a desktop that reads the system's directories judges it: `Hidden=true`
/// deletes the entry, and masks any later one of the same id.
fn shown_in_system(text: &str) -> bool {
    let (desktop_entry, no_display, hidden) = flags(text);
    desktop_entry && !no_display && !hidden
}

/// Whether `text` has a `[Desktop Entry]` group, and whether that group says
/// `NoDisplay=true` and `Hidden=true`.
fn flags(text: &str) -> (bool, bool, bool) {
    let mut desktop_entry = false;
    let mut in_desktop_entry = false;
    let mut no_display = false;
    let mut hidden = false;
    for line in text.lines().map(str::trim) {
        if let Some(section) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            in_desktop_entry = section == "Desktop Entry";
            desktop_entry |= in_desktop_entry;
        } else if in_desktop_entry && let Some((key, value)) = line.split_once('=') {
            let on = value.trim() == "true";
            match key.trim() {
                "NoDisplay" => no_display |= on,
                "Hidden" => hidden |= on,
                _ => {}
            }
        }
    }
    (desktop_entry, no_display, hidden)
}

/// Puts the desktop entry and its icon under `data_home`, and says whether
/// anything was written: a file that is there as it should be is left
/// alone, so a start changes nothing after the first. The icon goes in three
/// hicolor directories, `icon` (the full tile) at 512 and the small tile at
/// 16 and 32, so that a desktop drawing it that small does not scale the
/// full tile down. The entry names the binary that ran last, unless
/// the entry there shows in the menu. That one is the person's, and writing
/// the program's own over it would take it out of the menu at the first
/// start. The same goes for an entry that shows in one of `system_dirs`, a
/// package's: the program's own in the person's directory would override it
/// and take it out of the menu, so none is written, and the program's own from
/// an earlier start is removed. Of the system's directories the first with a
/// `footplate.desktop` decides, as for a desktop, and `Hidden=true` there
/// counts as none shown. The program removes only exactly the entry it writes
/// now, byte for byte: one with another `Exec` (an older binary's place, or a
/// person's wrapper) is ambiguous and stays.
pub fn install(
    data_home: &Path,
    system_dirs: &[PathBuf],
    name: &str,
    exe: &Path,
    icon: &[u8],
) -> io::Result<bool> {
    let entry = entry(name, exe).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("no desktop entry can name {}", exe.display()),
        )
    })?;
    let entry_file = data_home
        .join("applications")
        .join(format!("{name}.desktop"));
    // The icons first: a desktop that reads the entry finds what it names.
    // Each is put on its own: a footplate that wrote the 512 alone left the
    // small two to this one.
    let mut icon_written = false;
    for (size, png) in [(16, ICON_SMALL_16), (32, ICON_SMALL_32), (ICON_SIZE, icon)] {
        let icon_file = data_home
            .join(format!("icons/hicolor/{size}x{size}/apps"))
            .join(format!("{name}.png"));
        icon_written |= put(&icon_file, png)?;
    }
    let there = fs::read_to_string(&entry_file);
    let kept = there.as_ref().is_ok_and(|there| shown(there));
    // A desktop takes the first such file in the order of the directories,
    // so that one alone counts, shown or not.
    let packaged = system_dirs
        .iter()
        .find_map(|dir| {
            fs::read_to_string(dir.join("applications").join(format!("{name}.desktop"))).ok()
        })
        .is_some_and(|first| shown_in_system(&first));
    let entry_written = if packaged {
        // Only the program's own goes, not a hidden one of the person's.
        if there.is_ok_and(|there| there == entry) {
            fs::remove_file(&entry_file)?;
            return Ok(true);
        }
        false
    } else {
        !kept && put(&entry_file, entry.as_bytes())?
    };
    Ok(icon_written || entry_written)
}

fn put(file: &Path, content: &[u8]) -> io::Result<bool> {
    if fs::read(file).is_ok_and(|there| there == content) {
        return Ok(false);
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(file, content)?;
    Ok(true)
}

/// One size of the icon as `_NET_WM_ICON` holds it: the width, the height,
/// then a pixel a number, alpha highest and not multiplied in, row by row.
pub fn net_wm_icon(width: u32, height: u32, rgba: &[u8]) -> Vec<u32> {
    let pixels = rgba.as_chunks::<4>().0.iter().map(|&pixel| {
        let [red, green, blue, alpha] = pixel.map(u32::from);
        alpha << 24 | red << 16 | green << 8 | blue
    });
    [width, height].into_iter().chain(pixels).collect()
}

/// The window's `_NET_WM_ICON`: each of `sizes` as `net_wm_icon` has it, one
/// after the other. Every size is `icon` (the full tile, a PNG) scaled to it,
/// except 32, which is the small tile's own render, since the full tile
/// scaled down that far goes faint.
pub fn net_wm_icons(icon: &[u8], sizes: &[u32]) -> Result<Vec<u32>, image::ImageError> {
    let decode = |png: &[u8]| {
        image::load_from_memory_with_format(png, image::ImageFormat::Png)
            .map(|image| image.to_rgba8())
    };
    let full = decode(icon)?;
    let small = decode(ICON_SMALL_32)?;
    Ok(sizes
        .iter()
        .flat_map(|&size| {
            let scaled = if size == small.width() {
                small.clone()
            } else {
                imageops::resize(&full, size, size, FilterType::Lanczos3)
            };
            net_wm_icon(size, size, scaled.as_raw())
        })
        .collect())
}

/// Shows `icon` (a PNG) for the windows of the application `name`, through
/// its desktop entry; the X11 window's own property is `show_on_window`'s,
/// once the window is open. Nothing here is worth stopping for: what fails
/// is said on stderr, and the window is there without its icon.
#[cfg(target_os = "linux")]
pub fn show(name: &'static str, icon: &'static [u8]) {
    use std::env;

    let installed = data_home(env::var_os("XDG_DATA_HOME"), env::var_os("HOME"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home to put it in"))
        .and_then(|data_home| {
            let system = data_dirs(env::var_os("XDG_DATA_DIRS"));
            install(&data_home, &system, name, &env::current_exe()?, icon)
        });
    if let Err(err) = installed {
        eprintln!("footplate: no desktop entry for the taskbar: {err}");
    }
}

/// The X11 window's id in the handle gpui gives for its window: the handle
/// of an X11 window is Xcb's, and any other is none.
pub fn xcb_window(handle: raw_window_handle::RawWindowHandle) -> Option<u32> {
    match handle {
        raw_window_handle::RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

/// Shows `icon` (a PNG) on the X11 window of the application `name`, once
/// gpui has opened it: on `window`, the id its handle gave, or where it gave
/// none, on the window found on the server. Under Wayland there is no such
/// property, and nothing is done. What fails is said on stderr.
#[cfg(target_os = "linux")]
pub fn show_on_window(name: &'static str, icon: &'static [u8], window: Option<u32>) {
    if gpui::guess_compositor() != "X11" {
        return;
    }
    // On a thread: the icon is scaled to five sizes and sent on a connection
    // of its own, and nothing waits for that.
    std::thread::spawn(move || {
        let shown = match window {
            Some(window) => x11::show(window, icon),
            None => {
                eprintln!("footplate: gpui gave no X11 handle for the window: it is searched for");
                x11::search(name, icon)
            }
        };
        if let Err(err) = shown {
            eprintln!("footplate: no icon on the X11 window: {err}");
        }
    });
}

#[cfg(target_os = "linux")]
pub(crate) mod x11 {
    use std::error::Error;

    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, PropMode, Window};
    use x11rb::wrapper::ConnectionExt as _;

    /// What a panel, a window list and a switcher draw, at one and two
    /// device pixels a point.
    const SIZES: [u32; 5] = [32, 48, 64, 128, 256];

    /// Sets `_NET_WM_ICON` on `window`, the id gpui's handle gave for this
    /// process's window, on a connection of our own.
    pub fn show(window: Window, icon: &[u8]) -> Result<(), Box<dyn Error>> {
        let data = super::net_wm_icons(icon, &SIZES)?;
        let (connection, _) = x11rb::connect(None)?;
        set(&connection, window, &data)
    }

    /// Sets `_NET_WM_ICON` on this process's window where gpui's handle gave
    /// no id for it: the window is found on the server, by the class gpui
    /// sets from the app id and by the process id. It is there by now, since
    /// gpui has opened it.
    pub fn search(name: &str, icon: &[u8]) -> Result<(), Box<dyn Error>> {
        let data = super::net_wm_icons(icon, &SIZES)?;
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection.setup().roots[screen].root;
        let pid = connection.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
        let window = find(&connection, root, name, pid)?
            .ok_or("the window was not found on the X server")?;
        set(&connection, window, &data)
    }

    fn set(
        connection: &impl Connection,
        window: Window,
        data: &[u32],
    ) -> Result<(), Box<dyn Error>> {
        let net_wm_icon = connection
            .intern_atom(false, b"_NET_WM_ICON")?
            .reply()?
            .atom;
        connection
            .change_property32(
                PropMode::REPLACE,
                window,
                net_wm_icon,
                AtomEnum::CARDINAL,
                data,
            )?
            .check()?;
        Ok(())
    }

    /// The window of class `name` that this process made, wherever a window
    /// manager has put it under the root. A window that goes away while it
    /// is asked about is no error: it is not ours. (`shown` finds its window
    /// the same way, though gpui's handle would give it the id too.)
    pub(crate) fn find(
        connection: &impl Connection,
        root: Window,
        name: &str,
        pid: Atom,
    ) -> Result<Option<Window>, Box<dyn Error>> {
        let mut ahead = vec![root];
        while let Some(window) = ahead.pop() {
            let made_by = connection
                .get_property(false, window, pid, AtomEnum::CARDINAL, 0, 1)?
                .reply()
                .ok()
                .and_then(|reply| reply.value32()?.next());
            if made_by == Some(std::process::id()) {
                let class = connection
                    .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?
                    .reply();
                // The class is two names, each ended by a zero byte.
                if class.is_ok_and(|class| {
                    class
                        .value
                        .split(|&byte| byte == 0)
                        .any(|part| part == name.as_bytes())
                }) {
                    return Ok(Some(window));
                }
            }
            if let Ok(tree) = connection.query_tree(window)?.reply() {
                ahead.extend(tree.children);
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_x11_window_is_the_id_of_an_xcb_handle_and_no_other() {
        use raw_window_handle::{
            RawWindowHandle, WaylandWindowHandle, XcbWindowHandle, XlibWindowHandle,
        };
        use std::num::NonZeroU32;
        use std::ptr::NonNull;

        let xcb = XcbWindowHandle::new(NonZeroU32::new(0x0420_0007).unwrap());
        assert_eq!(xcb_window(RawWindowHandle::Xcb(xcb)), Some(0x0420_0007));
        assert_eq!(
            xcb_window(RawWindowHandle::Xlib(XlibWindowHandle::new(7))),
            None
        );
        let mut surface = 0u8;
        let wayland = WaylandWindowHandle::new(NonNull::from(&mut surface).cast());
        assert_eq!(xcb_window(RawWindowHandle::Wayland(wayland)), None);
    }

    #[test]
    fn the_data_home_is_the_one_named_else_under_the_home() {
        let dir = |path: &str| Some(OsString::from(path));
        assert_eq!(
            data_home(dir("/data"), dir("/home/ada")),
            Some(PathBuf::from("/data"))
        );
        assert_eq!(
            data_home(None, dir("/home/ada")),
            Some(PathBuf::from("/home/ada/.local/share"))
        );
        // A relative one is ignored, as the specification has it.
        assert_eq!(
            data_home(dir("data"), dir("/home/ada")),
            Some(PathBuf::from("/home/ada/.local/share"))
        );
        assert_eq!(
            data_home(dir(""), dir("/home/ada")),
            Some(PathBuf::from("/home/ada/.local/share"))
        );
        assert_eq!(data_home(None, None), None);
        assert_eq!(data_home(dir("data"), dir("")), None);
    }

    #[test]
    fn the_entry_is_found_by_the_window_s_id_and_names_the_binary_and_the_icon() {
        let entry = entry("footplate", Path::new("/opt/yard/footplate")).unwrap();
        assert_eq!(
            entry,
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=footplate\n\
             Comment=Talk with the crew of a yardr yard\n\
             Exec=\"/opt/yard/footplate\"\n\
             Icon=footplate\n\
             Terminal=false\n\
             Categories=Network;Chat;\n\
             StartupWMClass=footplate\n\
             NoDisplay=true\n"
        );
        assert!(!shown(&entry));
    }

    #[test]
    fn an_entry_shows_in_the_menu_unless_it_says_no_display() {
        for (text, in_the_menu) in [
            ("[Desktop Entry]\nName=Footplate\n", true),
            ("[Desktop Entry]\nNoDisplay=false\n", true),
            ("[Desktop Entry]\nNoDisplay=true\n", false),
            // Spaces around the equals sign are ignored, as the format has it.
            ("[Desktop Entry]\nNoDisplay = true\n", false),
            // The same key in a different group does not hide this entry.
            (
                "[Desktop Entry]\nName=Footplate\n[Desktop Action Open]\nNoDisplay=true\n",
                true,
            ),
            // Nor does a key in a different group unhide this one.
            (
                "[Desktop Entry]\nNoDisplay=true\n[Desktop Action Open]\nNoDisplay=false\n",
                false,
            ),
            // Not an entry: nothing to keep.
            ("", false),
            ("Name=Footplate\n", false),
        ] {
            assert_eq!(shown(text), in_the_menu, "{text:?}");
        }
    }

    #[test]
    fn a_path_is_quoted_as_the_exec_key_takes_it() {
        let exec = |path: &str| exec(Path::new(path));
        assert_eq!(
            exec("/home/ada/my yard/footplate").as_deref(),
            Some(r#""/home/ada/my yard/footplate""#)
        );
        assert_eq!(
            exec(r#"/a"b`c$d\e%f"#).as_deref(),
            Some(r#""/a\\"b\\`c\\$d\\\\e%%f""#)
        );
        // A line break would end the key: no entry.
        assert_eq!(exec("/a\nb"), None);
        assert_eq!(entry("footplate", Path::new("/a\nb")), None);
    }

    #[test]
    fn install_writes_the_entry_and_the_icon_and_then_leaves_them_alone() {
        let dir = tempfile::tempdir().unwrap();
        let exe = Path::new("/opt/yard/footplate");
        let entry_file = dir.path().join("applications/footplate.desktop");
        let icon_file = |size: u32| {
            dir.path()
                .join(format!("icons/hicolor/{size}x{size}/apps/footplate.png"))
        };
        // The small tile's own renders at 16 and 32, the full tile at 512.
        let masters: [(u32, &[u8]); 3] = [
            (16, include_bytes!("../assets/icon-small-16.png")),
            (32, include_bytes!("../assets/icon-small-32.png")),
            (512, include_bytes!("../assets/icon-512.png")),
        ];
        let icons_are_the_masters = || {
            for (size, master) in masters {
                assert_eq!(fs::read(icon_file(size)).unwrap(), master, "{size}");
            }
        };

        assert!(install(dir.path(), &[], "footplate", exe, ICON).unwrap());
        assert_eq!(
            fs::read_to_string(&entry_file).unwrap(),
            entry("footplate", exe).unwrap()
        );
        icons_are_the_masters();

        assert!(!install(dir.path(), &[], "footplate", exe, ICON).unwrap());

        // A footplate that wrote the 512 alone is brought the small two at its
        // next start, and a small one that is not the small tile is put right.
        fs::remove_file(icon_file(16)).unwrap();
        fs::write(icon_file(32), b"png").unwrap();
        assert!(install(dir.path(), &[], "footplate", exe, ICON).unwrap());
        icons_are_the_masters();
        assert!(!install(dir.path(), &[], "footplate", exe, ICON).unwrap());

        // Run from elsewhere, the entry names the binary that ran last.
        let moved = Path::new("/usr/local/bin/footplate");
        assert!(install(dir.path(), &[], "footplate", moved, ICON).unwrap());
        assert!(
            fs::read_to_string(&entry_file)
                .unwrap()
                .contains("Exec=\"/usr/local/bin/footplate\"\n")
        );

        // The launcher the Linux archive carries is found by the window's id,
        // as the program's own is, and shows in the menu. Copied over the
        // program's own it is the person's, and a start from anywhere leaves
        // it as it is.
        let launcher = include_str!("../assets/linux/footplate.desktop");
        assert!(shown(launcher));
        assert!(launcher.contains(&format!("\nStartupWMClass={}\n", crate::NAME)));
        assert!(launcher.contains(&format!("\nIcon={}\n", crate::NAME)));
        // The launcher sorts under Y, next to yardr, and stays findable by
        // either name.
        assert!(launcher.contains("\nName=yardr footplate\n"));
        assert!(launcher.contains("\nKeywords=footplate;yardr;yard;chat;\n"));
        fs::write(&entry_file, launcher).unwrap();
        assert!(!install(dir.path(), &[], "footplate", exe, ICON).unwrap());
        assert_eq!(fs::read_to_string(&entry_file).unwrap(), launcher);

        // A copy that did not finish is no entry: the program's own comes.
        fs::write(&entry_file, "").unwrap();
        assert!(install(dir.path(), &[], "footplate", exe, ICON).unwrap());
        assert_eq!(
            fs::read_to_string(&entry_file).unwrap(),
            entry("footplate", exe).unwrap()
        );
    }

    #[test]
    fn a_system_data_dir_is_the_one_named_else_the_default() {
        let dirs = |value: Option<&str>| data_dirs(value.map(OsString::from));
        let default = vec![
            PathBuf::from("/usr/local/share"),
            PathBuf::from("/usr/share"),
        ];
        assert_eq!(dirs(None), default);
        assert_eq!(dirs(Some("")), default);
        assert_eq!(
            dirs(Some("/b:rel:/a::x/y:/c")),
            [
                PathBuf::from("/b"),
                PathBuf::from("/a"),
                PathBuf::from("/c")
            ]
        );
    }

    #[test]
    fn a_shown_entry_in_a_system_dir_keeps_the_program_from_hiding_it() {
        let exe = Path::new("/opt/yard/footplate");
        let system = tempfile::tempdir().unwrap();
        let packaged = system.path().join("applications/footplate.desktop");
        fs::create_dir_all(packaged.parent().unwrap()).unwrap();
        let launcher = include_str!("../assets/linux/footplate.desktop");
        fs::write(&packaged, launcher).unwrap();
        let dirs = [system.path().to_path_buf()];
        let user = |home: &Path| home.join("applications/footplate.desktop");

        // No entry is written, and the icons still are.
        let home = tempfile::tempdir().unwrap();
        assert!(install(home.path(), &dirs, "footplate", exe, ICON).unwrap());
        assert!(!user(home.path()).exists());
        assert!(
            home.path()
                .join("icons/hicolor/32x32/apps/footplate.png")
                .is_file()
        );
        assert!(!install(home.path(), &dirs, "footplate", exe, ICON).unwrap());

        // Exactly the entry this footplate writes goes.
        fs::create_dir_all(user(home.path()).parent().unwrap()).unwrap();
        fs::write(user(home.path()), entry("footplate", exe).unwrap()).unwrap();
        assert!(install(home.path(), &dirs, "footplate", exe, ICON).unwrap());
        assert!(!user(home.path()).exists());

        // The same template naming another binary (an older place, a wrapper)
        // may be the person's edit, and stays.
        let old = entry("footplate", Path::new("/old/footplate")).unwrap();
        fs::write(user(home.path()), &old).unwrap();
        assert!(!install(home.path(), &dirs, "footplate", exe, ICON).unwrap());
        assert_eq!(fs::read_to_string(user(home.path())).unwrap(), old);

        // The person's own that does not show is theirs too, and stays.
        let mine = format!("{launcher}NoDisplay=true\n");
        fs::write(user(home.path()), &mine).unwrap();
        assert!(!install(home.path(), &dirs, "footplate", exe, ICON).unwrap());
        assert_eq!(fs::read_to_string(user(home.path())).unwrap(), mine);

        // The person's own, which shows, stays as it is.
        fs::write(user(home.path()), launcher.to_owned() + "# mine\n").unwrap();
        assert!(!install(home.path(), &dirs, "footplate", exe, ICON).unwrap());
        assert!(
            fs::read_to_string(user(home.path()))
                .unwrap()
                .ends_with("# mine\n")
        );

        // A system entry that does not show is no reason: as without one.
        // Neither is one that says it is deleted, `Hidden=true`.
        for hidden in [
            entry("footplate", exe).unwrap(),
            format!("{launcher}Hidden=true\n"),
        ] {
            fs::write(&packaged, hidden).unwrap();
            let other = tempfile::tempdir().unwrap();
            assert!(install(other.path(), &dirs, "footplate", exe, ICON).unwrap());
            assert!(user(other.path()).is_file());

            // A desktop takes the first directory's alone, so a shown one
            // later is no reason either.
            let later = tempfile::tempdir().unwrap();
            let shown_later = later.path().join("applications/footplate.desktop");
            fs::create_dir_all(shown_later.parent().unwrap()).unwrap();
            fs::write(&shown_later, launcher).unwrap();
            let both = [system.path().to_path_buf(), later.path().to_path_buf()];
            let other = tempfile::tempdir().unwrap();
            assert!(install(other.path(), &both, "footplate", exe, ICON).unwrap());
            assert!(user(other.path()).is_file());
        }
    }

    #[test]
    fn install_that_cannot_write_is_an_error_and_no_panic() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the directory would be.
        fs::write(dir.path().join("icons"), b"").unwrap();
        assert!(
            install(
                dir.path(),
                &[],
                "footplate",
                Path::new("/footplate"),
                b"png"
            )
            .is_err()
        );
        assert!(install(dir.path(), &[], "footplate", Path::new("/a\nb"), b"png").is_err());
    }

    #[test]
    fn the_icon_s_pixels_are_numbers_with_alpha_highest_after_its_size() {
        let rgba = [0x11, 0x22, 0x33, 0xff, 0xaa, 0xbb, 0xcc, 0x80];
        assert_eq!(net_wm_icon(2, 1, &rgba), [2, 1, 0xff11_2233, 0x80aa_bbcc]);
    }

    #[test]
    fn the_window_s_icon_is_the_small_tile_at_32_and_the_full_tile_scaled_above_it() {
        let decode = |png: &[u8]| {
            image::load_from_memory_with_format(png, image::ImageFormat::Png)
                .unwrap()
                .to_rgba8()
        };
        let full = decode(ICON);
        let small = decode(include_bytes!("../assets/icon-small-32.png"));
        let scaled = |size| imageops::resize(&full, size, size, FilterType::Lanczos3);

        // Each size as the property holds it: its two numbers, then its pixels.
        let data = net_wm_icons(ICON, &[32, 48]).unwrap();
        let (at_32, at_48) = data.split_at(2 + 32 * 32);
        assert_eq!(at_32, net_wm_icon(32, 32, small.as_raw()));
        assert_eq!(at_48, net_wm_icon(48, 48, scaled(48).as_raw()));
        // The full tile scaled to 32 is another picture: what the small tile
        // is there to replace.
        assert_ne!(at_32, net_wm_icon(32, 32, scaled(32).as_raw()));
    }

    #[test]
    fn the_linux_icon_is_the_size_it_is_installed_as() {
        // The PNG's header: its width and height after the IHDR chunk's name.
        for (icon, size) in [(ICON, ICON_SIZE), (ICON_SMALL_16, 16), (ICON_SMALL_32, 32)] {
            let number = |at: usize| u32::from_be_bytes(icon[at..at + 4].try_into().unwrap());
            assert_eq!(&icon[12..16], b"IHDR");
            assert_eq!((number(16), number(20)), (size, size));
        }
    }
}
