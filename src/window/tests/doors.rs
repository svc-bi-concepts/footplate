//! Window tests of the acts whose only door was a key: each has a control
//! that does the same. The one here is of every key at once; each door's own
//! test stands with the view it is in.

use super::menus_at::{a_yard_of_bands, on_the_page};
use super::*;

/// The window's key hints off, as a Mac has them.
fn hints_off(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| v.key_hints_on(false, cx));
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.hints()));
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
