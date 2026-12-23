//! Window tests of the line that is typed on a card: that it stays in view as
//! the words grow, wherever in them the caret stands and wherever the card
//! does, and that a person who scrolled away from it is left there.

use super::*;

use super::answer_in_place::{queue, queued, to_page};
use super::decide_cards::let_go;
use super::declines::focus_the_line;
use super::foot_room::floor;
use super::read_first::{asks_for, command_of, frames};

/// The wheel over the open card's pane, by `by`.
fn wheel(view: &Entity<Footplate>, by: f32, cx: &mut VisualTestContext) {
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(pane.right() - px(12.), pane.center().y),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(by))),
        ..Default::default()
    });
    frames(cx);
}

fn offset(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> gpui::Pixels {
    view.read_with(cx, |v, _| v.decision.offset().y)
}

/// The decline of a long command begun in a window of `size`.
fn declining<'a>(
    yard: &Yard,
    file: &std::path::Path,
    size: (f32, f32),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    asks_for(yard, &command_of(60), &["airy asks for it."; 8]);
    let (view, cx) = opened_on_the_ask(env_on(yard, file), file, cx);
    cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
    frames(cx);
    cx.simulate_keystrokes("d");
    let_go(cx, "d");
    frames(cx);
    (view, cx)
}

/// A line put in at the top of a long decline leaves the pane where it is: the
/// caret is in view, and the end of the words is not what is typed.
#[gpui::test]
fn a_line_put_in_at_the_top_stays_in_view(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = declining(&yard, &file, (624., 418.), cx);
    let field = "words bead-s 7";
    cx.simulate_input("no");
    for _ in 0..5 {
        cx.simulate_keystrokes("shift-enter");
        cx.simulate_input("not this week");
        frames(cx);
    }
    // The caret in the first line, and the last ones under what is pinned.
    for _ in 0..5 {
        cx.simulate_keystrokes("up");
        frames(cx);
    }
    while bounds_of(cx, field).bottom() <= floor(&view, cx) {
        wheel(&view, 10., cx);
    }
    let (before, floor) = (bounds_of(cx, field), floor(&view, cx));
    assert!(before.top() + px(70.) < floor, "{before:?} {floor:?}");
    cx.simulate_keystrokes("shift-enter");
    frames(cx);
    let after = bounds_of(cx, field);
    assert!(after.size.height > before.size.height);
    assert_eq!(after.top(), before.top());
}

/// Scrolled away from a decline to read the command, a window that `changes`
/// leaves the person there, and the next word leads back to the field.
fn scrolled_away(changes: impl Fn(&mut VisualTestContext), cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = declining(&yard, &file, (960., 640.), cx);
    let field = "words bead-s 7";
    cx.simulate_input(
        "not this week since the crew is out of town and nobody reads what airy sends, so it \
         waits until they are back on Monday morning at the earliest",
    );
    frames(cx);
    assert!(offset(&view, cx) < px(0.));
    let high = bounds_of(cx, field).size.height;
    for _ in 0..40 {
        wheel(&view, 60., cx);
    }
    assert_eq!(offset(&view, cx), px(0.));
    changes(cx);
    cx.run_until_parked();
    frames(cx);
    assert!(bounds_of(cx, field).size.height > high, "the field grew");
    assert_eq!(offset(&view, cx), px(0.));
    cx.simulate_input(" or so");
    frames(cx);
    let (words, pane) = (
        bounds_of(cx, field),
        view.read_with(cx, |v, _| v.decision.bounds()),
    );
    assert!(
        words.bottom() > pane.top() && words.bottom() <= pane.bottom(),
        "{words:?} {pane:?}"
    );
}

#[gpui::test]
fn larger_text_leaves_a_reader_where_they_are(cx: &mut TestAppContext) {
    scrolled_away(
        |cx| {
            cx.simulate_keystrokes("secondary-+");
            cx.simulate_keystrokes("secondary-+");
        },
        cx,
    );
}

#[gpui::test]
fn a_narrower_window_leaves_a_reader_where_they_are(cx: &mut TestAppContext) {
    scrolled_away(|cx| cx.simulate_resize(gpui::size(px(700.), px(640.))), cx);
}

/// A window made lower than where the words are typed takes them along.
#[gpui::test]
fn a_lower_window_keeps_the_line_that_is_typed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = declining(&yard, &file, (960., 800.), cx);
    cx.simulate_input("not this week");
    frames(cx);
    let field = "words bead-s 7";
    let before = bounds_of(cx, field);
    cx.simulate_resize(gpui::size(px(960.), px(420.)));
    cx.run_until_parked();
    frames(cx);
    let (words, floor) = (bounds_of(cx, field), floor(&view, cx));
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    assert!(before.bottom() > floor, "{before:?} {floor:?}");
    assert!(
        words.top() >= pane.top() && words.bottom() <= floor,
        "{words:?} {pane:?} {floor:?}"
    );
}

/// A weighty pick that takes its number back, whose answer the yard refused in
/// a long sentence: in the lowest pane its foot leaves the words typed on it
/// their room.
fn typed_on_a_refused_pick(size: u8, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
    unlock_as(&view, cx, false, false);
    let why = "the sender was mapped to another person an hour ago by the yardmaster, and this \
               ask is closed for good: ask the crew to file it again if it is still wanted";
    let said = json!({"error": {"code": "error", "message": why}});
    yard.answer("AnswerAsk", &said.to_string());
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    view.update(cx, |v, cx| {
        let settings = v.settings.clone();
        v.set(
            Settings {
                text: size,
                ..settings
            },
            cx,
        )
    });
    frames(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("1");
    focus_the_line(&view, cx);
    cx.simulate_input("she is new here");
    frames(cx);
    view.update_in(cx, |v, window, cx| {
        window.focus(&v.typeback.focus_handle(cx), cx)
    });
    cx.simulate_input("7");
    frames(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("enter");
    wait(cx, "the refusal", |cx| {
        !refused_of(&view, cx, "bead-s", 7).is_empty()
    });
    let_go(cx, "enter");
    frames(cx);
    focus_the_line(&view, cx);
    frames(cx);
    for line in 0..7 {
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
        cx.simulate_input("nor next week");
        frames(cx);
        let pane = view.read_with(cx, |v, _| v.decision.bounds());
        let (words, floor) = (bounds_of(cx, "words bead-s 7"), floor(&view, cx));
        assert!(
            words.bottom() <= floor && words.bottom() > pane.top() + px(20.),
            "{size}, line {line}: {words:?} {pane:?} {floor:?}"
        );
    }
}

/// Each size of the text in a window of its own, as in `foot_room.rs`.
#[gpui::test]
fn a_refused_pick_leaves_its_words_their_room_at_the_usual_text(cx: &mut TestAppContext) {
    typed_on_a_refused_pick(16, cx);
}

#[gpui::test]
fn a_refused_pick_leaves_its_words_their_room_at_the_largest_text(cx: &mut TestAppContext) {
    typed_on_a_refused_pick(settings::TEXT_MAX, cx);
}

/// Words typed on a card that stands in a conversation, or on its bead's page,
/// grow in view.
fn typed_in_place(page: bool, cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let said = ["one", "ask 3 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    if page {
        to_page(&view, "bead-a", cx);
    }
    frames(cx);
    cx.simulate_keystrokes("f6 i");
    frames(cx);
    let mut high = px(0.);
    for line in 0..7 {
        cx.simulate_input("not this week");
        cx.simulate_keystrokes("shift-enter");
        frames(cx);
        let pane = view.read_with(cx, |v, _| match page {
            true => v.decision.bounds(),
            false => v.mail.viewport_bounds(),
        });
        let words = bounds_of(cx, "words bead-a 3");
        assert!(words.size.height > high, "line {line}");
        high = words.size.height;
        assert!(
            words.bottom() <= pane.bottom() && words.bottom() > pane.top() + px(20.),
            "page {page}, line {line}: {words:?} {pane:?}"
        );
    }
}

#[gpui::test]
fn words_grow_in_view_in_a_conversation(cx: &mut TestAppContext) {
    typed_in_place(false, cx);
}

#[gpui::test]
fn words_grow_in_view_on_a_page(cx: &mut TestAppContext) {
    typed_in_place(true, cx);
}
