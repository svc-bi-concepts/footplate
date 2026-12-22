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
