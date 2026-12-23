//! Window tests of the crew list, a conversation, its composer and drawer.

use super::*;

/// The yardmaster's mail 12, and jo's own 14 after it.
fn two_letters(yard: &Yard) {
    a_yard_of_jo(yard);
    yard.answer(
        "Conversation",
        &json!({"result": [
            {"seq": 12, "at": "2026-10-13T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "Shall I land it now?", "read": true},
            {"seq": 14, "at": "2026-10-13T09:33:00Z", "from": "jo", "to": "yardmaster", "text": "Land it.", "read": true},
        ]})
        .to_string(),
    );
}

/// The window `wide` pixels wide, its next frame drawn.
fn wide(cx: &mut VisualTestContext, wide: f32) {
    cx.simulate_resize(gpui::size(px(wide), px(800.)));
    cx.run_until_parked();
}

/// A letter's acts stand beside its words where the pane has the room, the
/// person's own beside the bubble, and in the row under them where it has
/// not. They cover no words and move none in either place.
#[gpui::test]
fn a_letter_s_acts_stand_beside_it_or_in_the_row_under_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    two_letters(&yard);
    let (_, cx) = opened(&yard, &["Shall I land it now?", "Land it."], cx);
    // One's own bubble leaves room beside it where another's words do not.
    for (size, acts) in [
        (1280., [(12, true), (14, true)]),
        (960., [(12, false), (14, true)]),
        (700., [(12, false), (14, false)]),
    ] {
        wide(cx, size);
        for (seq, beside) in acts {
            let [text, copy] = [format!("text {seq}"), format!("copy {seq}")];
            hover_on(cx, "conversation top");
            assert!(!drawn(cx, &copy), "{copy} with the pointer away");
            let rest = (bounds_of(cx, &text), bounds_of(cx, "composer"));
            hover_on(cx, &text);
            let (words, at) = (bounds_of(cx, &text), bounds_of(cx, &copy));
            assert_eq!((words, bounds_of(cx, "composer")), rest, "{seq} at {size}");
            assert!(!words.intersects(&at), "{at:?} on {words:?} at {size}");
            assert_eq!(at.top() < words.bottom(), beside, "{seq} at {size}");
        }
        // Another's take a thumb; one's own has none to give.
        hover_on(cx, "text 12");
        assert!(drawn(cx, "react 12 👍"));
        hover_on(cx, "text 14");
        assert!(!drawn(cx, "react 14 👍"));
    }
}

/// A right press on a letter opens what can be done with it at the pointer:
/// its copy and the thumbs, and first of all the words selected in it, which
/// stay selected.
#[gpui::test]
fn a_right_press_on_a_letter_opens_its_menu(cx: &mut TestAppContext) {
    let yard = Yard::start();
    two_letters(&yard);
    yard.answer("React", "{}");
    let (view, cx) = opened(&yard, &["Shall I land it now?", "Land it."], cx);
    right_click_on(cx, "text 12");
    assert!(drawn(cx, "menu at letter 12"));
    assert!(!drawn(cx, "letter 12 menu words"));
    click_on(cx, "letter 12 menu copy");
    assert_eq!(clipboard(cx).as_deref(), Some("Shall I land it now?"));
    assert!(!drawn(cx, "menu at letter 12"));

    let said = "Shall I land it now?";
    let (from, to) = (place(cx, 12, said, 0, 1.), place(cx, 12, said, 7, -1.));
    drag(cx, from, to);
    assert_eq!(selected(&view, cx).as_deref(), Some("Shall I"));
    right_click_on(cx, "text 12");
    assert_eq!(selected(&view, cx).as_deref(), Some("Shall I"));
    click_on(cx, "letter 12 menu words");
    assert_eq!(clipboard(cx).as_deref(), Some("Shall I"));

    // The words selected in one letter are none of another's.
    right_click_on(cx, "text 14");
    assert!(drawn(cx, "letter 14 menu copy"));
    assert!(!drawn(cx, "letter 14 menu words"));
    assert!(!drawn(cx, "letter 14 menu up"));
    cx.simulate_keystrokes("escape");

    right_click_on(cx, "text 12");
    click_on(cx, "letter 12 menu up");
    wait(cx, "the reaction put", |_| {
        yard.asked("React") == [json!({"seq": 12, "emoji": "👍", "actor": "jo"})]
    });
}

/// A row says in words only what its mark does not: one that idles is one
/// line, its state under the pointer.
#[gpui::test]
fn a_row_is_one_line_where_its_mark_says_all(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (_, cx) = opened(&yard, &["Shall I land it?"], cx);
    assert!(drawn(cx, "row dot yardmaster"));
    assert!(!drawn(cx, "row says yardmaster"));
    assert!(drawn(cx, "row says assembly"));
    let tall = |cx: &mut VisualTestContext, row: &str| bounds_of(cx, row).size.height;
    assert!(tall(cx, "row yardmaster") < tall(cx, "row assembly"));
    let tip = ui::key_tip_given("row yardmaster").unwrap();
    assert!(tip.contains("Idle"), "{tip}");
}

/// Mail to a member that does not run waits for one command, which stands
/// under it with its Copy.
#[gpui::test]
fn mail_that_waits_for_a_command_carries_it_with_its_copy(cx: &mut TestAppContext) {
    let yard = Yard::start();
    two_letters(&yard);
    yard.answer(
        "Crew",
        r#"{"result": [{"name": "yardmaster", "enabled": true, "state": "stopped"}]}"#,
    );
    yard.answer(
        "Conversation",
        &json!({"result": [
            {"seq": 14, "at": "2026-10-13T09:33:00Z", "from": "jo", "to": "yardmaster", "text": "Land it.", "read": false},
        ]})
        .to_string(),
    );
    let (_, cx) = opened(&yard, &["Land it."], cx);
    assert!(drawn(cx, "standing 14"));
    click_on(cx, "standing 14 command copy");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("yardr crew start yardmaster")
    );
}

/// A conversation with nothing in it says whom the line writes to, and a
/// yard with nobody in it says so in the list.
#[gpui::test]
fn an_empty_conversation_and_a_yard_with_nobody_say_so(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Conversation", r#"{"result": []}"#);
    let (_, cx) = opened(&yard, &[], cx);
    wait(cx, "the empty conversation", |cx| drawn(cx, "talk empty"));
    assert!(drawn(cx, "composer"));
    assert!(!drawn(cx, "chat nobody"));

    let alone = Yard::start();
    a_yard_of_jo(&alone);
    alone.answer("Crew", r#"{"result": []}"#);
    alone.answer("Peers", r#"{"result": []}"#);
    alone.answer("Conversation", r#"{"result": []}"#);
    let (_, cx) = opened(&alone, &[], &mut cx.cx);
    wait(cx, "the list with nobody", |cx| drawn(cx, "chat nobody"));
    assert!(!drawn(cx, "group This yard's crew"));
    assert!(drawn(cx, "row yard"));
}

/// At the least window the head keeps its name, its state and both of its
/// controls whole.
#[gpui::test]
fn the_head_s_controls_are_whole_at_the_floor(cx: &mut TestAppContext) {
    let yard = Yard::start();
    two_letters(&yard);
    let (_, cx) = opened(&yard, &["Shall I land it now?", "Land it."], cx);
    wide(cx, WINDOW_MIN);
    for at in ["talk context yardmaster", "talk screen yardmaster"] {
        let at = bounds_of(cx, at);
        assert!(at.right() <= px(WINDOW_MIN), "{at:?}");
        assert!(at.size.width >= px(metrics::CONTROL_H - 1.), "{at:?}");
    }
}

/// Mail a link does not carry is said over the conversation as the fault it
/// is, with the command that allows it to copy.
#[gpui::test]
fn a_link_that_carries_no_mail_is_said_with_its_command(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer(
        "Peers",
        r#"{"result": [{"name": "north", "send": [], "receive": ["mail"],
            "said": {"roster": [{"name": "clerk", "kind": "crew", "role": "Keeps the books", "mail": true}], "at": "2026-10-08T09:30:00Z"}}]}"#,
    );
    let (_, cx) = opened(&yard, &["Shall I land it?"], cx);
    assert!(!drawn(cx, "talk held"));
    click_on(cx, "row clerk@north");
    wait(cx, "what holds the mail", |cx| drawn(cx, "talk held"));
    click_on(cx, "talk held command copy");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("yardr peer allow north --send mail")
    );
}

/// What a page's row says of a web view behind a login stands whole in the
/// least window, with the way to mend it under it.
#[gpui::test]
fn a_web_view_s_login_is_said_whole_at_the_floor(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let page = "ab".repeat(32);
    yard.answer(
        "Conversation",
        &json!({"result": [
            {"seq": 12, "at": "2026-10-08T09:30:00Z", "from": "yardmaster", "to": "jo",
             "text": "Like this?", "read": false,
             "files": [{"hash": page, "type": "text/html", "bytes": 42000}]}
        ]})
        .to_string(),
    );
    let (view, cx) = opened(&yard, &["Like this?"], cx);
    set_view(&view, cx, &view_refused());
    wait(cx, "the web view refused", |cx| {
        view_answered(&view, cx) == Some(Reach::Refused)
    });
    wide(cx, WINDOW_MIN);
    let column = bounds_of(cx, "composer");
    for at in ["refused", "address"] {
        let at = bounds_of(cx, &format!("page {at} {page}"));
        assert!(at.right() <= column.right() + px(1.), "{at:?} {column:?}");
    }
}

/// A refused attachment is said by the composer alone while the composer is
/// seen, and by a notice while a sheet stands over it.
#[gpui::test]
fn a_refused_attachment_is_told_under_a_sheet_as_well(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let refuse = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            let yard = v.yard.clone();
            let unsent = super::rail::Unsent {
                text: "And this.".to_string(),
                files: Vec::new(),
                at: Some(1),
                why: "too large".to_string(),
            };
            v.unsent(&yard, "yardmaster", "yardmaster", unsent, cx)
        })
    };
    refuse(cx);
    assert_eq!(notice(&view, cx), "");
    view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
    refuse(cx);
    assert_eq!(notice(&view, cx), "not sent to yardmaster: too large");
}

/// A session's state stands on the composer's line where there is room, and
/// over it in a narrow column, where it would take the line's words.
#[gpui::test]
fn a_voice_session_s_state_leaves_a_narrow_line_its_words(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    Settings {
        voice: true,
        ..Settings::default()
    }
    .write(&file)
    .unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    cx.update(bind_keys);
    let (view, cx) = opened_kept(&yard, &file, cx);
    let voicing = Voicing::new();
    voicing.stand_in(&view, cx);
    let _live = talk_to(&view, &voicing, cx);
    wait_voice(&view, cx, "listening");
    for (size, over) in [(1280., false), (WINDOW_MIN, true)] {
        wide(cx, size);
        let (words, stop) = (bounds_of(cx, "voice words"), bounds_of(cx, "stop button"));
        assert_eq!(words.bottom() <= stop.top(), over, "{words:?} {stop:?}");
        assert!(words.right() <= stop.left() || over);
    }
}
