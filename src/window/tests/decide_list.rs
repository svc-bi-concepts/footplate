//! Window tests of Decide's column, its history and its parked beads.

use super::*;

use crate::window::decide::{self, segment_lines};
use gpui::MouseButton;

/// The window on Decide, tall enough for the column whole, once `row` is
/// drawn in it.
fn on_decide<'a>(
    yard: &Yard,
    row: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    wait(cx, "the column", |cx| drawn(cx, row));
    (view, cx)
}

/// Whether the line has the keys.
fn in_line(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> bool {
    view.update_in(cx, |v, window, cx| {
        v.line.focus_handle(cx).is_focused(window)
    })
}

/// The column moves for the card the keys open, and by no more than brings
/// its row in view, the first with its group's head. A press on a row that
/// is in view and what the yard says leave the column where it stands.
#[gpui::test]
fn the_column_follows_the_card_the_keys_open(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
    yard.answer("Waiting", &triage_board());
    // Each reads, so that no fault stands over the rows.
    let board: Value = serde_json::from_str(&triage_board()).unwrap();
    for row in board["result"].as_array().unwrap() {
        let bead = row["bead"].as_str().unwrap();
        let read = json!({"result": {"id": bead, "stage": "triage", "title": "Issue"}});
        yard.answer_for("Bead", "bead", bead, &read.to_string());
    }
    let (view, cx) = on_decide(&yard, "decide parked", cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    cx.run_until_parked();
    let offset = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.read_with(cx, |v, _| v.rows.offset().y)
    };
    let opened = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            let cards = model.decide_cards();
            let at = model.open_card(&cards).unwrap();
            (at, cards[at].bead.clone())
        })
    };
    let within = |cx: &mut VisualTestContext, bead: &str| {
        cx.run_until_parked();
        let (list, row) = (
            bounds_of(cx, "rows"),
            bounds_of(cx, &format!("decide row {bead}")),
        );
        list.top() <= row.top() && row.bottom() <= list.bottom()
    };
    // Nothing waits, so no card is open until a key opens the first.
    cx.simulate_keystrokes("down");
    assert_eq!((opened(cx).0, offset(cx)), (0, px(0.)));
    for n in 1..=12 {
        cx.simulate_keystrokes("down");
        let (at, bead) = opened(cx);
        assert_eq!(at, n);
        assert!(within(cx, &bead), "{bead} is out of view");
    }
    let stands = offset(cx);
    assert!(stands < px(0.));

    // A press on the row before it, which is in view, moves nothing.
    let before = view.read_with(cx, |v, _| {
        v.model.as_ref().unwrap().decide_cards()[11].bead.clone()
    });
    assert!(within(cx, &before));
    click_on(cx, &format!("decide row {before}"));
    assert_eq!((opened(cx).0, offset(cx)), (11, stands));
    // Nor does the yard, wherever the reader has scrolled to.
    view.update(cx, |v, cx| {
        v.rows.set_offset(gpui::Point::default());
        cx.notify();
    });
    let read = yard.asked("Waiting").len();
    yard.emit(
        r#"{"seq": 40, "kind": "advanced", "actor": "yard", "bead": "yardr-t001", "at": "2026-12-01T10:00:00Z", "data": {}}"#,
    );
    wait(cx, "the queue read again", |_| {
        yard.asked("Waiting").len() > read
    });
    assert_eq!((opened(cx).0, offset(cx)), (11, px(0.)));

    for n in (0..=10).rev() {
        cx.simulate_keystrokes("up");
        let (at, bead) = opened(cx);
        assert_eq!(at, n);
        assert!(within(cx, &bead), "{bead} is out of view");
    }
    assert_eq!(offset(cx), px(0.));
}

/// Whether the row `id` stands whole in the list.
fn in_list(cx: &mut VisualTestContext, id: &str) -> bool {
    cx.run_until_parked();
    let (list, row) = (bounds_of(cx, "rows"), bounds_of(cx, id));
    list.top() <= row.top() && row.bottom() <= list.bottom()
}

/// The keys go on through the unfolded history, and the column follows them
/// there too. A press on a row of it leaves the column where it stands.
#[gpui::test]
fn the_column_follows_the_history_too(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    let rows: Vec<_> = (1..=12)
        .map(|n| {
            json!({"bead": format!("bead-d{n}"), "bead_title": "Old business", "ask": n,
                   "question": format!("Shall it be number {n}?"), "asker": "yardmaster",
                   "state": "answered", "option": 1, "option_label": "Yes",
                   "since": "2026-10-09T10:00:00Z"})
        })
        .collect();
    queue["result"]["decided"] = json!(rows);
    yard.answer("UserAsks", &queue.to_string());
    let (view, cx) = on_decide(&yard, "decided toggle", cx);
    view.update(cx, |v, cx| {
        v.toggle_decided(cx);
        v.rows.set_offset(gpui::Point::default());
    });
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    cx.run_until_parked();
    let mut seen = 0;
    for _ in 0..20 {
        cx.simulate_keystrokes("tab");
        let Some(Selected::Decided(bead, ask)) = open_row(&view, cx) else {
            continue;
        };
        assert!(
            in_list(cx, &format!("decided head {bead} {ask}")),
            "{bead} is out of view"
        );
        seen += 1;
        if seen == 12 {
            break;
        }
    }
    assert_eq!(seen, 12);
    let offset = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.read_with(cx, |v, _| v.rows.offset().y)
    };
    let stands = offset(cx);
    assert!(stands < px(0.));
    assert!(in_list(cx, "decided head bead-d11 11"));
    click_on(cx, "decided head bead-d11 11");
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decided("bead-d11".into(), 11))
    );
    assert_eq!(offset(cx), stands);
}

/// A card opened from another place, as by a link in the mail or a step of
/// the Yard view's Providers, has its row in view in the column.
#[gpui::test]
fn a_card_opened_from_elsewhere_has_its_row_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let open: Vec<_> = (1..=12)
        .map(|n| {
            json!({"bead": format!("bead-{n:02}"), "bead_title": "Move the links", "ask": n,
                   "question": format!("Shall it be number {n}?"), "asker": "yardmaster",
                   "since": format!("2026-10-10T10:{n:02}:00Z")})
        })
        .collect();
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": open, "decided": []}}).to_string(),
    );
    let (view, cx) = on_decide(&yard, "decide row bead-01 1", cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    cx.run_until_parked();
    // The card that stands last in the column.
    let last = view.read_with(cx, |v, _| {
        let cards = v.model.as_ref().unwrap().decide_cards();
        cards.last().cloned().unwrap()
    });
    let (bead, ask, row) = (
        last.bead.clone(),
        last.ask.unwrap(),
        format!("decide row {}", decide::card_key(&last)),
    );
    for from_mail in [true, false] {
        view.update_in(cx, |v, window, cx| {
            v.rows.set_offset(gpui::Point::default());
            v.set_mode(Mode::Decisions, window, cx);
            v.step_decide(-20, cx);
        });
        cx.run_until_parked();
        assert!(!in_list(cx, &row));
        view.update_in(cx, |v, window, cx| match from_mail {
            true => v.open_reference(
                select::RefTarget::Ask {
                    bead: bead.clone(),
                    ask,
                    open: true,
                },
                window,
                cx,
            ),
            false => v.open_card(bead.clone(), ask, cx),
        });
        assert!(in_list(cx, &row), "from mail: {from_mail}");
    }
}

/// Add a Note does what `i` does: each draws the note's line in its place
/// and types in it, and the line goes with nothing typed as another card
/// opens.
#[gpui::test]
fn add_a_note_does_what_i_does(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = on_decide(&yard, "decide row bead-p", cx);
    for by_key in [true, false] {
        open_band(&view, cx, "bead-q");
        open_band(&view, cx, "bead-p");
        wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-p"));
        wait(cx, "the control", |cx| drawn(cx, "parked note"));
        assert!(!drawn(cx, "waiting note bead-p"));
        match by_key {
            true => cx.simulate_keystrokes("i"),
            false => click_on(cx, "parked note"),
        }
        cx.run_until_parked();
        assert!(drawn(cx, "waiting note bead-p"), "by key: {by_key}");
        assert!(!drawn(cx, "parked note"));
        assert!(in_line(&view, cx), "by key: {by_key}");
        cx.simulate_keystrokes("escape");
    }
}

/// The note's line is drawn as soon as the picked move needs one, whatever
/// picked it, and goes as another is picked. A click into it keeps the keys
/// there.
#[gpui::test]
fn a_picked_move_that_needs_a_note_draws_its_line(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = on_decide(&yard, "decide row bead-p", cx);
    open_band(&view, cx, "bead-p");
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-p"));
    cx.simulate_keystrokes("2");
    cx.run_until_parked();
    assert!(drawn(cx, "waiting note bead-p"));
    assert!(!in_line(&view, cx));
    cx.simulate_keystrokes("1");
    cx.run_until_parked();
    assert!(!drawn(cx, "waiting note bead-p"));
    cx.simulate_keystrokes("2");
    cx.run_until_parked();
    click_on(cx, "waiting note bead-p");
    cx.run_until_parked();
    assert!(in_line(&view, cx));
    cx.simulate_input("page 2 fails");
    assert_eq!(typed(&view, cx), "page 2 fails");
}

/// A right press on a row opens that card's menu at the pointer, and leaves
/// the card that stands open where it is.
#[gpui::test]
fn a_right_press_on_a_row_opens_its_card_s_menu(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = on_decide(&yard, "decide row bead-p", cx);
    let open = open_row(&view, cx);
    let cards = view.read_with(cx, |v, _| v.model.as_ref().unwrap().decide_cards());
    for card in &cards {
        let key = decide::card_key(card);
        let at = bounds_of(cx, &format!("decide row {key}")).center();
        cx.simulate_mouse_down(at, MouseButton::Right, gpui::Modifiers::default());
        cx.simulate_mouse_up(at, MouseButton::Right, gpui::Modifiers::default());
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            assert_eq!(v.providers_menu, Some(decide::menu_key(card)), "{key}");
            assert!(v.menu_point.is_some(), "{key}");
        });
        assert_eq!(open_row(&view, cx), open, "{key}");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |v, _| v.providers_menu.clone()), None);
    }
}

/// A head or a place stands in the column while it holds a row, with its
/// number and no words for none: with nothing put aside, answered or taken
/// Done is not drawn, and with an answer of today it is, over that alone.
#[gpui::test]
fn done_stands_while_something_is_done(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = on_decide(&yard, "decide row bead-p", cx);
    for gone in [
        "decide done",
        "decide aside",
        "decide answered",
        "decided toggle",
    ] {
        assert!(!drawn(cx, gone), "{gone}");
    }
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    queue["result"]["decided"] = json!([
        {"bead": "bead-d", "bead_title": "Old business", "ask": 2,
         "question": "Done?", "asker": "yardmaster", "state": "answered",
         "option": 1, "option_label": "Yes", "since": chrono::Utc::now().to_rfc3339()}
    ]);
    yard.answer("UserAsks", &queue.to_string());
    view.update(cx, |v, cx| {
        v.run(vec![Effect::Asks(crate::model::Width::Whole)], cx)
    });
    wait(cx, "the answer", |cx| drawn(cx, "decide answered"));
    assert!(drawn(cx, "decide done"));
    assert!(drawn(cx, "decide answered count"));
    assert!(!drawn(cx, "decide done count"));
    assert!(!drawn(cx, "decide aside"));
    assert!(drawn(cx, "decided toggle"));
}

/// A press on one of Done's places shows its list whatever card stands in
/// the pane: one opened from the same list, from the other or from a toast.
/// What was typed on that card is there when it is opened again.
#[gpui::test]
fn a_place_of_done_shows_its_list_over_an_open_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    let now = chrono::Utc::now().to_rfc3339();
    queue["result"]["decided"] = json!([
        {"bead": "bead-d", "bead_title": "Old business", "ask": 2,
         "question": "Done?", "asker": "yardmaster", "state": "answered",
         "option": 1, "option_label": "Yes", "since": now},
        {"bead": "bead-e", "bead_title": "Later", "ask": 6,
         "question": "Shall it wait?", "asker": "yardmaster",
         "state": "put aside", "since": now}
    ]);
    yard.answer("UserAsks", &queue.to_string());
    // Each reads, so that no fault takes Esc.
    for bead in ["bead-a", "bead-b", "bead-c", "bead-d", "bead-e"] {
        let read = json!({"result": {"id": bead, "title": "Old business"}});
        yard.answer_for("Bead", "bead", bead, &read.to_string());
    }
    let (view, cx) = on_decide(&yard, "decide aside", cx);
    let (aside, answered) = ("decide done bead-e 6", "decide done bead-d 2");
    click_on(cx, "decide aside");
    wait(cx, "what was put aside", |cx| drawn(cx, aside));
    click_on(cx, aside);
    wait(cx, "its card", |cx| {
        open_row(&view, cx) == Some(Selected::Decided("bead-e".into(), 6)) && !drawn(cx, aside)
    });
    view.update(cx, |v, cx| {
        v.set_line_in_window("not before May".into(), None, cx)
    });
    // Back to the list it came from, then to the other from a card.
    click_on(cx, "decide aside");
    wait(cx, "the list again", |cx| drawn(cx, aside));
    assert_eq!(
        view.read_with(cx, |v, _| v.keys_view()),
        KeysView::DecideHistory
    );
    click_on(cx, aside);
    wait(cx, "the card again", |cx| !drawn(cx, aside));
    assert_eq!(typed(&view, cx), "not before May");
    click_on(cx, "decide answered");
    wait(cx, "today's answers", |cx| drawn(cx, answered));
    // Esc goes on from the list to the waiting cards, as it does.
    cx.simulate_keystrokes("escape");
    wait(cx, "a waiting card", |cx| {
        matches!(open_row(&view, cx), Some(Selected::Decision(_)))
    });
}

/// A choice's segments fill each line of the column before the next, in
/// order, and every one of them stands on some line.
#[test]
fn a_choice_wraps_by_its_labels() {
    let labels = ["All", "Approved", "Words", "Taken Back", "Put Aside"];
    assert_eq!(segment_lines(&labels, 40.), [5]);
    assert_eq!(segment_lines(&labels, 15.5), [3, 2]);
    assert_eq!(segment_lines(&labels, 1.), [1, 1, 1, 1, 1]);
    assert_eq!(segment_lines(&[], 10.), Vec::<usize>::new());
}

/// A note's line that would be drawn below the pane is brought into view with
/// the keys in it, whether `i`, Add a Note or a press on a move of the pinned
/// row asked for it: nothing is typed where no one sees it.
#[gpui::test]
fn a_note_is_typed_in_view_on_a_tall_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let long = "The folded carriers are printed and checked. ".repeat(60);
    let mut whole: Value =
        serde_json::from_str(&bead_parked("bead-p", "Release the autumn timetable")).unwrap();
    whole["result"]["body"] = json!(long.trim());
    yard.answer_for("Bead", "bead", "bead-p", &whole.to_string());
    let (view, cx) = on_decide(&yard, "decide row bead-p", cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    for by_key in [true, false] {
        open_band(&view, cx, "bead-q");
        open_band(&view, cx, "bead-p");
        wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-p"));
        let pressed = "pinned decide move bead-p 2";
        wait(cx, "the pinned row", |cx| drawn(cx, pressed));
        match by_key {
            true => cx.simulate_keystrokes("i"),
            false => click_on(cx, pressed),
        }
        wait(cx, "the line in view", |cx| {
            // A test's platform runs what waits for a frame only when told.
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
            });
            let pane = view.read_with(cx, |v, _| v.decision.bounds());
            drawn(cx, "waiting note bead-p")
                && bounds_of(cx, "waiting note bead-p").bottom() <= pane.bottom()
        });
        assert!(in_line(&view, cx), "by key: {by_key}");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
}

/// Runs what waits for a frame, which a test's platform does only when told.
pub(super) fn next_frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
    });
}

/// Whether `field` is drawn inside the pane, above its foot.
fn in_pane(view: &Entity<Footplate>, cx: &mut VisualTestContext, field: &str) -> bool {
    next_frame(cx);
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    drawn(cx, field) && {
        let field = bounds_of(cx, field);
        field.top() >= pane.top() && field.bottom() <= pane.bottom()
    }
}

/// The window on a question far taller than a small window's pane.
fn on_a_tall_question<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("UserAsks", &long_asks());
    for (bead, ask, question) in [
        ("yd-p1js", 31590, "Do we cut it out in place?"),
        ("yardr-55a8", 31600, "Should the yard also send work?"),
    ] {
        yard.answer_for("Bead", "bead", bead, &long_bead(bead, ask, question));
    }
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    to_decisions(&view, cx);
    wait(cx, "the card", |cx| {
        has_bead(&view, cx, "yd-p1js") && drawn(cx, "pinned decline yd-p1js 31590")
    });
    (view, cx)
}

/// A question taller than the pane opens at its top, with the pane's own
/// margin over it, from a place where nothing was scrolled and after another
/// card was read to its end.
#[gpui::test]
fn a_tall_question_opens_at_its_very_top(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_tall_question(&yard, cx);
    let top = |cx: &mut VisualTestContext| {
        next_frame(cx);
        cx.run_until_parked();
        view.read_with(cx, |v, _| v.decision.offset().y)
    };
    assert_eq!(top(cx), px(0.));
    for bead in ["yardr-55a8", "yd-p1js"] {
        view.update(cx, |v, cx| {
            v.decision.scroll_to_bottom();
            cx.notify();
        });
        next_frame(cx);
        cx.run_until_parked();
        assert!(top(cx) < px(-40.), "{bead}");
        let ask = [31600, 31590][usize::from(bead == "yd-p1js")];
        open_band(&view, cx, &format!("{bead} {ask}"));
        wait(cx, "the bead", |cx| has_bead(&view, cx, bead));
        assert_eq!(top(cx), px(0.), "{bead}");
    }
    // Decide left and opened again.
    view.update_in(cx, |v, window, cx| v.select(Selected::Yard, window, cx));
    to_decisions(&view, cx);
    wait(cx, "the card", |cx| drawn(cx, "decide bands"));
    assert_eq!(top(cx), px(0.));
}

/// `i`, Decline… and `d` on a question taller than the pane bring its words'
/// field into view with the keys in it: nothing is typed out of sight.
#[gpui::test]
fn the_words_of_a_tall_question_are_typed_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_tall_question(&yard, cx);
    let field = "words yd-p1js 31590";
    for door in ["i", "d", "press"] {
        view.update(cx, |v, _| {
            v.decision.set_offset(gpui::point(px(0.), px(0.)))
        });
        view.update(cx, |_, cx| cx.notify());
        wait(cx, "the pinned row", |cx| {
            next_frame(cx);
            drawn(cx, "pinned decline yd-p1js 31590")
        });
        assert!(!in_pane(&view, cx, field), "{door}");
        match door {
            "press" => click_on(cx, "pinned decline yd-p1js 31590"),
            key => cx.simulate_keystrokes(key),
        }
        wait(cx, door, |cx| in_pane(&view, cx, field));
        assert!(in_line(&view, cx), "{door}");
        cx.simulate_keystrokes("escape escape");
        cx.run_until_parked();
    }
}

/// Why the yard refused an answer stands beside the pinned row that sent it,
/// for a question and for a parked bead's move.
#[gpui::test]
fn a_refusal_is_said_at_the_pinned_row(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_tall_question(&yard, cx);
    let refusal = json!({"error": {"code": "error", "message": "the bead was closed"}});
    yard.answer("AnswerAsk", &refusal.to_string());
    assert!(!drawn(cx, "pinned refused yd-p1js 31590"));
    click_on(cx, "pinned send yd-p1js 31590");
    wait(cx, "the refusal", |cx| {
        drawn(cx, "pinned refused yd-p1js 31590")
    });
    let said = bounds_of(cx, "pinned refused yd-p1js 31590");
    let foot = bounds_of(cx, "decide pinned");
    assert!(foot.contains(&said.origin) && foot.contains(&said.bottom_right()));
    assert!(said.bottom() <= bounds_of(cx, "pinned send yd-p1js 31590").top());
    // As the card itself says it: behind the fault's mark, as a sentence.
    let key = "pinned refused words yd-p1js 31590";
    let words = bounds_of(cx, key);
    assert!(
        words.left() >= said.left() + px(8.)
            && words.right() <= said.right() + px(1.)
            && words.top() >= said.top()
            && words.bottom() <= said.bottom() + px(1.),
        "{words:?} in {said:?}"
    );
    let (text, _) = measured_text(key);
    assert_eq!(text, "Not answered: the bead was closed");
    // A long one is given a few lines and scrolls in them.
    let long = "the yard says why, at length. ".repeat(80);
    view.update(cx, |v, cx| {
        v.refused.insert(("yd-p1js".into(), 31590), long);
        cx.notify();
    });
    let said = bounds_of(cx, "pinned refused yd-p1js 31590");
    assert!(said.size.height < px(100.), "{said:?}");
}

/// With a refusal in the foot as without one, a question's options are in
/// view, repeated over its answer row or led to from it, whatever the
/// window's height.
#[gpui::test]
fn a_refusal_leaves_the_options_or_the_way_to_them(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_tall_question(&yard, cx);
    let mut led = 0;
    for refused in [false, true] {
        view.update(cx, |v, _| {
            let at = ("yd-p1js".to_string(), 31590);
            match refused {
                true => v.refused.insert(at, "the bead was closed".into()),
                false => v.refused.remove(&at),
            };
        });
        for high in (420..=1100).step_by(20) {
            cx.simulate_resize(gpui::size(px(960.), px(high as f32)));
            // What the foot holds goes by the places of the frame before.
            for _ in 0..3 {
                view.update(cx, |v, cx| {
                    v.decision.set_offset(gpui::Point::default());
                    cx.notify();
                });
                cx.run_until_parked();
            }
            let own = bounds_of(cx, "pick yd-p1js 31590 1");
            let foot = bounds_of(cx, "decide pinned");
            let link = drawn(cx, "decide show all");
            led += usize::from(link && refused);
            assert!(
                own.top() < foot.top() || drawn(cx, "pinned pick yd-p1js 31590 1") || link,
                "{high} refused: {refused}"
            );
        }
    }
    assert!(led > 0, "no height was low enough");
}

#[gpui::test]
fn a_refused_move_is_said_at_the_pinned_row(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let long = "The folded carriers are printed and checked. ".repeat(60);
    let mut whole: Value =
        serde_json::from_str(&bead_parked("bead-p", "Release the autumn timetable")).unwrap();
    whole["result"]["body"] = json!(long.trim());
    yard.answer_for("Bead", "bead", "bead-p", &whole.to_string());
    let refusal = json!({"error": {"code": "error", "message": "the bead moved"}});
    yard.answer("MoveBead", &refusal.to_string());
    let (view, cx) = on_decide(&yard, "decide row bead-p", cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    open_band(&view, cx, "bead-p");
    wait(cx, "the pinned row", |cx| {
        drawn(cx, "pinned decide move bead-p 1")
    });
    click_on(cx, "pinned decide move bead-p 1");
    wait(cx, "the refusal", |cx| drawn(cx, "pinned refused bead-p 0"));
    let said = bounds_of(cx, "pinned refused bead-p 0");
    assert!(bounds_of(cx, "decide pinned").contains(&said.bottom_right()));
}

/// A command's approval that the yard refuses, or that gets no answer, says
/// so beside the pinned Approve: the person is not left to guess whether it
/// ran.
#[gpui::test]
fn what_became_of_an_approval_is_said_at_the_pinned_approve(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let signed = ["The refusals stopped an hour ago."; 60];
    let (_, cx) = opened_on_a_run_ask_signed(
        &yard,
        "Take more mail from airy?",
        &["airy's yard was refused 4 mails."],
        &signed,
        &file,
        cx,
    );
    // Seen whole first, the command is approved from the pinned row.
    let approve = "pinned approve bead-s 7";
    cx.simulate_resize(gpui::size(px(1280.), px(4000.)));
    wait(cx, "the card", |cx| {
        next_frame(cx);
        drawn(cx, "approve bead-s 7") && !drawn(cx, "decide pinned")
    });
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the pinned approve", |cx| {
        next_frame(cx);
        drawn(cx, approve)
    });
    let inside = |cx: &mut VisualTestContext, said: &str| {
        let said = bounds_of(cx, said);
        let foot = bounds_of(cx, "decide pinned");
        foot.contains(&said.origin) && foot.contains(&said.bottom_right())
    };

    let refusal = json!({"error": {"code": "error", "message": "airy is not a peer"}});
    yard.answer("ApproveAsk", &refusal.to_string());
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the refusal", |cx| drawn(cx, "pinned refused bead-s 7"));
    assert!(inside(cx, "pinned refused bead-s 7"));

    // Until the queue is read again the card waits for what the yard did.
    yard.answer_nothing("ApproveAsk");
    yard.hold_calls("UserAsks");
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the wait", |cx| {
        drawn(cx, "pinned approval unsure bead-s 7")
    });
    assert!(inside(cx, "pinned approval unsure bead-s 7"));
    assert!(!drawn(cx, "pinned refused bead-s 7"));
    yard.release_calls("UserAsks");
}

/// A command of more lines than any pane of the tests has.
pub(super) fn long_command() -> String {
    let args: Vec<String> = (0..400).map(|n| format!("--crew=builder-{n}")).collect();
    format!("yardr source grant {}", args.join(" "))
}

/// Files a run ask whose command is longer than a pane, under more words than
/// one shows, in `state`: `open`, or `put aside`.
pub(super) fn a_long_command(yard: &Yard, state: &str) {
    let told = ["airy's yard was refused 4 mails in the last hour."; 30];
    a_yard_of_jo(yard);
    let command = json!(long_command());
    let aside = state == "put aside";
    let listed = if aside { state } else { "" };
    let mut queued = queued_run_about("Take more mail from airy?", listed, false);
    queued["run"]["command"] = command.clone();
    let (open, decided) = match aside {
        true => (json!([]), json!([queued])),
        false => (json!([queued]), json!([])),
    };
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": open, "decided": decided}}).to_string(),
    );
    let mut bead: Value =
        serde_json::from_str(&bead_run_about("Take more mail from airy?", &told)).unwrap();
    bead["result"]["asks"][0]["run"]["command"] = command;
    bead["result"]["asks"][0]["state"] = json!(state);
    yard.answer("Bead", &bead.to_string());
}

/// Forgets which commands were read: a test's window opens large, where a short
/// one is in view whole before the window has the size the test is about.
pub(super) fn nothing_read_yet(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.commands_read.borrow_mut().clear();
        cx.notify();
    });
    cx.run_until_parked();
}

/// The window on that ask put aside, its card open and read.
fn on_a_long_command_put_aside<'a>(
    yard: &Yard,
    file: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_long_command(yard, "put aside");
    let (view, cx) = opened_at(env_on(yard, file), file, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the decided", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(|m| m.decided_count() == 1)
        })
    });
    open_decided(&view, cx, "bead-s", 7);
    wait(cx, "the card", |cx| {
        has_bead(&view, cx, "bead-s") && drawn(cx, "run bead-s 7")
    });
    (view, cx)
}

/// A command longer than the pane is approved from the pinned row only once
/// its end was in view: until then the row leads to it, by its button and by
/// the key that approves, first to its start and then a page at a time. Seen
/// once, it is approved from anywhere in the card.
#[gpui::test]
fn a_command_below_the_fold_is_shown_before_it_is_approved(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_long_command(&yard, "open");
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    let (shows, approve) = ("pinned show command bead-s 7", "pinned approve bead-s 7");
    let foot = |cx: &mut VisualTestContext| {
        next_frame(cx);
        cx.run_until_parked();
        bounds_of(cx, "decide pinned").top()
    };
    wait(cx, "the pinned row", |cx| drawn(cx, shows));
    let top = view.read_with(cx, |v, _| v.decision.bounds().top());
    assert!(bounds_of(cx, "run bead-s 7").top() > foot(cx));

    click_on(cx, shows);
    foot(cx);
    let block = bounds_of(cx, "run bead-s 7");
    assert!(
        block.top() > top && block.top() < top + px(40.),
        "{block:?}"
    );
    assert!(drawn(cx, shows) && !drawn(cx, approve));

    let mut pages = 0;
    while drawn(cx, shows) {
        let before = bounds_of(cx, "run bead-s 7").bottom();
        cx.simulate_keystrokes("secondary-enter");
        next_frame(cx);
        cx.run_until_parked();
        assert!(bounds_of(cx, "run bead-s 7").bottom() < before);
        pages += 1;
        assert!(pages < 40);
    }
    assert!(pages > 1, "a page at a time");
    assert!(yard.asked("ApproveAsk").is_empty());

    // Back at the card's top the row approves, as it was read.
    next_frame(cx);
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    });
    wait(cx, "the pinned approve", |cx| {
        next_frame(cx);
        drawn(cx, approve)
    });
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}

/// The number of a weighty command stands beside the pinned row, so its
/// field is where the approval's key is pressed: it shows the command first
/// from there too.
#[gpui::test]
fn the_number_s_field_approves_no_command_below_the_fold(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_run_ask(&yard, &file, cx);
    unlock_as(&view, cx, false, false);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    nothing_read_yet(&view, cx);
    let shows = "pinned show command bead-s 7";
    wait(cx, "the pinned row", |cx| {
        next_frame(cx);
        drawn(cx, shows)
    });
    cx.simulate_keystrokes("i");
    cx.simulate_input("7");
    let mut presses = 0;
    while drawn(cx, shows) {
        assert!(yard.asked("ApproveAsk").is_empty());
        cx.simulate_keystrokes("secondary-enter");
        next_frame(cx);
        cx.run_until_parked();
        presses += 1;
        assert!(presses < 40);
    }
    assert!(presses > 0);
    assert!(yard.asked("ApproveAsk").is_empty());
    assert_eq!(typeback_text(&view, cx), "7");
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| {
        yard.asked("ApproveAsk") == [weighed_approval(&yard)]
    });
}

/// Paging through a long command goes on with the modifier kept down, of
/// which a Mac tells no Return let go; the press that brings its end into
/// view, held or made twice, approves nothing.
#[gpui::test]
fn a_long_command_is_paged_with_the_modifier_kept_down(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_long_command(&yard, "open");
    let (view, cx) = opened_on_the_ask(env_on(&yard, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    let shows = "pinned show command bead-s 7";
    wait(cx, "the pinned row", |cx| drawn(cx, shows));
    let clock = super::decide_cards::hold_cards(&view, cx);
    let mut pages = 0;
    while drawn(cx, shows) {
        super::decide_cards::later(&clock, 600);
        cx.simulate_keystrokes("secondary-enter");
        next_frame(cx);
        cx.run_until_parked();
        pages += 1;
        assert!(pages < 40, "it stands where it stood");
    }
    assert!(pages > 2, "a page at a time");
    super::decide_cards::later(&clock, 1_000);
    cx.simulate_keystrokes("secondary-enter secondary-enter");
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
}

/// A command that was put aside is approved from its own card, which pins no
/// row: the key shows it to its end first there too.
#[gpui::test]
fn a_command_put_aside_is_shown_before_it_is_approved(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = on_a_long_command_put_aside(&yard, &file, cx);
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    let end = |cx: &mut VisualTestContext| {
        next_frame(cx);
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        bounds_of(cx, "run bead-s 7").bottom()
    };
    let mut pages = 0;
    while end(cx) > pane.bottom() {
        cx.simulate_keystrokes("secondary-enter");
        cx.run_until_parked();
        pages += 1;
        assert!(pages < 40 && yard.asked("ApproveAsk").is_empty());
    }
    assert!(pages > 1);
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}

/// A card whose ask is put aside no longer reads only: with no button drawn,
/// no key approves it either.
#[gpui::test]
fn no_key_approves_what_is_no_longer_put_aside(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_decided_run_ask_about(&yard, "Take it?", &["it asks."], &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    let mut bead: Value = serde_json::from_str(&bead_run_about("Take it?", &["it asks."])).unwrap();
    bead["result"]["asks"][0]["state"] = json!("answered");
    yard.answer("Bead", &bead.to_string());
    open_decided(&view, cx, "bead-s", 7);
    wait(cx, "no longer put aside", |cx| {
        next_frame(cx);
        drawn(cx, "no longer aside bead-s 7")
    });
    assert!(drawn(cx, "run bead-s 7") && !drawn(cx, "approve bead-s 7"));
    cx.simulate_keystrokes("secondary-enter secondary-enter");
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
}

/// A tall question under Put Aside pins no row either: its words' field comes
/// into view as `i` or `d` puts the keys there, and so does what the yard
/// refused of it.
#[gpui::test]
fn a_tall_question_put_aside_is_answered_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (bead, ask) = ("yd-p1js", 31590);
    let question = "Do we cut it out in place?";
    let mut queue: Value = serde_json::from_str(&long_asks()).unwrap();
    let mut aside = queue["result"]["open"][1].take();
    aside["state"] = json!("put aside");
    aside["return_at"] = json!("2099-10-10T18:00:00Z");
    queue["result"] = json!({"open": [], "decided": [aside]});
    yard.answer("UserAsks", &queue.to_string());
    let mut read: Value = serde_json::from_str(&long_bead(bead, ask, question)).unwrap();
    read["result"]["asks"][0]["state"] = json!("put aside");
    yard.answer("Bead", &read.to_string());
    yard.answer(
        "AnswerAsk",
        r#"{"error": {"code": "refused", "message": "it is closed"}}"#,
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the decided", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(|m| m.decided_count() == 1)
        })
    });
    let field = "words yd-p1js 31590";
    open_decided(&view, cx, bead, ask);
    wait(cx, "the card", |cx| drawn(cx, field));
    let top = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.decision.set_offset(gpui::Point::default());
            cx.notify();
        });
        assert!(!in_pane(&view, cx, field));
    };
    for door in ["i", "d"] {
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        top(cx);
        cx.simulate_keystrokes(door);
        wait(cx, door, |cx| in_pane(&view, cx, field));
        assert!(in_line(&view, cx), "{door}");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
    top(cx);
    cx.simulate_keystrokes("enter");
    wait(cx, "the refusal", |cx| {
        in_pane(&view, cx, "refused yd-p1js 31590")
    });
    assert!(in_pane(&view, cx, "send yd-p1js 31590"));
}
