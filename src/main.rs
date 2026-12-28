//! footplate: a native chat window onto a yardr yard. It is an interface over
//! yardr's socket API, or over the same calls at a yard's address. Where
//! this machine has no yard it sets one up, using the yardr it finds or
//! installs (`fetch.rs`, `setup.rs`), and its head starts and stops the open yard with
//! the same yardr; beside those two it starts nothing of yardr's. On Windows
//! there is no yard of this machine to set up or reach, and the window is of
//! a yard at an address alone. The first slice is the
//! conversations a person has with this yard's crew and with the crew a
//! linked yard exposes, as `yardr chat` shows them.

// A release build on Windows is a window and has no console of its own. The
// `--version` path attaches to its prompt's console; a debug build keeps its
// console, where what it prints is read.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// The tests that start the socket fake, or a shell, are a unix system's and
// are left out on Windows: what only they use, helpers and imports, is unused
// there. Only that build allows it; the others still fail on dead code.
#![cfg_attr(all(test, not(unix)), allow(dead_code, unused_imports))]

mod ansi;
mod api;
// The page cage's proof: a debug build's on a Mac or Windows
// (scripts/test-page-cage.sh); every build's on Linux, where footplate runs
// it itself on a WPE build not on PROVED_WPE (wpe::proof_here), and
// scripts/test-page-cage-linux.sh starts the same flag.
#[cfg(any(
    all(debug_assertions, any(target_os = "macos", windows)),
    target_os = "linux"
))]
mod cage_proof;
// The voice session's microphone and speaker, behind cfg: the window's
// button plugs them into the session next, so until it lands only the
// tests reach them.
#[cfg_attr(not(test), allow(dead_code))]
mod audio;
// What a Mac's paste brings beside gpui's clipboard. Its rules are tested on
// any system.
#[cfg(any(target_os = "macos", test))]
mod clipboard;
#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod dock;
mod draft;
mod e2e;
#[cfg(any(test, debug_assertions))]
#[cfg_attr(not(test), allow(dead_code))]
mod fake;
mod feedback;
mod fetch;
mod finished;
mod grid;
mod line_draft;
mod line_repo;
mod log;
mod markdown;
mod model;
mod names;
mod plugins;
// The Linux proof's namespace, whose every route ends at a counting sink:
// every Linux build's, as the proof is, and its rules are tested on any
// system.
#[cfg(any(test, target_os = "linux"))]
mod netns;
mod notify;
mod pake;
mod release;
mod save;
mod select;
mod session;
mod settings;
mod setup;
#[cfg(all(debug_assertions, unix))]
mod shot;
// A Linux desktop's: gpui tells nothing of a window out of view there. The
// rule is plain and its tests run on any system.
#[cfg(any(target_os = "linux", test))]
mod shown;
// Linux's under sway or i3, where closing keeps the window in the
// scratchpad. The rules are plain and their tests run on any system.
mod sway;
// A Linux desktop's: its tests name paths of a unix system's, so Windows
// has neither.
#[cfg(any(target_os = "linux", all(test, unix)))]
mod taskbar;
mod theme;
mod titlebar;
#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod tray;
mod unlock;
mod update;
#[cfg(any(target_os = "macos", test))]
mod view_cage;
#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod view_install;
#[cfg(target_os = "macos")]
mod view_surface;
// The voice session: its rules, its hand-written socket and its thread,
// tested on any system. The window's button plugs into it next (the devices
// are audio's), so until it lands only its tests reach the session's handle.
#[cfg_attr(not(test), allow(dead_code))]
mod voice;
mod waits;
// A kept page drawn in the system's web view, held to the page cage. The
// Pages pane draws it next (F3 of footplate-yk75); until then the proof and
// the tests reach it.
#[cfg_attr(not(test), allow(dead_code))]
mod webview;
mod window;
// What this Linux system has for drawing a kept page (WPE WebKit, loaded at
// run time), and the page thread that draws one under the page cage: its
// rules are plain functions tested on any system, and only Linux reads the
// system or starts WebKit.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod wpe;
mod yard;

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::rc::Rc;
use std::time::Instant;

use gpui::{App, AppContext, Bounds, Focusable, WeakEntity, WindowBounds, WindowOptions, px, size};

use crate::settings::Settings;
use crate::window::commands::{self, Bar};
use crate::window::{Footplate, Quit};

/// The application's name: the window's title, and what a desktop groups
/// its windows under.
const NAME: &str = "footplate";

/// The application's keys: the window's, and the one that quits.
fn bind_keys(cx: &mut App) {
    window::bind_keys(cx);
    cx.bind_keys([window::key("secondary-q", Quit, None, cx)]);
}

/// Whether the program was run only to say its version. It reads no other
/// argument, since the window takes none.
fn asks_version(args: impl IntoIterator<Item = OsString>) -> bool {
    args.into_iter().any(|arg| arg == "--version")
}

/// What `--version` says: the name and Cargo.toml's version, the one a release
/// is tagged with (scripts/release.sh). The Windows workflow runs the exe it
/// zips for this line (.github/workflows/windows.yml), since a Mac cannot run
/// that build.
fn version_line() -> String {
    format!("{NAME} {}", env!("CARGO_PKG_VERSION"))
}

/// A Windows release has no console of its own (windows_subsystem, above), and
/// a prompt hands such a program no standard output unless it redirects it, so
/// `--version` would print nowhere. Attaching to the parent's console gives
/// the line a place to go. Where the parent has none (Explorer started it) the
/// call fails, and the line reaches only what was redirected, a pipe or a
/// file, as before; so the result is not read. Only `--version` attaches: the
/// window never touches a console, and allocating one would open a console
/// window beside every launch of it.
#[cfg(windows)]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    // SAFETY: no pointer is passed. The call attaches this process to the
    // console of its parent, which nothing else in the program has attached
    // to, and fails where there is none.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Only a Windows release is without a console.
#[cfg(not(windows))]
fn attach_parent_console() {}

// The icons footplate draws that gpui-kit's `Assets` does not embed: it
// carries only the component icons of its `default-icons.txt`, and an
// `IconName` outside them compiles and draws nothing. The whole catalog
// (`AllAssets`) is 1,830 files for these few. A test walks the sources for
// every `IconName::` and fails on one that loads nothing.
gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        AudioLines,
        Flag,
        GitBranch,
        Link,
        MessageCircle,
        Paperclip,
        Reply,
        Scan,
        UserPlus,
        ZoomIn,
        ZoomOut
    ]
);

/// What the application loads its assets from: footplate's extra icons,
/// then the kit's own.
struct AppAssets;

impl gpui::AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

fn main() {
    // The view trampoline must run before any thread starts.
    #[cfg(target_os = "macos")]
    view_cage::dispatch();
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    view_install::dispatch();
    // Before the environment is read or anything is drawn. The console is
    // attached first, since a line said before it would go nowhere.
    if asks_version(std::env::args_os().skip(1)) {
        attach_parent_console();
        println!("{}", version_line());
        return;
    }
    // The page check, which a run starts as a child before WebKit would
    // start in its own process (wpe::sandbox_failed): it ends the program,
    // since what it tries may abort it. A debug build's page drawing runs
    // the same check first, then draws a file to a picture.
    #[cfg(target_os = "linux")]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().map(String::as_str) == Some(wpe::PAGE_CHECK) {
            std::process::exit(wpe::page::check());
        }
        // The Linux proof: it enters a namespace of its own, which the
        // kernel refuses a program with more than one thread, so it comes
        // before any is started, and ends the program with its verdict.
        if args.first().map(String::as_str) == Some(wpe::PAGE_PROOF) {
            std::process::exit(cage_proof::run_from(&args[1..]));
        }
        #[cfg(debug_assertions)]
        if args.first().map(String::as_str) == Some("--page-draw") {
            std::process::exit(wpe::page::draw(&args[1..]));
        }
        // The Linux proof's layout check compares this with what the
        // installed headers say (scripts/page-layout.c), in a child.
        if args.first().map(String::as_str) == Some(wpe::PAGE_LAYOUT) {
            match wpe::page::layout() {
                Ok(lines) => print!("{lines}"),
                Err(why) => {
                    eprintln!("footplate: {why}");
                    std::process::exit(1);
                }
            }
            return;
        }
    }
    // In a debug build on a Mac or on Windows, the page cage's proof runs
    // instead of the window where FOOTPLATE_PAGE_CAGE asks for it, and ends
    // the program.
    #[cfg(all(debug_assertions, any(target_os = "macos", windows)))]
    cage_proof::run_if_asked();
    // What the system has for drawing a kept page is read on a thread of
    // its own as the program starts: the hash reads some hundred MB of
    // WebKit's files, which the window's first frame should not wait on. A
    // build not proved is then proved, once a run, in a child of its own.
    #[cfg(target_os = "linux")]
    std::thread::spawn(|| {
        wpe::here();
        wpe::prove_if_unproved();
    });
    let env = yard::Env::read();
    // In a debug build only, a screenshot state starts a fake yard of its
    // own and points this run's socket at it; held for the run, since
    // dropping it stops the yard. A release build does not read the
    // variable at all, nor does Windows, which has no socket to point.
    #[cfg(all(debug_assertions, unix))]
    let (env, _shot) = shot::start_if_asked(env);
    let name = session::login_name();

    // The kit's icons (a Select's chevron, a Button's spinner) are its own
    // files, embedded in the binary: the application reads them from here,
    // with the few of footplate's own that the kit's default set leaves out.
    let application = gpui_platform::application().with_assets(AppAssets);
    // The system unhides a hidden footplate by itself on a click in the
    // dock and on cmd+tab. Started again while it is hidden, it is only
    // told so, here, and shows its window itself. The window is opened
    // once the application runs, and is known here from then on.
    let window = Rc::new(Cell::new(None));
    let opened_window = window.clone();
    let footplate_view = Rc::new(RefCell::new(None::<WeakEntity<Footplate>>));
    #[cfg(windows)]
    let quit_view = footplate_view.clone();
    let opened_view = footplate_view.clone();
    application.on_reopen(move |cx| {
        let Some(window) = window.get() else {
            return;
        };
        unhide();
        cx.activate(true);
        cx.update_window(window, |_, window, _| window.activate_window())
            .ok();
    });
    application.run(move |cx: &mut App| {
        dock_icon();
        // The kit first: its own keys are bound there, and footplate's,
        // bound after, win where both bind one.
        theme::kit_init(cx);
        bind_keys(cx);
        #[cfg(not(windows))]
        cx.on_action(|_: &Quit, cx| cx.quit());
        #[cfg(windows)]
        {
            // gpui would otherwise quit as soon as the window closes,
            // before WebView2 can report the browser's exit. Take Quit
            // through the same close, once the action releases the window.
            cx.set_quit_mode(gpui::QuitMode::Explicit);
            let quit_view = quit_view.clone();
            cx.on_action(move |_: &Quit, cx| {
                let view = quit_view.borrow().clone();
                cx.defer(move |cx| {
                    if let Some(view) = view {
                        let _ = view.update(cx, |this, cx| this.prepare_to_close(cx));
                    }
                    if let Some(window) = cx.windows().first() {
                        cx.update_window(*window, |_, window, _| window.remove_window())
                            .ok();
                    }
                });
            });
            cx.on_app_quit(|_| {
                webview::release_environment();
                std::future::ready(())
            })
            .detach();
        }
        // The menus before there is a window, on the systems that draw a bar:
        // the window tells them what it shows from its first frame. After the
        // keys, which an item shows as they stand when it is set.
        cx.set_menus(commands::gpui_menus(&Bar::first(window::MAC)));
        // The one window is the application: once it has closed, footplate
        // quits. Where closing hides or keeps instead (the window asks its
        // view, Footplate::closing), it never closes, and only Quit quits.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                #[cfg(windows)]
                if let Some(exited) = webview::browser_exit() {
                    // A missing event must not strand the process. The
                    // next run sweeps any folder still in use at quit.
                    // End the wait at 1.25 s so gpui has time to shut down within two seconds.
                    let deadline = exited.clone();
                    let timeout = cx.spawn(async move |cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(1250))
                            .await;
                        let folder = webview::user_data_folder(
                            std::env::var_os("LOCALAPPDATA").as_deref(),
                            &std::env::temp_dir(),
                            std::process::id(),
                        );
                        crate::log::say(
                            |text| eprintln!("{text}"),
                            crate::log::file().as_deref(),
                            &format!(
                                "WebView2's browser process had not exited 1.25 s after \
                                 the window closed; its folder {} is left for the next run",
                                folder.display()
                            ),
                        );
                        deadline.close();
                    });
                    cx.spawn(async move |cx| {
                        let _ = exited.recv().await;
                        drop(timeout);
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                    return;
                }
                cx.quit();
            }
        })
        .detach();

        // The window opens in the frame it was left in, on the display it
        // was left on, or on a first launch at a size that fits the display
        // (window/place.rs). A debug build's shot opens at its own size in
        // the middle of the display, as its pictures are taken: 960 by 640,
        // or the size it asks for (SHOT_SIZE), as the floor and 1200 by 800
        // are shot on the Mac.
        let (window_bounds, display_id) = match shot_size() {
            Some((width, height)) => (
                WindowBounds::Windowed(Bounds::centered(None, size(px(width), px(height)), cx)),
                None,
            ),
            None => {
                let kept = settings::file().and_then(|file| Settings::read(&file).window);
                window::place::here(kept.as_ref(), cx)
            }
        };
        let options = WindowOptions {
            window_bounds: Some(window_bounds),
            display_id,
            titlebar: Some(titlebar::options(reaches_up())),
            // The 560 the list and the pane have between them, and the rail
            // beside them: every pane keeps its size. The height is what
            // the rail's foot needs for Providers, Feedback and the gear.
            window_min_size: Some(size(px(window::WINDOW_MIN), px(window::WINDOW_MIN_H))),
            // On Linux the taskbar's icon and name are those of the desktop
            // entry with this id, which dock_icon puts there.
            app_id: Some(NAME.into()),
            ..Default::default()
        };
        // The window's root is the kit's Root, over footplate's view: the
        // kit's popovers, dialogs and menus float from it. Its surface sets
        // the kit's face, ground and text colour, and the rem to the kit's
        // base size, which is the text size's own; footplate's view sets
        // its own ground, colour, size and rem over them as it draws.
        let opened = gpui_kit::open_window(options, cx, |window, cx| {
            let view = cx.new(|cx| Footplate::opened(env, name, settings::file(), window, cx));
            window.focus(&view.read(cx).line().focus_handle(cx), cx);
            view
        });
        match opened {
            Ok((window, view)) => {
                window_icon(window, cx);
                opened_window.set(Some(window));
                *opened_view.borrow_mut() = Some(view.downgrade());
                cx.activate(true);
            }
            Err(err) => {
                eprintln!("footplate: the window could not be opened: {err}");
                cx.quit();
            }
        }
    });
}

/// The size a debug build's shot opens the window at: the one `SHOT_SIZE`
/// names, else 960 by 640. None in every other run, whose window opens
/// where `window::place` says.
fn shot_size() -> Option<(f32, f32)> {
    #[cfg(all(debug_assertions, unix))]
    if let Some(asked) = shot::window_size() {
        return Some(asked);
    }
    window::place::posed().then_some((960., 640.))
}

/// Whether the window's content reaches up into its title bar: on a Mac,
/// but for a debug build's shot of the window as another system has it
/// (`shot::Switches::other`), which stands under the title bar the system
/// draws, so that no traffic light is over it.
fn reaches_up() -> bool {
    #[cfg(all(debug_assertions, unix))]
    if shot::switches().other {
        return false;
    }
    cfg!(target_os = "macos")
}

/// gpui's window options have no icon. On macOS a program that is no bundle
/// gets the dock's icon by setting it on the application. In a bundle
/// (scripts/bundle-mac.sh) it is the same picture as the bundle's own.
#[cfg(target_os = "macos")]
fn dock_icon() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(window::ICON);
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        return;
    };
    // SAFETY: called on the main thread with an image that was just made;
    // the application keeps its own reference to it.
    unsafe { NSApplication::sharedApplication(main_thread).setApplicationIconImage(Some(&image)) };
}

/// Shows the application again where closing its window hid it. gpui can
/// hide but has no call that unhides, and activating alone does not promise
/// it.
#[cfg(target_os = "macos")]
fn unhide() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    if let Some(main_thread) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main_thread).unhide(None);
    }
}

/// Only macOS hides footplate.
#[cfg(not(target_os = "macos"))]
fn unhide() {}

/// Whether the window is out of view: footplate is hidden (⌘H), or its
/// window is minimized to the Dock. gpui tells of neither, so a voice session
/// asks while it stands (design 3.2: it does not go on under a window that
/// shows nothing). It says no when it cannot tell: a window covered by
/// others, or behind another app, still shows. A test's window has stand-ins
/// for it ([`window`]'s `Means`), so none calls it there. `frame` is when
/// the window last had a frame, for the desktops that tell nothing else of
/// it; AppKit does.
#[cfg(target_os = "macos")]
#[cfg_attr(test, allow(dead_code))]
fn hidden(_frame: Instant) -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    let Some(main_thread) = MainThreadMarker::new() else {
        return false;
    };
    let app = NSApplication::sharedApplication(main_thread);
    if app.isHidden() {
        return true;
    }
    // The windows that can be the application's main window are its own: the
    // menu bar item's cannot be.
    let windows = app.windows();
    let mut own = windows
        .iter()
        .filter(|window| window.canBecomeMainWindow())
        .peekable();
    own.peek().is_some() && own.all(|window| window.isMiniaturized())
}

/// On Linux gpui tells of neither either, and what a desktop answers differs
/// with it: [`shown`] has the rule, and the desktop's word where it has one.
/// `frame` is all a Wayland compositor says of a window that shows nothing:
/// that it sends it none.
#[cfg(target_os = "linux")]
#[cfg_attr(test, allow(dead_code))]
fn hidden(frame: Instant) -> bool {
    shown::hidden(gpui::guess_compositor(), shown::x11_hidden, frame.elapsed())
}

/// No other system hides footplate, or tells that its window went to the
/// dock. Windows has no voice yet (design decision 7).
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[cfg_attr(test, allow(dead_code))]
fn hidden(_frame: Instant) -> bool {
    false
}

/// On Linux it is the desktop entry of the window's id, and under X11 a
/// property of the window too, set once it is open (window_icon).
#[cfg(target_os = "linux")]
fn dock_icon() {
    taskbar::show(NAME, taskbar::ICON);
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn dock_icon() {}

/// Under X11 the window's own icon is set once it is open, on the id of the
/// X11 window that gpui's handle for it gives.
#[cfg(target_os = "linux")]
fn window_icon(window: gpui::AnyWindowHandle, cx: &mut App) {
    use raw_window_handle::HasWindowHandle;

    let id = cx
        .update_window(window, |_, window, _| {
            window
                .window_handle()
                .ok()
                .and_then(|handle| taskbar::xcb_window(handle.as_raw()))
        })
        .ok()
        .flatten();
    taskbar::show_on_window(NAME, taskbar::ICON, id);
}

/// Elsewhere the icon is the application's (dock_icon), or nothing.
#[cfg(not(target_os = "linux"))]
fn window_icon(_window: gpui::AnyWindowHandle, _cx: &mut App) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key that quits still does, wherever the focus is, on a Mac and on
    /// the other systems: the one binding of today that is not among the
    /// window's, whose ledger is `src/window/tests/ledger.rs`.
    #[gpui::test]
    fn the_key_that_quits_still_stands(cx: &mut gpui::TestAppContext) {
        use gpui::{OperatingSystem, PlatformInfo, PlatformTarget};
        for os in [OperatingSystem::Mac, OperatingSystem::Linux] {
            let mut cx = cx.new_app();
            let target = PlatformTarget::Native;
            cx.set_platform_info(PlatformInfo { os, target });
            cx.update(|cx| {
                bind_keys(cx);
                let quit = window::key("secondary-q", Quit, None, cx);
                let keymap = cx.key_bindings();
                let keymap = keymap.borrow();
                let (answers, _) = keymap.bindings_for_input(quit.keystrokes(), &[]);
                let answers: Vec<&str> = answers.iter().map(|key| key.action().name()).collect();
                assert_eq!(answers, ["footplate::Quit"], "on {os:?}");
            });
        }
    }

    /// Every `IconName::` the sources name loads bytes from the source the
    /// application registers: one outside the kit's default set fails here,
    /// not as an empty space in the window. Found by walking `src/`, so a new
    /// use needs nothing listed by hand.
    #[test]
    fn every_icon_the_sources_name_loads() {
        use gpui::AssetSource;
        use gpui_kit::assets::IconName;

        fn walk(dir: &std::path::Path, found: &mut std::collections::BTreeSet<String>) {
            for entry in std::fs::read_dir(dir).expect("src reads") {
                let path = entry.expect("an entry reads").path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).expect("a source reads");
                    for (at, _) in text.match_indices("IconName::") {
                        let name: String = text[at + "IconName::".len()..]
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric())
                            .collect();
                        // `IconName::ALL` is the catalog, no icon.
                        if name.starts_with(|c: char| c.is_ascii_uppercase()) && name != "ALL" {
                            found.insert(name);
                        }
                    }
                }
            }
        }
        let mut names = std::collections::BTreeSet::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut names,
        );
        assert!(names.contains("AudioLines"), "the walk found {names:?}");
        let missing: Vec<String> = names
            .iter()
            .filter(|name| {
                let icon = IconName::ALL
                    .iter()
                    .find(|icon| format!("{icon:?}") == **name)
                    .unwrap_or_else(|| panic!("{name} is no IconName"));
                !matches!(AppAssets.load(&icon.path()), Ok(Some(bytes)) if !bytes.is_empty())
            })
            .cloned()
            .collect();
        assert!(
            missing.is_empty(),
            "no bytes for {missing:?}: embed them in ExtraIcons"
        );
    }

    fn args(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    /// The window's tests run on gpui's test platform, which draws text
    /// whatever the platform crate's features are, and a Mac platform is
    /// made on the main thread alone, which a test is not on: so the two
    /// features the Mac's window needs are held here. Without font-kit
    /// gpui-pre draws no text on a Mac, and without runtime_shaders its build
    /// needs Xcode's Metal toolchain.
    #[test]
    fn the_platform_keeps_the_mac_s_text_and_shaders() {
        let manifest = include_str!("../Cargo.toml");
        let line = manifest
            .lines()
            .find(|line| line.starts_with("gpui-pre-platform ="))
            .expect("Cargo.toml names gpui-pre-platform");
        for feature in ["\"font-kit\"", "\"runtime_shaders\""] {
            assert!(line.contains(feature), "{feature} is off: {line}");
        }
    }

    #[test]
    fn the_version_is_asked_by_its_flag_alone() {
        assert!(asks_version(args(&["--version"])));
        assert!(asks_version(args(&["--other", "--version"])));
        assert!(!asks_version(args(&[])));
        for near in ["version", "-V", "--versions", "--version=1"] {
            assert!(!asks_version(args(&[near])), "{near}");
        }
    }

    /// The Windows workflow holds the line to the version it reads from
    /// Cargo.toml as scripts/release.sh reads it (the first `version = "..."`
    /// line), so the line is the name and that version.
    #[test]
    fn the_version_line_is_the_name_and_the_version_a_release_reads() {
        let version = include_str!("../Cargo.toml")
            .lines()
            .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
            .expect("Cargo.toml has a version line");
        assert_eq!(version_line(), format!("footplate {version}"));
    }
}
