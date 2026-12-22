//! Window tests of where the window opens and of the frame it comes back to.

use super::*;

use crate::settings::{Frame, FrameState};
use crate::window::place::{Keeper, PAUSE, here};

/// A file for a test's settings, in a folder of the test's own.
fn settings_file() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    (dir, file)
}

/// Lets `long` of the window's time go by, and what was waiting on it run.
fn pass(cx: &mut VisualTestContext, long: Duration) {
    cx.executor().advance_clock(long);
    cx.run_until_parked();
}

/// Opens the door on a window whose opening is behind it, which on Linux
/// takes a first settled frame: what is resized from here on is the
/// person's doing on every system.
fn open_door(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    open_door_as(view, true, cx);
}

/// Opens the door on a window that stands at once as it was opened
/// (`settled`), or that its desktop has yet to give a frame.
fn open_door_as(view: &Entity<Footplate>, settled: bool, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let placed = Keeper::opened(window, cx, settled);
        view.update(cx, |view, _| {
            view.means.place = true;
            view.placed = placed;
        });
    });
}

/// The frame the file keeps, if it keeps one.
fn kept_frame(file: &std::path::Path) -> Option<Frame> {
    Settings::read(file).window
}

/// Quits the application, as the system's Quit does: what is to run as it
/// quits runs while the window is still there, and the window is gone
/// after it. Not by the test context's own `quit`, which first lets go of
/// the window's context, the one a test holds.
fn quit(cx: &mut VisualTestContext) {
    cx.app.borrow_mut().shutdown();
}

#[gpui::test]
fn with_the_door_open_a_resize_keeps_the_frame_once_after_the_pause(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    open_door(&view, cx);
    let before = Settings::read(&file);
    assert_eq!(before.window, None);
    let written = std::fs::read_to_string(&file).unwrap();

    // A drag, of which gpui tells step by step. Each step starts the pause
    // over: with more than one pause gone since the first, and less than
    // one since the last, nothing is written.
    let short = PAUSE - Duration::from_millis(100);
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    pass(cx, short);
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    pass(cx, short);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    assert_eq!(settings_of(&view, cx).window, None);

    // The window has stood for the pause: the frame it stands in is kept,
    // the last of the drag, with its display and its state.
    pass(cx, PAUSE - short);
    let kept = Settings::read(&file);
    let frame = kept.window.clone().expect("the frame is kept");
    assert_eq!((frame.width, frame.height), (1100., 760.));
    assert_eq!(frame.state, FrameState::Windowed);
    let display = cx.update(|window, cx| window.display(cx).unwrap().uuid().unwrap().to_string());
    assert_eq!(frame.uuid, display);
    // The window has it as the file does, and every other setting is as
    // it was.
    assert_eq!(settings_of(&view, cx), kept);
    assert_eq!(
        Settings {
            window: None,
            ..kept.clone()
        },
        before
    );

    // Once: with the file taken away, nothing puts it back, however long
    // the window stands. Nor does the window's leaving the front and
    // coming back, of which gpui tells as of a change of its bounds.
    std::fs::remove_file(&file).unwrap();
    pass(cx, PAUSE * 4);
    cx.deactivate_window();
    pass(cx, PAUSE * 2);
    cx.update(|window, _| window.activate_window());
    pass(cx, PAUSE * 2);
    cx.update(|window, cx| window.bounds_changed(cx));
    pass(cx, PAUSE * 2);
    assert!(!file.exists());

    // The next resize is kept as the first was, with what was kept before.
    cx.simulate_resize(gpui::size(px(900.), px(640.)));
    pass(cx, PAUSE);
    let frame = kept_frame(&file).expect("the frame is kept");
    assert_eq!((frame.width, frame.height), (900., 640.));
    assert_eq!(
        Settings::read(&file),
        Settings {
            window: Some(frame),
            ..before
        }
    );
}

#[gpui::test]
fn with_the_door_shut_a_resize_keeps_nothing(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    // The door as every test's window has it.
    assert!(!view.read_with(cx, |view, _| view.means.place));
    let written = std::fs::read_to_string(&file).unwrap();

    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    pass(cx, PAUSE * 4);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    assert_eq!(kept_frame(&file), None);
    assert_eq!(settings_of(&view, cx).window, None);

    // Nor as the window is asked to close.
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    cx.simulate_close();
    pass(cx, PAUSE * 4);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    assert_eq!(settings_of(&view, cx).window, None);

    // Another setting is kept as ever, and gains no frame on its way.
    cx.simulate_keystrokes("secondary-=");
    assert_eq!(Settings::read(&file).text, 15);
    assert_eq!(kept_frame(&file), None);

    // Nor as footplate quits.
    let written = std::fs::read_to_string(&file).unwrap();
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    quit(cx);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    assert_eq!(settings_of(&view, cx).window, None);
}

#[gpui::test]
fn a_window_that_was_never_moved_keeps_no_frame(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    open_door(&view, cx);
    let written = std::fs::read_to_string(&file).unwrap();

    // gpui tells of the bounds as the window leaves the front and comes
    // to it, and at a resize to the size it has: none of it is a change.
    cx.deactivate_window();
    pass(cx, PAUSE * 2);
    cx.update(|window, _| window.activate_window());
    pass(cx, PAUSE * 2);
    let stands = cx.update(|window, _| window.viewport_size());
    cx.simulate_resize(stands);
    pass(cx, PAUSE * 2);
    // Nor is closing it, or quitting.
    cx.simulate_close();
    quit(cx);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    assert_eq!(settings_of(&view, cx).window, None);
}

#[gpui::test]
fn the_frame_a_desktop_gives_a_new_window_is_not_kept(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    open_door_as(&view, false, cx);
    let written = std::fs::read_to_string(&file).unwrap();

    // The desktop gives the new window a size, then another, before it has
    // stood still: the launch's doing, and nobody's.
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    pass(cx, PAUSE / 2);
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    pass(cx, PAUSE);
    // Nor is it kept as the window leaves the front and comes back, or as
    // it is asked to close.
    cx.deactivate_window();
    pass(cx, PAUSE);
    cx.update(|window, _| window.activate_window());
    cx.simulate_close();
    pass(cx, PAUSE);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    assert_eq!(settings_of(&view, cx).window, None);

    // What the person makes of it after that is kept.
    cx.simulate_resize(gpui::size(px(900.), px(640.)));
    pass(cx, PAUSE);
    let frame = kept_frame(&file).expect("the frame is kept");
    assert_eq!((frame.width, frame.height), (900., 640.));
}

#[gpui::test]
fn a_launch_into_a_kept_state_rewrites_nothing_until_the_window_is_moved(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let left = Frame {
        x: 40.,
        y: 60.,
        width: 1000.,
        height: 700.,
        uuid: "gone".to_string(),
        state: FrameState::Maximized,
    };
    Settings {
        window: Some(left.clone()),
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let (view, cx) = opened_kept(&yard, &file, cx);
    // The window knows which state the launch asked for (whose coming the
    // test platform cannot play: place.rs has the rule and its tests).
    assert_eq!(
        view.read_with(cx, |view, _| view.placed.asked),
        Some(FrameState::Maximized)
    );
    view.update(cx, |view, _| view.means.place = true);

    // It leaves the front and comes back, still a plain window: the file
    // says maximized as it did.
    cx.deactivate_window();
    pass(cx, PAUSE);
    cx.update(|window, _| window.activate_window());
    pass(cx, PAUSE);
    assert_eq!(kept_frame(&file), Some(left.clone()));

    // The person resizes it: it is kept as they left it.
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    pass(cx, PAUSE);
    let frame = kept_frame(&file).expect("the frame is kept");
    assert_eq!((frame.width, frame.height), (1100., 760.));
    assert_eq!(frame.state, FrameState::Windowed);
}

#[gpui::test]
fn the_state_a_launch_asked_for_is_noted_at_the_word_of_it(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    open_door(&view, cx);
    // The test platform has plain windows alone, so a plain one stands in
    // for the state that was asked for.
    view.update(cx, |view, _| {
        view.placed.asked = Some(FrameState::Windowed);
    });
    let written = std::fs::read_to_string(&file).unwrap();

    // It comes, with the frame the system gives it: noted before the
    // window has stood still, and nothing of it is kept.
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    assert_eq!(view.read_with(cx, |view, _| view.placed.asked), None);
    pass(cx, PAUSE);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);

    // What comes after it is the person's, in the same half second too.
    view.update(cx, |view, _| {
        view.placed.asked = Some(FrameState::Windowed);
    });
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    cx.simulate_resize(gpui::size(px(900.), px(640.)));
    pass(cx, PAUSE);
    let frame = kept_frame(&file).expect("the frame is kept");
    assert_eq!((frame.width, frame.height), (900., 640.));
}

#[gpui::test]
fn a_window_told_of_no_change_is_not_read_as_footplate_quits(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    // Another frame than it opened in, with no word of it that the keeper
    // heard: the door was shut. What a window reads as with no word of a
    // change (a Mac's that is hidden, on a display that is gone) is not
    // where a person put it.
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    view.update(cx, |view, _| view.means.place = true);
    let written = std::fs::read_to_string(&file).unwrap();
    cx.simulate_close();
    quit(cx);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    assert_eq!(settings_of(&view, cx).window, None);
}

#[gpui::test]
fn a_frame_changed_a_moment_before_is_kept_as_the_window_closes_and_as_footplate_quits(
    cx: &mut TestAppContext,
) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    open_door(&view, cx);

    // The close button, before the pause is over: the window is there to
    // read, and where closing quits it is gone before quitting asks.
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    assert_eq!(kept_frame(&file), None);
    cx.simulate_close();
    let frame = kept_frame(&file).expect("the frame is kept at the close");
    assert_eq!((frame.width, frame.height), (1000., 700.));
    // The pause that was running finds nothing new to keep.
    std::fs::remove_file(&file).unwrap();
    pass(cx, PAUSE * 2);
    assert!(!file.exists());

    // Quitting, before the pause is over.
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    assert!(!file.exists());
    quit(cx);
    let frame = kept_frame(&file).expect("the frame is kept at the quit");
    assert_eq!((frame.width, frame.height), (1100., 760.));
    assert_eq!(settings_of(&view, cx).window, Some(frame));
}

#[gpui::test]
fn a_window_that_does_not_show_keeps_the_frame_it_is_given(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    open_door(&view, cx);

    // The system may give a window another frame while it is off the
    // screen, as when its display is unplugged: that frame is kept like
    // any other, since the window is a window as it was.
    cx.simulate_visibility_change(gpui::WindowVisibility::Hidden);
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    pass(cx, PAUSE);
    let frame = kept_frame(&file).expect("the frame is kept");
    assert_eq!((frame.width, frame.height), (1000., 700.));
    assert_eq!(frame.state, FrameState::Windowed);
    assert_eq!(settings_of(&view, cx).window, Some(frame));
}

#[gpui::test]
fn a_kept_frame_stays_through_the_other_settings_changes(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    open_door(&view, cx);
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    pass(cx, PAUSE);
    let frame = kept_frame(&file).expect("the frame is kept");

    // The text size is written by its own key: the frame is written with
    // it, as it stands.
    cx.simulate_keystrokes("secondary-=");
    let kept = Settings::read(&file);
    assert_eq!(kept.text, 15);
    assert_eq!(kept.window, Some(frame.clone()));

    // And a frame kept after it carries the text size.
    cx.simulate_resize(gpui::size(px(1240.), px(820.)));
    pass(cx, PAUSE);
    let kept = Settings::read(&file);
    assert_eq!(kept.text, 15);
    assert_eq!(
        kept.window,
        Some(Frame {
            width: 1240.,
            height: 820.,
            ..frame
        })
    );
    assert_eq!(settings_of(&view, cx), kept);
}

#[gpui::test]
fn the_next_launch_opens_in_the_frame_that_was_kept(cx: &mut TestAppContext) {
    let (_dir, file) = settings_file();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    open_door(&view, cx);
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    pass(cx, PAUSE);

    // What main.rs asks as the next launch opens its window: the frame the
    // file keeps, on the display it was kept on. It is asked for a little
    // away from the display's corner, where the test platform has its
    // windows and Windows has no room for a title bar above them.
    let frame = kept_frame(&file).expect("the frame is kept");
    let frame = Frame {
        x: frame.x + 40.,
        y: frame.y + 60.,
        ..frame
    };
    let display = cx.update(|window, cx| window.display(cx).unwrap().id());
    let (bounds, on) = cx.update(|_, cx| here(Some(&frame), cx));
    assert_eq!(on, Some(display));
    let gpui::WindowBounds::Windowed(bounds) = bounds else {
        panic!("the window was left windowed: {bounds:?}");
    };
    assert_eq!(bounds.size, gpui::size(px(1000.), px(700.)));
    assert_eq!(
        (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
        (frame.x, frame.y)
    );
}
