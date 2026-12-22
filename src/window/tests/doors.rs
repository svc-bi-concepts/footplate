//! Window tests of the acts whose only door was a key: each has a control
//! that does the same. The two here are of every key at once; each door's
//! own test stands with the view it is in.

use super::menus_at::{a_yard_of_bands, on_the_page};
use super::*;

/// The window's key hints off, as a Mac has them.
fn hints_off(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| v.key_hints_on(false, cx));
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.hints()));
}

/// With no key hint drawn, what a card promises still stands in words: that
/// Enter approves nothing, and what an approval runs.
#[cfg(unix)]
#[gpui::test]
fn the_promises_stand_with_hints_off(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &dir.path().join("settings.json"), cx);
    hints_off(&view, cx);
    assert!(drawn(cx, "promise card") || drawn(cx, "promise pinned"));
    // And it is so.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(yard.asked("ApproveRun").is_empty());
}

/// Every key acts whether or not the window draws it.
#[gpui::test]
fn every_key_acts_with_hints_off(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    hints_off(&view, cx);
    assert!(!drawn(cx, "agents key tab"));
    cx.simulate_keystrokes("tab");
    assert!(view.read_with(cx, |v, _| v.agents_band.is_some()));
    cx.simulate_keystrokes(".");
    assert!(view.read_with(cx, |v, _| v.providers_menu.is_some()));
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("enter");
    assert!(view.read_with(cx, |v, _| v.agents_editing.is_some()));
    cx.simulate_keystrokes("escape");
    // The keys of every view, and the new ones among them.
    cx.simulate_keystrokes("secondary-/");
    assert!(view.read_with(cx, |v, _| v.show_keys));
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("alt-secondary-2");
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Decisions);
    cx.simulate_keystrokes("secondary-shift-y");
    assert!(view.read_with(cx, |v, _| v.agents_shown()));
    cx.simulate_keystrokes("secondary-,");
    assert!(view.read_with(cx, |v, _| v.settings_open));
}
