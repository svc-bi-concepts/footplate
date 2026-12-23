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

/// A letter typed at the open menu is no key of the card under it, which a
/// person who looks for a row by its letter would find answered: nothing is
/// put aside, declined, picked or approved, and Tab moves no row behind it.
#[cfg(unix)]
#[gpui::test]
fn the_card_s_keys_rest_while_the_menu_is_open(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &dir.path().join("settings.json"), cx);
    no_bar(&view, cx);
    let selected = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned())
    };
    let before = selected(cx);
    let calls = yard.calls();
    cx.dispatch_action(OpenAppMenu);
    cx.simulate_keystrokes("x d 1 a e secondary-enter tab");
    assert!(stands(&view, cx));
    assert_eq!(selected(cx), before);
    assert_eq!(yard.calls(), calls, "nothing was asked of the yard");
    cx.simulate_keystrokes("escape");
    assert!(!stands(&view, cx));
    // The card has its keys again.
    assert!(view.update_in(cx, |v, window, cx| v.can(Id::CardPutAside, window, cx)));
    // So with the card's own menu.
    click_on(cx, "card menu");
    assert!(drawn(cx, "card menu list"));
    let calls = yard.calls();
    cx.simulate_keystrokes("x d 1 a e secondary-enter tab");
    assert_eq!(selected(cx), before);
    assert_eq!(yard.calls(), calls, "nothing was asked of the yard");
}

/// What a row opens keeps the keys it took: the menu does not take them back
/// as it shuts.
#[gpui::test]
fn a_row_that_opens_a_form_leaves_the_keys_in_it(cx: &mut TestAppContext) {
    let posthog = Posthog::start();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    no_bar(&view, cx);
    view.update(cx, |v, _| v.means.feedback = feedback_to(&posthog));
    click_on(cx, "rail menu");
    // About, Settings, File, Edit, View, Appearance, Go, Yard, Card, Help.
    into(cx, 10);
    click_on(cx, "menu row SendFeedback");
    assert!(!stands(&view, cx));
    assert_eq!(form_focus(&view, cx), "message");
}

/// Where a context drawer has the list's room there is no list to hide: the
/// command rests, and changes nothing that shows only once the drawer shuts.
#[gpui::test]
fn the_sidebar_s_command_rests_while_a_drawer_has_its_room(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let key = commands::command(Id::ToggleSidebar).key.unwrap();
    for (wide, can) in [(1280., true), (1100., false), (960., false)] {
        cx.simulate_resize(gpui::size(px(wide), px(800.)));
        wait(cx, "the conversation's head", |cx| {
            drawn(cx, "talk context yardmaster")
        });
        click_on(cx, "talk context yardmaster");
        wait(cx, "the drawer", |cx| drawn(cx, "context drawer"));
        cx.simulate_keystrokes(key.on(keys::MAC));
        let hidden = view.read_with(cx, |v, _| v.settings.sidebar_hidden);
        assert_eq!(hidden, can, "{wide}");
        if hidden {
            cx.simulate_keystrokes(key.on(keys::MAC));
        }
        cx.simulate_keystrokes("escape");
        assert!(drawn(cx, "rows"), "{wide}");
    }
}
