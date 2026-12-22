//! Window tests of how a yard is reached: away, reconnecting, the switcher
//! and Settings' Yards.

use super::*;

/// Until the first try has ended nothing is known of the yard: the screen
/// says it is looked for and offers nothing, and neither says that no yard
/// was made nor asks for one.
#[gpui::test]
fn until_the_first_try_has_ended_the_yard_is_looked_for(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    view.update(cx, |v, cx| {
        v.away = Away::Trying;
        v.unreached.clear();
        cx.notify();
    });
    view.read_with(cx, |v, _| {
        assert_eq!(v.away_as(), yards::AwayAs::Looking);
        assert!(!v.sets_up_here());
    });
    assert!(drawn(cx, "away why") && !drawn(cx, "away lead"));
    for at in ["way here", "way add", "away try", "away details"] {
        assert!(!drawn(cx, at), "{at}");
    }
}

/// A yard that no longer lets this device in has one act first, which is
/// said on its screen alone: no row stands over it to say it again.
#[gpui::test]
fn the_screen_of_a_yard_away_says_its_act_once(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    assert!(!drawn(cx, "status row"));
    // What is asked for another yard stands over it, and its Cancel is Esc.
    add_way(cx, "far");
    assert!(drawn(cx, "yard address") && drawn(cx, "yard cancel"));
    click_on(cx, "yard cancel");
    assert_eq!(view.read_with(cx, |v, _| v.adding.clone()), None);
    assert!(!drawn(cx, "yard address") && drawn(cx, "way add"));
}

/// Where the window is too low for the away screen it scrolls, from its
/// first line, and its acts come in view.
#[gpui::test]
fn the_away_screen_scrolls_in_a_low_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    click_on(cx, "away details");
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    view.update(cx, |v, cx| {
        let set = Settings {
            text: settings::TEXT_MAX,
            ..v.settings.clone()
        };
        v.set(set, cx)
    });
    let (screen, title) = (bounds_of(cx, "away"), bounds_of(cx, "away why"));
    assert!(title.top() >= screen.top(), "{title:?} {screen:?}");
    // Its lines are broken inside the window, and none runs out of it.
    for at in ["away", "away column", "away lead"] {
        let right = bounds_of(cx, at).right();
        assert!(right <= px(WINDOW_MIN), "{at} ends at {right:?}");
    }
    let over = view.read_with(cx, |v, _| v.away_scroll.max_offset().y);
    assert!(over > px(0.), "the away screen does not scroll: {over:?}");
    view.update(cx, |v, cx| {
        v.away_scroll.scroll_to_bottom();
        cx.notify();
    });
    let add = bounds_of(cx, "way add");
    assert!(add.bottom() <= screen.bottom(), "{add:?} {screen:?}");
}

/// The question before stopping hangs under the Yard view's Stop, wherever
/// Stop Yard was asked from: the view stays as it is, Return answers
/// nothing, and a press outside leaves the yard running.
#[cfg(unix)]
#[gpui::test]
fn the_question_before_stopping_hangs_from_stop(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(true, false));
    standin::answers(&program, "down", 1, &standin::down_confirm());
    view.update(cx, |v, _| v.means = means);
    view.update(cx, |v, cx| v.refresh_switch(cx));
    wait(cx, "the running yard read", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.switch_status.is_some())
    });
    assert!(!view.read_with(cx, |v, _| v.agents_shown()));

    // From the settings, as the menu's Stop Yard may be.
    click_on(cx, "settings");
    view.update(cx, |v, cx| v.stop_yard(cx));
    wait(cx, "the question", |cx| {
        settled(&view, cx) && drawn(cx, "stop question")
    });
    assert!(view.read_with(cx, |v, _| v.agents_shown() && !v.settings_open));
    let (stop, asked) = (bounds_of(cx, "switch stop"), bounds_of(cx, "stop question"));
    assert!(asked.top() >= stop.bottom(), "{asked:?} {stop:?}");
    assert!(drawn(cx, "agents content") && drawn(cx, "stop agents"));

    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("space");
    assert!(view.read_with(cx, |v, _| v.switch_question.is_some()));
    let downs = |program: &std::path::Path| {
        (standin::calls(program).iter())
            .filter(|call| call.starts_with("[down]"))
            .count()
    };
    assert_eq!(downs(&program), 1);

    // A press outside is "Leave Running".
    let outside = gpui::point(asked.right() + px(40.), asked.bottom() + px(40.));
    cx.simulate_click(outside, gpui::Modifiers::default());
    assert!(view.read_with(cx, |v, _| v.switch_question.is_none()));
    assert!(view.read_with(cx, |v, _| v.agents_shown()));
    assert_eq!(downs(&program), 1);
}

/// The oldest notice that is not read carries the one button that `x` is:
/// pressed, it marks that notice, and the next one has it.
#[gpui::test]
fn the_oldest_unread_notice_is_marked_read_by_its_button(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = opened_on_the_yard_row(&yard, 3, cx);
    let unread = |view: &Entity<Footplate>, cx: &mut VisualTestContext| -> Vec<u64> {
        view.read_with(cx, |v, _| {
            let notices = v.model.as_ref().unwrap().notices();
            let mut left: Vec<u64> = notices.iter().filter(|n| !n.read).map(|n| n.seq).collect();
            left.sort_unstable();
            left
        })
    };
    let first = unread(&view, cx);
    assert_eq!(first.len(), 3);
    assert!(drawn(cx, &format!("notice read {}", first[0])));
    assert!(!drawn(cx, &format!("notice read {}", first[1])));
    click_on(cx, &format!("notice read {}", first[0]));
    wait(cx, "the oldest read", |cx| unread(&view, cx) == first[1..]);
    assert_eq!(
        yard.asked("AckUserNotifications"),
        [json!({"name": "jo", "through": first[0]})]
    );
    assert!(!drawn(cx, &format!("notice read {}", first[0])));
    assert!(drawn(cx, &format!("notice read {}", first[1])));
}

/// The head of the notices says how many are unread where it has the room for
/// the words, and at the window's floor leaves it to the list's row: a cut
/// number says nothing.
#[gpui::test]
fn the_notices_head_counts_only_where_the_words_fit(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_view, cx) = opened_on_the_yard_row(&yard, 3, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    assert!(drawn(cx, "yard quiet") && drawn(cx, "mark all read"));
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    assert!(!drawn(cx, "yard quiet"));
    assert!(drawn(cx, "mark all read"));
}

/// What waits in the open yard is said on its row of the settings once
/// something does.
#[gpui::test]
fn a_yard_s_row_says_what_waits_where_something_does(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserNotifications", &notices_many(2));
    let (_view, cx) = opened_kept(&yard, &file, cx);
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    assert!(drawn(cx, "yard count this machine"));
}

/// A row of the switcher is a comfortable target, on one line or two, and
/// the check stands on the open yard's row alone in the same columns.
#[gpui::test]
fn the_switcher_s_rows_are_high_enough_to_press(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (_view, cx) = opened_kept(&yard, &file, cx);
    click_on(cx, "yard chip");
    let row = bounds_of(cx, "switch this machine");
    assert!(row.size.height >= px(44.), "{row:?}");
    assert_eq!(bounds_of(cx, "switcher").size.width, px(320.));
}

/// A yard whose processes run with nothing at its socket does not answer: no
/// start is underway that a wait would end, and it is not stopped. The screen
/// says that in its title, and Start, which repairs it, is its first act.
#[cfg(unix)]
#[gpui::test]
fn a_half_started_yard_does_not_answer_and_offers_start(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(true, false));
    view.update(cx, |v, _| v.means = means);
    view.update(cx, |v, cx| v.refresh_switch(cx));
    wait(cx, "the half started yard read", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.switch_status.is_some())
    });
    view.read_with(cx, |v, _| {
        assert_eq!(v.away_as(), yards::AwayAs::Silent);
        // The telling stands as it was sent.
        let why = v.down.clone().unwrap();
        assert_eq!(v.away_lead(&why), Some(why));
    });
    assert!(drawn(cx, "switch start") && !drawn(cx, "way here"));
}

/// At the window's floor the words of a yard in the settings and what acts
/// on it do not stand over each other: the buttons take a line of their own.
#[gpui::test]
fn a_yard_s_words_and_its_buttons_stand_apart_at_the_floor(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let far = Yard::start_tcp();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    view.update(cx, |v, cx| {
        let mut set = v.settings.clone();
        set.yards.push(settings::Yard {
            edge_yard: "alice/barn".to_string(),
            ..settings::Yard::hosted("south", far.address(), "t", "s")
        });
        v.set(set, cx);
    });
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    let row = bounds_of(cx, "yard row south");
    let reach = bounds_of(cx, "yard reach south");
    for at in ["yard open south", "yard pair this south", "yard menu south"] {
        let act = bounds_of(cx, at);
        assert!(
            act.left() >= reach.right() || act.top() >= reach.bottom(),
            "{at} stands on the words: {act:?} {reach:?}"
        );
        assert!(act.right() <= row.right(), "{at}: {act:?} {row:?}");
    }
}

/// A yard at an address reads as paired only where this device has a token of
/// it: signed in to and never paired, as after a code that ran out, its rows
/// say "not paired" beside the button that pairs it.
#[gpui::test]
fn a_yard_with_no_token_of_this_device_reads_as_not_paired(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let far = Yard::start_tcp();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    view.update(cx, |v, cx| {
        let mut set = v.settings.clone();
        let (token, session) = ("yard-south.token", "yard-south.session");
        set.yards.push(settings::Yard::hosted(
            "south",
            far.address(),
            token,
            session,
        ));
        v.set(set, cx);
    });
    let says = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("secondary-,");
        click_on(cx, "settings section yards");
        assert!(drawn(cx, "yard reach south"));
        let row = crate::window::ui::key_tip_given("yard reach south").unwrap();
        cx.simulate_keystrokes("secondary-,");
        click_on(cx, "yard chip");
        let listed = measured_text("switch kind south").0;
        cx.simulate_keystrokes("escape");
        (row, listed)
    };
    // What pairing it is called, in its row's menu and in the list of yards.
    let pairs = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let south = v.settings.yard("south").unwrap();
            let label = v.pair_label(south);
            let entries = crate::window::yards::yard_card_entries(south, label);
            assert_eq!(entries[0].selector, "yard again south");
            assert_eq!(entries[0].label, label);
            label
        })
    };
    let (row, listed) = says(cx);
    assert!(row.starts_with("Not paired \u{b7} "), "{row}");
    assert_eq!(listed, "Not paired \u{b7}");
    assert_eq!(pairs(cx), "Pair Device\u{2026}");
    let token = dir.path().join("footplate/yard-south.token");
    yard::keep_token(&token, crate::fake::TOKEN).unwrap();
    let (row, listed) = says(cx);
    assert!(row.starts_with("Paired \u{b7} "), "{row}");
    assert_eq!(listed, "Paired \u{b7}");
    assert_eq!(pairs(cx), "Pair Again\u{2026}");
}

/// A yard this person is a member of has its pairing as a button on its row,
/// and that goes by the name it has everywhere else: again, and so shorter,
/// only where this device has a token of it.
#[gpui::test]
fn a_member_s_pairing_button_goes_by_the_one_name(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let far = Yard::start_tcp();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    let (token, session) = ("yard-south.token", "yard-south.session");
    view.update(cx, |v, cx| {
        let mut set = v.settings.clone();
        set.yards.push(settings::Yard {
            edge_yard: "alice/barn".to_string(),
            ..settings::Yard::hosted("south", far.address(), token, session)
        });
        v.set(set, cx);
    });
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    let called = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let label = view.read_with(cx, |v, _| v.pair_label(v.settings.yard("south").unwrap()));
        (label, bounds_now(cx, "yard pair this south").size.width)
    };
    let (label, device) = called(cx);
    assert_eq!(label, "Pair Device\u{2026}");
    yard::keep_token(
        &dir.path().join("footplate").join(token),
        crate::fake::TOKEN,
    )
    .unwrap();
    let (label, again) = called(cx);
    assert_eq!(label, "Pair Again\u{2026}");
    assert!(again < device, "{again:?} {device:?}");
}

/// A Start that yardr refuses, on a yard this run has not read: its words
/// stand on the yard's screen with Start beside them, whether yardr said so
/// itself, could not be run or answered nothing that can be read. They are
/// not kept for a toast over the yard once it runs.
#[cfg(unix)]
#[gpui::test]
fn a_start_that_yardr_refuses_is_said_on_the_stopped_yard_s_screen(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(false, false));
    let refused = "the yard's port 7171 is taken by another program";
    standin::answers(&program, "up.1", 1, &json!({ "error": refused }));
    standin::answers(&program, "up.2", 3, &json!("no object"));
    view.update(cx, |v, _| v.means = means);
    view.update(cx, |v, cx| v.refresh_switch(cx));
    wait(cx, "the stopped yard read", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.switch_status.is_some())
    });
    assert!(drawn(cx, "switch start") && !drawn(cx, "switch state"));

    for (n, words) in [
        (1, refused),
        (2, "yardr up answered what footplate cannot read"),
    ] {
        click_on(cx, "switch start");
        wait(cx, "the refused start said", |cx| {
            let ups = standin::calls(&program);
            settled(&view, cx) && ups.iter().filter(|call| call.starts_with("[up]")).count() == n
        });
        view.read_with(cx, |v, _| {
            let said = v.switch_troubles.join("\n");
            assert!(said.starts_with(words), "{said}");
            assert!(v.late.is_none(), "{:?}", v.late);
        });
        let (said, start) = (bounds_of(cx, "switch state"), bounds_of(cx, "switch start"));
        assert!(said.bottom() <= start.top(), "{said:?} {start:?}");
    }

    let yard = Yard::start_at(&dir.path().join("yard.sock"));
    a_yard_of_jo(&yard);
    wait(cx, "the yard running", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.down.is_none() && v.model.is_some())
    });
    assert_eq!(notice(&view, cx), "");
}

/// The same on a yard this run has read, which is reconnecting: its panes
/// stay, so what the start could not start is said over them, whether yardr
/// refused or left a part not running, and whether Start asked for it or the
/// switch of Start at Login, which starts a stopped yard too. Another start,
/// and the yard once it answers, take that down.
#[cfg(unix)]
#[gpui::test]
fn a_start_that_fails_while_reconnecting_is_said_over_the_window(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("yard.sock");
    let yard = Yard::start_at(&at);
    a_yard_of_jo(&yard);
    let env = Env {
        socket: at.clone(),
        ..Env::default()
    };
    let (view, cx) = opened_at(env, &dir.path().join("footplate/settings.json"), cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(false, false));
    standin::answers(&program, "up.1", 1, &json!({"error": "the port is taken"}));
    standin::answers(
        &program,
        "up.2",
        0,
        &json!({"up": false,
            "parts": [{"part": "herdr", "running": false,
                       "error": "herdr's server does not run", "do": "install herdr"}]}),
    );
    standin::answers(
        &program,
        "up.3",
        0,
        &json!({"up": false, "login": [],
            "parts": [{"part": "daemon", "running": false, "error": "the daemon ended"}]}),
    );
    view.update(cx, |v, _| v.means = means);
    wait(cx, "that nothing reads the switch", |cx| settled(&view, cx));
    view.update(cx, |v, cx| v.refresh_switch(cx));
    yard.stop();
    wait(cx, "the stopped yard away", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.stopped_while_reconnecting())
    });

    for (n, words) in [
        (1, "the port is taken"),
        (2, "herdr: herdr's server does not run install herdr"),
    ] {
        click_on(cx, "switch start");
        wait(cx, "the failed start said", |cx| {
            let ups = standin::calls(&program);
            settled(&view, cx) && ups.iter().filter(|call| call.starts_with("[up]")).count() == n
        });
        assert_eq!(notice(&view, cx), words);
        assert!(drawn(cx, "toast words") && drawn(cx, "switch start"));
    }
    view.update(cx, |v, cx| v.set_login(true, cx));
    wait(cx, "the start at login said", |cx| {
        settled(&view, cx) && notice(&view, cx) == "daemon: the daemon ended"
    });

    let yard = Yard::start_at(&at);
    a_yard_of_jo(&yard);
    wait(cx, "the yard running", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.down.is_none())
    });
    assert_eq!(notice(&view, cx), "");
}

/// Start at Login that was refused a service and left the yard not running says
/// both, or that yardr did not say why it does not run. Once the yard runs,
/// only what the service was refused is said still, until it is tried again.
#[cfg(unix)]
#[gpui::test]
fn what_start_at_login_was_refused_outlives_what_did_not_start(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("yard.sock");
    let yard = Yard::start_at(&at);
    a_yard_of_jo(&yard);
    let env = Env {
        socket: at.clone(),
        ..Env::default()
    };
    let (view, cx) = opened_at(env, &dir.path().join("footplate/settings.json"), cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(false, false));
    let refused =
        json!([{"part": "daemon", "error": "launchd refused the file", "do": "look at it"}]);
    let up = |login: &Value, parts: Value| json!({"up": false, "login": login, "parts": parts});
    standin::answers(&program, "up.1", 0, &up(&json!([]), json!([])));
    let ended = json!([{"part": "daemon", "running": false, "error": "the daemon ended"}]);
    standin::answers(&program, "up.2", 0, &up(&refused, ended));
    view.update(cx, |v, _| v.means = means);
    wait(cx, "that nothing reads the switch", |cx| settled(&view, cx));
    view.update(cx, |v, cx| v.refresh_switch(cx));
    yard.stop();
    wait(cx, "the stopped yard away", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.stopped_while_reconnecting())
    });
    let service = "daemon: NOT launchd refused the file look at it";
    for words in [
        "The yard did not start, and yardr did not say why.".to_string(),
        format!("{service}\ndaemon: the daemon ended"),
    ] {
        view.update(cx, |v, cx| v.set_login(true, cx));
        wait(cx, "the start at login said", |cx| {
            settled(&view, cx) && notice(&view, cx) == words
        });
    }

    let yard = Yard::start_at(&at);
    a_yard_of_jo(&yard);
    wait(cx, "the yard running", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.down.is_none())
    });
    assert_eq!(notice(&view, cx), service);
    assert!(view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.fault));

    let installed = json!({"up": true, "login": [{"part": "daemon"}], "parts": []});
    standin::answers(&program, "up.3", 0, &installed);
    view.update(cx, |v, cx| v.set_login(true, cx));
    wait(cx, "the service installed", |cx| settled(&view, cx));
    assert_eq!(notice(&view, cx), "");
}

/// Esc while a yard is given another name gives that up, as the form's
/// Cancel does: the name stays, nothing typed waits for the next time, and
/// the settings stay for the next Esc. A list over them shuts before it.
#[gpui::test]
fn esc_gives_up_a_yard_s_new_name_before_the_settings(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    let rename = |cx: &mut VisualTestContext| {
        click_on(cx, "yard menu this machine");
        click_on(cx, "yard rename this machine");
        cx.simulate_input(" shed");
        view.read_with(cx, |v, cx| v.yard_name.read(cx).value().to_string())
    };
    let typed = rename(cx);
    assert!(typed.contains("shed"), "{typed}");
    assert!(drawn(cx, "yard rename for"));

    // The switcher's list stands over the form, and goes first.
    click_on(cx, "yard chip");
    assert!(switching(&view, cx).is_some());
    cx.simulate_keystrokes("escape");
    assert_eq!(switching(&view, cx), None);
    assert!(settings_open(&view, cx) && drawn(cx, "yard rename for"));

    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "yard rename for"));
    assert!(settings_open(&view, cx));
    assert_eq!(view.read_with(cx, |v, _| v.adding.clone()), None);
    assert_eq!(open_yard(&view, cx), settings::HERE);
    // Asked for again it starts from the name the yard has.
    assert_eq!(rename(cx), typed);

    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("escape");
    assert!(!settings_open(&view, cx));
}
