//! Window tests of the menu button of Linux and Windows.

use super::commands::{self, Id};
use super::hints::tip_of;
use super::*;

/// The window as a system with no menu bar has it.
fn no_bar(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.means.apple = false;
        cx.notify();
    });
    cx.run_until_parked();
}

fn stands(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |v, _| v.app_menu.is_open())
}

/// Moves the menu to the row `down` rows from its top, and into the menu
/// that row has.
fn into(cx: &mut VisualTestContext, down: usize) {
    cx.simulate_keystrokes(&["down"].repeat(down).join(" "));
    cx.simulate_keystrokes("right");
}

/// A Mac has its bar, and the room is the traffic lights'.
#[gpui::test]
fn a_mac_s_rail_has_no_menu(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    view.update(cx, |v, cx| {
        v.means.apple = true;
        cx.notify();
    });
    assert!(!drawn(cx, "rail menu"));
    cx.dispatch_action(OpenAppMenu);
    assert!(!stands(&view, cx));
}

/// The button opens the menu under it and a second press shuts it, as Esc
/// and a press elsewhere do; F10 is the same button. What had the keys has
/// them again.
#[gpui::test]
fn the_button_opens_the_menu_and_shuts_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    no_bar(&view, cx);
    let typing = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.read(cx).line.focus_handle(cx).is_focused(window))
    };
    assert!(typing(cx));
    assert_eq!(tip_of(cx, "rail menu").as_deref(), Some("Menu (F10)"));

    click_on(cx, "rail menu");
    assert!(stands(&view, cx) && !typing(cx));
    let (button, list) = (bounds_of(cx, "rail menu"), bounds_of(cx, "rail menu list"));
    assert!(list.top() >= button.bottom(), "{list:?} over {button:?}");
    assert!((list.left() - button.left()).abs() < px(2.));
    click_on(cx, "rail menu");
    assert!(!stands(&view, cx) && typing(cx));

    // Again by the button: the press before left nothing behind.
    click_on(cx, "rail menu");
    assert!(stands(&view, cx));
    cx.simulate_keystrokes("escape");
    assert!(!stands(&view, cx) && typing(cx));

    cx.dispatch_action(OpenAppMenu);
    assert!(stands(&view, cx));
    cx.simulate_click(gpui::point(px(700.), px(300.)), gpui::Modifiers::default());
    assert!(!stands(&view, cx));
}

/// A row acts as the bar's item would, on what had the keys before the menu:
/// Settings opens, and Paste goes in the line that was typed in.
#[gpui::test]
fn a_row_acts_on_what_had_the_keys(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    no_bar(&view, cx);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("pasted".into()));
    click_on(cx, "rail menu");
    // About, Settings, File, Edit.
    into(cx, 4);
    assert!(drawn(cx, "menu row EditPaste"));
    click_on(cx, "menu row EditPaste");
    assert!(!stands(&view, cx));
    let line = view.read_with(cx, |v, cx| v.line.read(cx).value().to_string());
    assert_eq!(line, "pasted");

    click_on(cx, "rail menu");
    click_on(cx, "menu row OpenSettings");
    assert!(!stands(&view, cx));
    assert!(view.read_with(cx, |v, _| v.settings_open));
}

/// What cannot run is there and takes no press, as it was before the menu
/// had the keys: no card is in view over a conversation.
#[gpui::test]
fn a_row_that_cannot_run_takes_no_press(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    no_bar(&view, cx);
    let can = view.update_in(cx, |v, window, cx| v.can(Id::CardPutAside, window, cx));
    assert!(!can);
    click_on(cx, "rail menu");
    // About, Settings, File, Edit, View, Appearance, Go, Yard, Card.
    into(cx, 9);
    assert!(drawn(cx, "menu row CardPutAside"));
    click_on(cx, "menu row CardPutAside");
    assert!(stands(&view, cx), "a row at rest leaves the menu open");
}

/// Hide Sidebar takes the list away and says Show Sidebar after; its key does
/// the same. In Build and under a sheet there is no list of the yard's to
/// hide, and neither does anything.
#[gpui::test]
fn the_sidebar_hides_from_the_menu_and_by_its_key(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let key = commands::command(Id::ToggleSidebar).key.unwrap();
    let key = key.on(keys::MAC);
    let title = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            commands::title(Id::ToggleSidebar, &v.bar(window, cx)).to_string()
        })
    };
    assert_eq!(title(cx), "Hide Sidebar");
    cx.simulate_keystrokes(key);
    assert!(!drawn(cx, "rows"));
    assert_eq!(title(cx), "Show Sidebar");
    cx.simulate_keystrokes(key);
    assert!(drawn(cx, "rows"));

    cx.simulate_keystrokes("secondary-,");
    let can = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.can(Id::ToggleSidebar, window, cx))
    };
    assert!(!can(cx));
    cx.simulate_keystrokes(key);
    assert!(!view.read_with(cx, |v, _| v.settings.sidebar_hidden));
    cx.simulate_keystrokes("secondary-,");
    assert!(can(cx));
}

/// The sheet's switch turns the key hints on and off at once and leaves the
/// keys where they were, and Close shuts the sheet.
#[gpui::test]
fn the_shortcuts_turn_the_hints_on_and_off(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let typing = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.read(cx).line.focus_handle(cx).is_focused(window))
    };
    assert!(typing(cx));
    cx.dispatch_action(Shortcuts);
    assert!(drawn(cx, "keys card") && drawn(cx, "keys hints switch on"));
    click_on(cx, "keys hints switch");
    assert!(!view.read_with(cx, |v, _| v.hints()));
    assert!(drawn(cx, "keys hints switch off") && drawn(cx, "keys card"));
    assert!(typing(cx));
    click_on(cx, "keys close");
    assert!(!drawn(cx, "keys card"));
    assert!(typing(cx));
}
