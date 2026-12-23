//! Window tests of the People & Access group of the Yard view: Grants,
//! Teammates, Pair a Phone and the Invite form.

use super::*;

/// What a `none open` answer to `DevicePairState` is.
#[cfg(unix)]
const NONE_OPEN: &str =
    r#"{"error": {"code": "not-found", "message": "an open device pairing: not found"}}"#;

/// The answer to `DevicePairState` while one is open for `device`.
#[cfg(unix)]
fn pairing_for(device: &str) -> String {
    let ends = (chrono::Utc::now() + chrono::TimeDelta::minutes(9)).to_rfc3339();
    json!({"result": {"user": "jo", "device": device, "state": "open",
        "expires": ends, "code": "K7QM-2XPD",
        "qr": "https://edge.example.com#K7QM-2XPD#jo/edgeyard"}})
    .to_string()
}

/// The Yard view over jo's conversation with the yardmaster.
fn on_the_yard<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("Teammates", r#"{"result": []}"#);
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    to_people(&view, cx);
    (view, cx)
}

/// The pages of People & Access are the Yard view's, in the operator's
/// window: they stand over what was open, which is there again when the view
/// is left, in the mode it was in. No list of a mode has them.
#[gpui::test]
fn a_page_of_people_leaves_what_was_open_as_it_was(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_the_yard(&yard, cx);
    let at = |cx: &mut VisualTestContext| (rail_mode(&view, cx), open_row(&view, cx));
    let before = at(cx);
    assert!(before.1.is_some());
    for (row, pane, keys) in [
        ("row teammates", Selected::Teammates, KeysView::Teammates),
        ("row grants", Selected::Grants, KeysView::Grants),
    ] {
        click_on(cx, row);
        cx.run_until_parked();
        assert_eq!(people(&view, cx), Some(pane));
        assert_eq!(view.read_with(cx, |v, _| v.keys_view()), keys);
        assert_eq!(at(cx), before, "{row}");
    }
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!agents_open(&view, cx));
    assert_eq!(people(&view, cx), None);
    assert_eq!(at(cx), before);
    // From a mode's own row a door leads there, and back.
    to_decisions(&view, cx);
    let before = at(cx);
    view.update_in(cx, |v, window, cx| v.select(Selected::Grants, window, cx));
    cx.run_until_parked();
    assert_eq!(people(&view, cx), Some(Selected::Grants));
    assert_eq!(at(cx), before);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(at(cx), before);
}

/// Each page is read again as it comes to show, by whatever brought it
/// there, and by no frame after.
#[gpui::test]
fn a_page_of_people_is_read_as_it_comes_to_show(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_the_yard(&yard, cx);
    let reads = yard.asked("Teammates").len();
    click_on(cx, "row teammates");
    wait(cx, "the teammates read", |_| {
        yard.asked("Teammates").len() == reads + 1
    });
    for _ in 0..3 {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    assert_eq!(yard.asked("Teammates").len(), reads + 1);
    // Tab goes on to the next page, and back to it reads it again.
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(people(&view, cx), Some(Selected::Grants));
    cx.simulate_keystrokes("shift-tab");
    wait(cx, "the teammates read again", |_| {
        yard.asked("Teammates").len() == reads + 2
    });
    assert_eq!(people(&view, cx), Some(Selected::Teammates));
}

/// An open pairing is said where the person is and on the way to it: by the
/// rail's dot, the group's head and the page's row.
// The page is the socket's: a yard at its listener is offered none.
#[cfg(unix)]
#[gpui::test]
fn an_open_pairing_shows_on_the_rail_and_at_the_group(cx: &mut TestAppContext) {
    let yard = Yard::start();
    yard.answer("DevicePairState", NONE_OPEN);
    let (view, cx) = on_the_yard(&yard, cx);
    assert!(drawn(cx, "row pairing"));
    assert!(!drawn(cx, "row pairing dot"));
    let tip = || ui::key_tip_given("agents tile").unwrap();
    assert!(!tip().contains("paired"), "{}", tip());
    // A device's name is as long as its owner made it.
    let device = "the-old-phone-in-the-signalbox-by-the-western-yard-throat";
    yard.answer("DevicePairState", &pairing_for(device));
    yard.emit(&format!(
        r#"{{"seq": 21, "kind": "device_pair_opened", "actor": "jo", "data": {{"user": "jo", "device": "{device}"}}}}"#
    ));
    wait(cx, "the pairing read", |cx| {
        view.read_with(cx, |v, _| v.phone_pairing().is_some())
    });
    cx.run_until_parked();
    assert!(drawn(cx, "row pairing dot"));
    let (row, says) = (
        bounds_of(cx, "row pairing"),
        bounds_of(cx, "row pairing count"),
    );
    assert!(says.right() <= row.right(), "{says:?} {row:?}");
    assert!(drawn(cx, "agents tile dot"));
    assert!(tip().contains("a phone is being paired"), "{}", tip());
}

/// `n` is Invite… on Teammates and New Route… on Routing, in one context,
/// and nothing on the pages that have neither.
#[gpui::test]
fn n_invites_on_teammates_and_adds_a_route_on_routing(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_the_yard(&yard, cx);
    let open = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            (v.invite.is_some(), v.agents_route_editing.is_some())
        })
    };
    let go = |cx: &mut VisualTestContext, entry: YardEntry| {
        view.update_in(cx, |v, window, cx| v.open_entry(entry, window, cx));
        cx.run_until_parked();
    };
    go(cx, YardEntry::Grants);
    cx.simulate_keystrokes("n");
    assert_eq!(open(cx), (false, false));
    go(cx, YardEntry::Teammates);
    cx.simulate_keystrokes("n");
    cx.run_until_parked();
    assert_eq!(open(cx), (true, false));
    // Esc shuts the form and the page stays; a second leaves the view.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(open(cx), (false, false));
    assert!(agents_open(&view, cx));
    // The form goes with its page.
    cx.simulate_keystrokes("n");
    cx.run_until_parked();
    go(cx, YardEntry::Connection);
    assert_eq!(open(cx), (false, false));
    if view.read_with(cx, |v, _| v.yard_entries().contains(&YardEntry::Routing)) {
        go(cx, YardEntry::Routing);
        cx.simulate_keystrokes("n");
        cx.run_until_parked();
        assert_eq!(open(cx), (false, true));
    }
}

/// The letters the Yard view's pages answer to are text in the form's fields
/// and in the phone's name: a space, `g`, a dot, `n` and `?` among them.
#[gpui::test]
fn the_view_s_keys_are_text_in_a_name_and_an_address(cx: &mut TestAppContext) {
    let yard = Yard::start();
    yard.answer("InviteTeammate", r#"{"result": {"does": []}}"#);
    let (view, cx) = on_the_yard(&yard, cx);
    let typed = "greg n. ng?";
    let type_it = |cx: &mut VisualTestContext| {
        for letter in typed.chars() {
            let key = match letter {
                ' ' => "space".to_string(),
                letter => letter.to_string(),
            };
            // A key that a binding takes types nothing.
            cx.simulate_keystrokes(&key);
        }
        cx.run_until_parked();
    };
    click_on(cx, "row teammates");
    cx.run_until_parked();
    click_on(cx, "teammates invite");
    cx.run_until_parked();
    cx.run_until_parked();
    type_it(cx);
    click_on(cx, "teammates invite email");
    type_it(cx);
    view.read_with(cx, |v, cx| {
        assert_eq!(v.invite_name.read(cx).value().as_ref(), typed);
        assert_eq!(v.invite_email.read(cx).value().as_ref(), typed);
        assert!(!v.show_keys, "a `?` typed opens no sheet");
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    if view.read_with(cx, |v, _| v.yard_entries().contains(&YardEntry::PairPhone)) {
        click_on(cx, "row pairing");
        cx.run_until_parked();
        click_on(cx, "pairing name");
        type_it(cx);
        view.read_with(cx, |v, cx| {
            assert_eq!(v.device_name.read(cx).value().as_ref(), typed);
            assert_eq!(v.people_shown(), Some(Selected::Pairing));
        });
        // Gone from the page, its field keeps no key from the window.
        click_on(cx, "row grants");
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!agents_open(&view, cx));
    }
}

/// The form's fields and buttons are one ring for Tab, the page behind it
/// out of it.
#[gpui::test]
fn tab_stays_in_the_invite_form(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_the_yard(&yard, cx);
    click_on(cx, "row teammates");
    cx.run_until_parked();
    cx.simulate_keystrokes("n");
    cx.run_until_parked();
    cx.run_until_parked();
    let on = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let v = view.read(cx);
            [&v.invite_name, &v.invite_email].map(|f| f.focus_handle(cx).is_focused(window))
        })
    };
    assert_eq!(on(cx), [true, false]);
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(on(cx), [false, true]);
    for _ in 0..8 {
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        assert_eq!(people(&view, cx), Some(Selected::Teammates));
        if on(cx)[0] {
            break;
        }
    }
    assert_eq!(on(cx), [true, false], "round to the name");
}

/// The labels of the Invite form stand on one line at the largest text size,
/// as at the usual one, clear of their fields.
#[gpui::test]
fn the_invite_form_s_labels_grow_with_the_text(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_the_yard(&yard, cx);
    click_on(cx, "row teammates");
    cx.run_until_parked();
    cx.simulate_keystrokes("n");
    wait(cx, "the form", |cx| drawn(cx, "teammates invite panel"));
    let columns = |cx: &mut VisualTestContext| {
        let label = |cx: &mut VisualTestContext, name: &str| {
            bounds_of(cx, &format!("teammates invite label {name}"))
        };
        let (name, address) = (label(cx, "Name"), label(cx, "Address"));
        assert_eq!(name.size.height, address.size.height, "one line each");
        assert!(address.right() < bounds_of(cx, "teammates invite email").left());
        address.size.width
    };
    let usual = columns(cx);
    view.update(cx, |v, cx| {
        v.settings.text = 20;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(columns(cx) > usual * 1.4);
}

/// ⌘Z on a page of People & Access is the last answer, as it is over a card,
/// and undoes no group's save.
#[gpui::test]
fn the_last_answer_is_what_is_taken_back_on_these_pages(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_the_yard(&yard, cx);
    click_on(cx, "row grants");
    cx.run_until_parked();
    let (takes, undo) = cx.update(|window, cx| {
        let v = view.read(cx);
        (v.takes_back(window, cx), v.undo_stands(window, cx))
    });
    assert!(takes);
    assert_eq!(undo, None);
    view.update_in(cx, |v, window, cx| {
        v.open_entry(YardEntry::Connection, window, cx)
    });
    cx.run_until_parked();
    assert!(!cx.update(|window, cx| view.read(cx).takes_back(window, cx)));
}

/// The grants' page says the command that takes each back whole, and its
/// Copy puts it on the clipboard as it stands.
#[gpui::test]
fn a_grant_s_revoke_command_is_copied_whole(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_, cx) = on_the_yard(&yard, cx);
    yard.answer(
        "SourceGrants",
        r#"{"result": [{"source": "google-mail", "crew": "yardmaster", "as": "ada",
            "calls": ["send"], "at": "2026-10-17T19:04:00Z", "by": "jo"}]}"#,
    );
    click_on(cx, "row grants");
    wait(cx, "the grant", |cx| drawn(cx, "grants group"));
    // One row in a window of every width, and nothing of it past its group.
    for (wide, high) in [(1280., 860.), (960., 640.), (624., 418.)] {
        cx.simulate_resize(gpui::size(px(wide), px(high)));
        cx.run_until_parked();
        let group = bounds_of(cx, "grants group");
        for part in ["holder", "given", "revoke"] {
            let at = bounds_of(cx, &format!("grants {part} google-mail send"));
            assert!(at.left() >= group.left() && at.right() <= group.right());
        }
    }
    click_on(cx, "grants copy google-mail send");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(
        copied.as_deref(),
        Some("yardr source revoke google-mail send --crew yardmaster --as ada")
    );
}

/// A yard that is lost for a moment takes no page of People & Access away:
/// what was typed in the Invite form stands through it and after, with the
/// keys, and the page is read again once the yard is back. A form goes with
/// its page all the same.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn a_moment_s_loss_takes_no_page_and_no_typed_invite(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("yard.sock");
    let file = dir.path().join("footplate/settings.json");
    Settings::default().write(&file).unwrap();
    let start = || {
        let yard = Yard::start_at(&socket);
        a_yard_of_jo(&yard);
        yard.answer("Teammates", r#"{"result": []}"#);
        yard.answer("InviteTeammate", r#"{"result": {"does": []}}"#);
        yard
    };
    let yard = start();
    let env = Env {
        socket: socket.clone(),
        ..Env::default()
    };
    let (view, cx) = watching_at(env, &file, cx);
    wait(cx, "the yardmaster's conversation", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    to_people(&view, cx);
    click_on(cx, "row teammates");
    cx.run_until_parked();
    cx.simulate_keystrokes("n");
    cx.run_until_parked();
    cx.run_until_parked();
    cx.simulate_keystrokes("e v e");
    let stands = |cx: &mut VisualTestContext, name: &str| {
        assert_eq!(people(&view, cx), Some(Selected::Teammates));
        assert!(drawn(cx, "teammates invite panel"));
        cx.update(|window, cx| {
            let v = view.read(cx);
            assert_eq!(v.invite_name.read(cx).value().as_ref(), name);
            assert!(v.invite_name.focus_handle(cx).is_focused(window));
        });
    };
    stands(cx, "eve");
    yard.stop();
    wait(cx, "that the yard reconnects", |cx| {
        view.read_with(cx, |v, _| v.reconnecting())
    });
    cx.run_until_parked();
    stands(cx, "eve");
    let yard = start();
    wait(cx, "the yard again", |cx| {
        view.read_with(cx, |v, _| v.down.is_none())
    });
    wait(cx, "the page read again", |_| {
        // Once with the yard's state, and once for the page.
        yard.asked("Teammates").len() == 2
    });
    cx.simulate_keystrokes("n");
    stands(cx, "even");
    view.update_in(cx, |v, window, cx| {
        v.open_entry(YardEntry::Grants, window, cx)
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let v = view.read(cx);
        assert!(v.invite.is_none());
        assert!(!v.invite_name.focus_handle(cx).is_focused(window));
    });
}

/// Where a teammate's cells stand under one another, their Remove… is beside
/// their name, and what the yard says of them has the row's width.
#[gpui::test]
fn a_teammate_s_status_has_the_row_s_width_in_a_small_window(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_, cx) = on_the_yard(&yard, cx);
    yard.answer(
        "Teammates",
        r#"{"result": [{"name": "hal", "email": "hal@example.net", "role": "member",
            "state": "invited", "says": "invited, no mail sent: they may have an account already"}]}"#,
    );
    click_on(cx, "row teammates");
    wait(cx, "the teammate", |cx| drawn(cx, "teammates remove hal"));
    for (wide, high, under) in [(1280., 860., false), (624., 418., true)] {
        cx.simulate_resize(gpui::size(px(wide), px(high)));
        cx.run_until_parked();
        let (group, state, remove) = (
            bounds_of(cx, "teammates group"),
            bounds_of(cx, "teammates state hal"),
            bounds_of(cx, "teammates remove hal"),
        );
        assert!(remove.right() <= group.right(), "{wide}");
        assert_eq!(state.right() > remove.left(), under, "{wide}");
        assert_eq!(state.top() >= remove.bottom(), under, "{wide}");
    }
}

/// Grants that could not be read are said to be unread, in the page's place
/// and with why: never that no agent may call a source, which the page says
/// only of a list the yard gave. It is read again by itself, and rows once
/// read stay while a later read fails.
#[gpui::test]
fn grants_that_could_not_be_read_are_not_none(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer_nothing("SourceGrants");
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let unread = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let why = v.model.as_ref().unwrap().grants_unread();
            why.map(str::to_string)
        })
    };
    // Said as the yard was first read, before the page asks again.
    assert!(unread(cx).is_some_and(|why| why.starts_with("the grants could not be read: ")));
    to_people(&view, cx);
    click_on(cx, "row grants");
    cx.run_until_parked();
    assert!(drawn(cx, "grants unread") && !drawn(cx, "grants empty"));

    let one = json!({"result": [{"source": "telegram", "group": "builders",
        "calls": ["read"], "at": "2026-10-12T10:15:00Z", "by": "jo"}]});
    yard.answer("SourceGrants", &one.to_string());
    cx.executor().advance_clock(session::RETRY + session::RETRY);
    wait(cx, "the grants read by themselves", |cx| {
        drawn(cx, "grants row telegram read")
    });
    assert!(!drawn(cx, "grants unread"));
    assert_eq!(unread(cx), None);

    yard.answer_nothing("SourceGrants");
    yard.emit(r#"{"seq": 21, "kind": "source_granted", "actor": "jo", "data": {}}"#);
    wait(cx, "the failed read", |cx| unread(cx).is_some());
    assert!(drawn(cx, "grants row telegram read") && !drawn(cx, "grants unread"));

    // A list the yard gave with nothing in it is what says that none is.
    yard.answer("SourceGrants", r#"{"result": []}"#);
    cx.executor().advance_clock(session::RETRY + session::RETRY);
    wait(cx, "the empty list", |cx| drawn(cx, "grants empty"));
    assert!(!drawn(cx, "grants unread"));
}
