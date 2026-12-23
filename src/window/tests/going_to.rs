//! Window tests of Go to….

use super::decide_cards::on_a_card;
use super::menus_at::a_yard_of_bands;
use super::*;

/// Opens Go to… by its key and types `typed`.
fn go(cx: &mut VisualTestContext, typed: &str) {
    cx.simulate_keystrokes("secondary-k");
    assert!(drawn(cx, "go to"), "Go to… did not open");
    cx.simulate_input(typed);
    cx.run_until_parked();
}

/// The window on a yard with bands and lines, once its reads are in.
fn on_the_bands<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the reads", |cx| {
        groups_of(&view, cx).is_some()
            && routes_of(&view, cx).is_some()
            && view.read_with(cx, |v, _| !v.model.as_ref().unwrap().depots().is_empty())
    });
    (view, cx)
}

/// ⌘K opens the field over a conversation with the keys in it; Return goes
/// to the row that answers best, for each kind of place there is.
#[gpui::test]
fn return_goes_where_the_letters_say(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_bands(&yard, cx);
    let entry = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.agents_shown().then(|| v.yard_entry()))
    };
    let row = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned())
    };
    go(cx, "agent gr");
    assert!(drawn(cx, "go row Agent Groups") && !drawn(cx, "go row Decide"));
    cx.simulate_keystrokes("enter");
    assert!(!drawn(cx, "go to"));
    assert_eq!(entry(cx), Some(crate::window::yard::YardEntry::Groups));
    // A place that shows already stays: Return never shuts it.
    go(cx, "yard");
    cx.simulate_keystrokes("enter");
    assert!(entry(cx).is_some());
    // A section of the settings, from the Yard view and again from itself.
    for _ in 0..2 {
        go(cx, "voice");
        cx.simulate_keystrokes("enter");
        assert!(drawn(cx, "settings pane"));
        assert_eq!(
            view.read_with(cx, |v, _| v.settings.section),
            settings::Section::Voice
        );
    }
    go(cx, "pages");
    cx.simulate_keystrokes("enter");
    assert!(view.read_with(cx, |v, _| v.pages_shown()));
    go(cx, "footplate def");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        row(cx),
        Some(Selected::Flow(
            "footplate".into(),
            "default".into(),
            String::new()
        ))
    );
    go(cx, "assem");
    cx.simulate_keystrokes("enter");
    assert_eq!(row(cx), Some(Selected::Conversation("assembly".into())));
    go(cx, "decide");
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Decisions);
}

/// The arrows and Tab walk the rows and stop at the ends, and a press on a
/// row goes to it. What is typed is the field's, and never the composer's
/// under it.
#[gpui::test]
fn the_rows_are_walked_and_pressed(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_bands(&yard, cx);
    let at = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.going.as_ref().map(|going| going.at()))
    };
    cx.simulate_input("half a line");
    go(cx, "");
    assert_eq!(at(cx), Some(0));
    cx.simulate_keystrokes("up");
    assert_eq!(at(cx), Some(0));
    cx.simulate_keystrokes("down tab down");
    assert_eq!(at(cx), Some(3));
    cx.simulate_keystrokes("shift-tab up");
    assert_eq!(at(cx), Some(1));
    // The chosen row is in view, however far down it stands.
    cx.simulate_keystrokes(&vec!["down"; 60].join(" "));
    let (rows, chosen) = (bounds_of(cx, "go rows"), bounds_of(cx, "go chosen"));
    assert!(rows.contains(&chosen.origin), "{chosen:?} in {rows:?}");
    // Typing begins at the best row again.
    cx.simulate_input("lines");
    assert_eq!(at(cx), Some(0));
    click_on(cx, "go row Lines");
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Timetable);
    click_on(cx, "rail chat");
    assert_eq!(
        view.read_with(cx, |v, cx| v.line.read(cx).value().to_string()),
        "half a line"
    );
}

/// Esc, the key again and a press beside the sheet shut it, and the
/// composer has the keys again. Nothing under it hears the press.
#[gpui::test]
fn it_is_left_as_it_was_opened(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_bands(&yard, cx);
    let typing = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.read(cx).line.focus_handle(cx).is_focused(window))
    };
    assert!(typing(cx));
    for left in ["escape", "secondary-k"] {
        go(cx, "zzz");
        assert!(drawn(cx, "go none") && !typing(cx));
        // There is no row to go to, and Return goes nowhere.
        cx.simulate_keystrokes("enter");
        assert!(drawn(cx, "go to"));
        cx.simulate_keystrokes(left);
        assert!(!drawn(cx, "go to") && typing(cx), "{left}");
    }
    go(cx, "");
    let tile = bounds_of(cx, "rail decisions").center();
    cx.simulate_click(tile, gpui::Modifiers::default());
    assert!(!drawn(cx, "go to") && typing(cx));
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Chat);
}

/// A key of the window's that takes the person elsewhere takes the sheet
/// with it.
#[gpui::test]
fn it_goes_with_what_it_stood_over(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_bands(&yard, cx);
    for keys in [
        "secondary-,",
        "secondary-shift-y",
        "secondary-]",
        "secondary-/",
    ] {
        go(cx, "");
        cx.simulate_keystrokes(keys);
        assert!(!drawn(cx, "go to"), "{keys}");
        if view.read_with(cx, |v, _| v.show_keys) {
            // From the cheatsheet it opens in that one's place.
            go(cx, "");
            assert!(!drawn(cx, "keys"));
            cx.simulate_keystrokes("escape");
        }
    }
    assert!(!drawn(cx, "go to"));
}

/// Return on an ask's row opens its card and answers nothing: not a run's
/// approval, and not with the key that would approve on the card.
#[cfg(unix)]
#[gpui::test]
fn return_opens_an_ask_and_answers_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &dir.path().join("settings.json"), cx);
    let card = view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned());
    click_on(cx, "rail chat");
    go(cx, "take more");
    cx.simulate_keystrokes("secondary-enter");
    assert!(drawn(cx, "go to"), "only Return goes");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Decisions);
    assert_eq!(
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned()),
        card
    );
    // A card's own keys are letters in the field.
    go(cx, "xda1");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    for call in ["ApproveRun", "AnswerAsk", "DeferAsk", "DeclineAsk"] {
        assert!(yard.asked(call).is_empty(), "{call}");
    }
}

/// Another yard is a row by its name, the open one is none, and Return
/// opens it.
#[cfg(unix)]
#[gpui::test]
fn another_yard_is_a_row(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_yard_of_jo(&second);
    second.answer(
        "UserInbox",
        r#"{"result": {"mail": [{"seq": 12, "from": "yardmaster", "to": "jo", "text": "One", "read": false}, {"seq": 13, "from": "yardmaster", "to": "jo", "text": "Two", "read": false}], "unread": 2, "last": 13, "from": ["yardmaster"]}}"#,
    );
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    let open = view.read_with(cx, |v, _| v.yard.clone());
    go(cx, "");
    let all = view.read_with(cx, |v, _| v.going.as_ref().unwrap().titles());
    assert!(all.contains(&"second home".to_string()) && !all.contains(&open));
    cx.simulate_input("second");
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |v, _| v.yard.clone()), "second home");
    assert!(!drawn(cx, "go to"));
}

/// It does not stand where no yard answered, nor over what asks first.
#[gpui::test]
fn it_opens_over_nothing_that_asks_first(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_bands(&yard, cx);
    let can = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let v = view.read(cx);
            v.can(crate::window::commands::Id::GoTo, window, cx)
        })
    };
    assert!(can(cx));
    view.update(cx, |v, cx| {
        v.about = Some(crate::window::state::About { seen: None });
        cx.notify();
    });
    assert!(!can(cx));
    view.update(cx, |v, cx| {
        v.about = None;
        v.model = None;
        cx.notify();
    });
    assert!(!can(cx));
}

/// The window's own menu, where a system has no bar, and the sheet never
/// stand together, and each leaves the keys where they were.
#[gpui::test]
fn the_window_s_own_menu_and_the_sheet_take_turns(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_bands(&yard, cx);
    view.update(cx, |v, _| v.means.apple = false);
    go(cx, "");
    cx.dispatch_action(OpenAppMenu);
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(v.app_menu.is_open() && v.going.is_none())
    });
    cx.dispatch_action(GoTo);
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(!v.app_menu.is_open() && v.going.is_some())
    });
    cx.simulate_keystrokes("escape");
    assert!(cx.update(|window, cx| view.read(cx).line.focus_handle(cx).is_focused(window)));
}

/// A Return held down goes to the ask and answers nothing there, however
/// often the system repeats it. Let go and pressed again, it answers.
#[gpui::test]
fn a_return_held_down_answers_nothing(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let titles =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.going.as_ref().unwrap().titles());
    go(cx, "");
    let head = view.read_with(cx, |v, _| {
        let cards = v.model.as_ref().unwrap().decide_cards();
        cards
            .iter()
            .find(|c| c.ask == Some(3))
            .unwrap()
            .head
            .clone()
    });
    assert!(titles(cx).contains(&head));
    cx.simulate_input(&head);
    cx.simulate_keystrokes("enter enter enter");
    cx.run_until_parked();
    assert!(!drawn(cx, "go to"));
    assert_eq!(current_ask_of(&view, cx), 3);
    assert!(yard.asked("AnswerAsk").is_empty());
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
}

/// Opened over a card's menu or from a field that goes away with its page,
/// it leaves the keys with the window, which hears the next one.
#[gpui::test]
fn the_keys_are_never_left_with_what_is_gone(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let held = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.read(cx).focus.contains_focused(window, cx))
    };
    cx.simulate_keystrokes(".");
    assert!(drawn(cx, "card menu list"));
    go(cx, "");
    assert!(!drawn(cx, "card menu list"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!drawn(cx, "go to") && held(cx));
    go(cx, "connection");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.yard_entry()),
        crate::window::yard::YardEntry::Connection
    );
    let field = view.read_with(cx, |v, _| v.view.clone());
    cx.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
    go(cx, "agents & you");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!drawn(cx, "go to") && held(cx));
    go(cx, "voice");
    cx.simulate_keystrokes("enter");
    assert!(drawn(cx, "settings pane") && held(cx));
}

/// While it stands, the card under it takes no command, not from a menu
/// either, and a page of the Yard that a menu opens takes it away.
#[gpui::test]
fn what_is_under_it_takes_no_command(cx: &mut TestAppContext) {
    use crate::window::commands::Id;
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let can =
        |cx: &mut VisualTestContext, id| cx.update(|window, cx| view.read(cx).can(id, window, cx));
    assert!(can(cx, Id::CardAskAbout) && can(cx, Id::CardExpand));
    go(cx, "");
    for id in [Id::CardAskAbout, Id::CardExpand, Id::CardPutAside] {
        assert!(!can(cx, id));
    }
    assert!(can(cx, Id::GoTo));
    for id in [Id::OpenConnection, Id::OpenAgentsYou] {
        view.update_in(cx, |v, window, cx| v.perform(id, window, cx));
        cx.run_until_parked();
        assert!(!drawn(cx, "go to"));
        go(cx, "");
    }
}

/// The yard's notices are a place as a crew member is.
#[gpui::test]
fn the_notices_are_a_row(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_bands(&yard, cx);
    go(cx, "notices");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned()),
        Some(Selected::Yard)
    );
}

/// The person's own conversation is found by the name the list gives it.
#[gpui::test]
fn your_notes_are_found_by_the_name_the_list_gives_them(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_bands(&yard, cx);
    go(cx, "your notes");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned()),
        Some(Selected::Conversation("jo".into()))
    );
}
