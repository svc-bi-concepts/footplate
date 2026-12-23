//! Window tests of the foot of an open card: that what stands pinned there
//! covers no command that is approved, that what is typed over it and why the
//! yard refused it stay in view, and that a button which turned under its
//! reader holds its approval and nothing else.

use super::*;

use super::answer_in_place::{at_the_end_of_a_long_command, queue};
use super::decide_cards::{hold_cards, later, let_go};
use super::decide_list::nothing_read_yet;
use super::declines::{focus_the_line, to_card};
use super::read_first::{approves, asks_for, command_of, frames, in_a_low_pane};

/// Decide on the command ask 7 in a window of `size`, as it opens there.
fn in_decide<'a>(
    yard: &Yard,
    file: &std::path::Path,
    size: (f32, f32),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened_on_the_ask(env_on(yard, file), file, cx);
    cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
    frames(cx);
    nothing_read_yet(&view, cx);
    frames(cx);
    (view, cx)
}

/// Where the room for the open card ends: at what is pinned, or at the pane's
/// foot.
pub(super) fn floor(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> gpui::Pixels {
    match drawn(cx, "decide pinned") {
        true => bounds_of(cx, "decide pinned").top(),
        false => view.read_with(cx, |v, _| v.decision.bounds().bottom()),
    }
}

/// Begins to decline the open command by its key.
fn begins_to_decline(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("d");
    let_go(cx, "d");
    frames(cx);
}

/// At no height of the window does a command say Approve whose end stands
/// under the pinned foot: the foot is as high before the command was read as
/// after.
#[gpui::test]
fn no_height_approves_a_command_under_the_foot(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(8), &["airy asks for it."; 4]);
    let (view, cx) = in_decide(&yard, &file, (960., 760.), cx);
    let mut said = [0, 0];
    for high in (420..700).step_by(3) {
        cx.simulate_resize(gpui::size(px(960.), px(high as f32)));
        view.update(cx, |v, cx| {
            v.decision.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        });
        frames(cx);
        nothing_read_yet(&view, cx);
        frames(cx);
        let (run, floor) = (bounds_of(cx, "run bead-s 7"), floor(&view, cx));
        let clear = run.bottom() <= floor + px(1.);
        assert_eq!(approves(cx), clear, "{high}: {run:?} {floor:?}");
        said[clear as usize] += 1;
    }
    assert!(said[0] > 0 && said[1] > 0, "{said:?}");
}

/// A short command that the person opens takes their first press, at any height
/// of the window that shows it whole.
#[gpui::test]
fn a_short_command_takes_the_first_press_as_it_opens(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut row = queued_run("", false);
    row["run"]["command"] = json!("yardr source ls");
    let question = "Do we cut it out in place?";
    let tall = json!({"bead": "yd-p1js", "bead_title": "The core", "ask": 31590,
        "question": question, "asker": "yardmaster", "since": "2026-12-01T09:00:00Z"});
    yard.answer("UserAsks", &queue(&[row, tall]));
    let bead = bead_run_about("Take more mail from airy?", &["airy asks for it."; 4]);
    let mut bead: Value = serde_json::from_str(&bead).unwrap();
    bead["result"]["asks"][0]["run"]["command"] = json!("yardr source ls");
    yard.answer_for("Bead", "bead", "bead-s", &bead.to_string());
    let tall = long_bead("yd-p1js", 31590, question);
    yard.answer_for("Bead", "bead", "yd-p1js", &tall);
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "decisions", |cx| {
        to_decisions(&view, cx);
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| m.decide_cards().len() == 2)
        })
    });
    to_card(&view, "bead-s", cx);
    to_card(&view, "yd-p1js", cx);
    let clock = hold_cards(&view, cx);
    let mut opened = 0;
    for high in (420..900).step_by(10) {
        cx.simulate_resize(gpui::size(px(960.), px(high as f32)));
        to_card(&view, "yd-p1js", cx);
        frames(cx);
        nothing_read_yet(&view, cx);
        later(&clock, 5_000);
        to_card(&view, "bead-s", cx);
        frames(cx);
        if approves(cx) {
            opened += 1;
            let waits = view.read_with(cx, |v, _| !v.approval_turned.is_empty());
            assert!(!waits, "{high}");
        }
    }
    assert!(opened > 10, "{opened}");
}

/// A decline goes with the Return typed right after its words, though its
/// field brought the command's end into view.
#[gpui::test]
fn a_decline_typed_at_once_goes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(30), &["airy asks for it."; 8]);
    yard.answer("DeclineAsk", "{}");
    let (view, cx) = in_decide(&yard, &file, (960., 640.), cx);
    let clock = hold_cards(&view, cx);
    later(&clock, 5_000);
    assert!(drawn(cx, "pinned show command bead-s 7"));
    begins_to_decline(cx);
    for letter in ["n", "o", "t", "n", "o", "w"] {
        later(&clock, 150);
        cx.simulate_input(letter);
        let_go(cx, letter);
        frames(cx);
    }
    later(&clock, 150);
    cx.simulate_keystrokes("enter");
    wait(cx, "the decline", |_| !yard.asked("DeclineAsk").is_empty());
}

/// So does a message, though a run's card came into view as it was typed.
#[gpui::test]
fn a_message_goes_as_a_command_comes_into_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let short = |yard: &Yard| asks_for(yard, "yardr source ls", &["airy asks for it."; 30]);
    let (view, cx) = at_the_end_of_a_long_command(false, &yard, short, cx);
    let clock = hold_cards(&view, cx);
    view.update(cx, |v, cx| {
        v.mail.scroll_by(px(-2_000.));
        cx.notify();
    });
    frames(cx);
    nothing_read_yet(&view, cx);
    frames(cx);
    later(&clock, 5_000);
    focus_the_line(&view, cx);
    cx.simulate_input("land it");
    view.update(cx, |v, cx| {
        v.mail.scroll_to_end();
        cx.notify();
    });
    frames(cx);
    later(&clock, 200);
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert_eq!(typed(&view, cx), "");
}

/// A page key kept down goes on to the card's end, past the command's.
#[gpui::test]
fn a_page_key_kept_down_goes_past_a_command(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let told = ["airy asks for it."; 3];
    asks_for(&yard, &command_of(120), &told);
    let mut bead: Value =
        serde_json::from_str(&bead_run_about("Take more mail from airy?", &told)).unwrap();
    bead["result"]["asks"][0]["run"]["command"] = json!(command_of(120));
    let long = "The link was made in the spring and has carried little. ".repeat(200);
    bead["result"]["body"] = json!(long.trim());
    yard.answer("Bead", &bead.to_string());
    let (view, cx) = in_decide(&yard, &file, (960., 640.), cx);
    let clock = hold_cards(&view, cx);
    later(&clock, 5_000);
    cx.simulate_keystrokes("e");
    frames(cx);
    let left = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.decision.max_offset().y + v.decision.offset().y)
    };
    let mut turned = None;
    for _ in 0..40 {
        cx.simulate_keystrokes("pagedown");
        frames(cx);
        later(&clock, 50);
        if turned.is_none() && approves(cx) {
            turned = Some(left(cx));
        }
    }
    // More than a page stood under the command as Show Command turned to
    // Approve.
    assert!(turned.is_some_and(|left| left > px(640.)), "{turned:?}");
    assert!(left(cx) <= px(2.), "{:?}", left(cx));
}

/// Return kept down on Show Command goes through the command and stops at its
/// end, however long it is kept down there: a press of its own approves.
#[gpui::test]
fn a_return_kept_down_approves_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(120), &["airy asks for it."; 3]);
    yard.answer("ApproveAsk", "{}");
    let (view, cx) = in_decide(&yard, &file, (960., 640.), cx);
    let clock = hold_cards(&view, cx);
    let sent = |_: &mut VisualTestContext| !yard.asked("ApproveAsk").is_empty();
    later(&clock, 5_000);
    let mut presses = 0;
    while !approves(cx) {
        assert!(presses < 40);
        cx.simulate_keystrokes("secondary-enter");
        frames(cx);
        presses += 1;
    }
    assert!(presses > 1, "{presses}");
    // A system may wait two seconds before it repeats a key.
    later(&clock, 2_000);
    cx.simulate_keystrokes("secondary-enter");
    assert!(!sent(cx));
    let_go(cx, "enter");
    later(&clock, 2_000);
    cx.simulate_keystrokes("secondary-enter");
    assert!(sent(cx));
}

/// The end of what is typed for a decline stays in view as its field grows, and
/// goes on under nothing that is pinned.
fn typed_in_view(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    begins_to_decline(cx);
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    for _ in 0..10 {
        cx.simulate_input("not this week since the crew is out of town, so ");
        frames(cx);
        let (words, floor) = (bounds_of(cx, "words bead-s 7"), floor(view, cx));
        assert!(
            words.bottom() <= floor && words.bottom() > pane.top() + px(40.),
            "{words:?} {floor:?}"
        );
    }
}

#[gpui::test]
fn a_decline_grows_in_view(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(30), &["airy asks for it."; 8]);
    let (view, cx) = in_decide(&yard, &file, (960., 640.), cx);
    typed_in_view(&view, cx);
}

/// In the smallest window, and why the yard refused it is in view then too. The
/// number an approval takes has no place there meanwhile.
fn declined_in_a_low_pane(size: u8, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = in_a_low_pane(&yard, &dir.path().join("footplate/settings.json"), size, cx);
    yard.answer("DeclineAsk", r#"{"error": "airy is no peer of this yard"}"#);
    typed_in_view(&view, cx);
    assert!(!drawn(cx, "typeback bead-s 7"));
    cx.simulate_keystrokes("enter");
    wait(cx, "the refusal", |cx| {
        !refused_of(&view, cx, "bead-s", 7).is_empty()
    });
    frames(cx);
    let refused = match drawn(cx, "pinned refused bead-s 7") {
        true => "pinned refused bead-s 7",
        false => "refused bead-s 7",
    };
    let (at, pane) = (
        bounds_of(cx, refused),
        view.read_with(cx, |v, _| v.decision.bounds()),
    );
    assert!(
        at.top() >= pane.top() && at.bottom() <= pane.bottom(),
        "{size}: {at:?} {pane:?}"
    );
    // The approval's own words are back once the decline is left.
    cx.simulate_keystrokes("escape");
    frames(cx);
    assert!(drawn(cx, "typeback bead-s 7"));
}

/// Each size of the text in a window of its own: two at once draw each other
/// anew for ever.
#[gpui::test]
fn a_decline_grows_in_the_lowest_pane_at_the_usual_text(cx: &mut TestAppContext) {
    declined_in_a_low_pane(16, cx);
}

#[gpui::test]
fn a_decline_grows_in_the_lowest_pane_at_a_large_text(cx: &mut TestAppContext) {
    declined_in_a_low_pane(18, cx);
}

#[gpui::test]
fn a_decline_grows_in_the_lowest_pane_at_the_largest_text(cx: &mut TestAppContext) {
    declined_in_a_low_pane(settings::TEXT_MAX, cx);
}

/// A bead that is parked with six moves and a long text, in a window whose pane
/// has no room for a pinned foot: its card in Decide, or its page.
fn parked_low<'a>(
    yard: &Yard,
    page: bool,
    text: u8,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_with_long_moves(yard);
    yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
    let bead = "bead-s";
    let mut full: Value =
        serde_json::from_str(&bead_parked(bead, "Release the autumn timetable")).unwrap();
    full["result"]["body"] = json!("The link was made in the spring. ".repeat(40).trim());
    yard.answer_for("Bead", "bead", bead, &full.to_string());
    let board: Value = serde_json::from_str(&parked_board_long()).unwrap();
    let row = json!({ "result": board["result"][2] });
    yard.answer_for("BeadMoves", "bead", bead, &row.to_string());
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    if page {
        view.update_in(cx, |v, window, cx| {
            v.select(Selected::Bead(bead.into()), window, cx)
        });
        wait(cx, "the moves", |cx| drawn(cx, "waiting move bead-s 1"));
    } else {
        to_decisions(&view, cx);
        open_band(&view, cx, bead);
    }
    wait(cx, "the bead", |cx| has_bead(&view, cx, bead));
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    frames(cx);
    view.update(cx, |v, cx| {
        let settings = v.settings.clone();
        v.set(Settings { text, ..settings }, cx)
    });
    frames(cx);
    assert!(!drawn(cx, "decide pinned"), "no foot has room here");
    (view, cx)
}

/// Whether `what` is whole in the pane.
fn seen(view: &Entity<Footplate>, what: &'static str, cx: &mut VisualTestContext) -> bool {
    let (at, pane) = (
        bounds_of(cx, what),
        view.read_with(cx, |v, _| v.decision.bounds()),
    );
    at.top() >= pane.top() && at.bottom() <= pane.bottom()
}

/// How far the pane is scrolled.
fn scrolled(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> gpui::Pixels {
    view.read_with(cx, |v, _| v.decision.offset().y)
}

fn scroll_to(view: &Entity<Footplate>, to: gpui::Pixels, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::point(px(0.), to));
        cx.notify();
    });
    frames(cx);
}

/// A parked bead's move that is picked, and one the yard refuses, say so in
/// view, where the pane has no room for a pinned foot: the moves stand at the
/// card's end then, and at the page's.
fn a_move_shows_with_no_foot_pinned(page: bool, text: u8, cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = parked_low(&yard, page, text, cx);
    let first = match page {
        true => "waiting move bead-s 1",
        false => "decide move bead-s 1",
    };
    assert!(!seen(&view, first, cx));
    cx.simulate_keystrokes("1");
    let_go(cx, "1");
    frames(cx);
    assert!(seen(&view, first, cx));
    if page {
        // In Decide the arrows step from card to card.
        scroll_to(&view, px(0.), cx);
        cx.simulate_keystrokes("down");
        let_go(cx, "down");
        frames(cx);
        assert!(seen(&view, "waiting move bead-s 2", cx));
    }
    scroll_to(&view, px(0.), cx);
    let said = json!({"error": {"code": "error", "message": "the bead was moved meanwhile"}});
    yard.answer("MoveBead", &said.to_string());
    cx.simulate_keystrokes("enter");
    wait(cx, "the refusal", |cx| {
        view.read_with(cx, |v, _| !v.refused.is_empty())
    });
    frames(cx);
    assert!(seen(&view, "waiting refused bead-s", cx));
}

#[gpui::test]
fn a_parked_bead_s_move_shows_where_no_foot_is_pinned(cx: &mut TestAppContext) {
    a_move_shows_with_no_foot_pinned(false, 16, cx);
}

#[gpui::test]
fn a_parked_bead_s_move_shows_at_the_largest_text(cx: &mut TestAppContext) {
    a_move_shows_with_no_foot_pinned(false, settings::TEXT_MAX, cx);
}

#[gpui::test]
fn a_move_shows_on_the_page_of_its_bead(cx: &mut TestAppContext) {
    a_move_shows_with_no_foot_pinned(true, 16, cx);
}

/// A move that is in view already moves nothing as it is picked, and a number
/// that is no move's leads nowhere.
#[gpui::test]
fn a_number_moves_no_card_whose_move_is_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = parked_low(&yard, false, 16, cx);
    let picked = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().picked_move("bead-s"))
    };
    cx.simulate_keystrokes("9");
    let_go(cx, "9");
    frames(cx);
    assert_eq!((picked(cx), scrolled(&view, cx)), (None, px(0.)));
    let end = view.read_with(cx, |v, _| v.decision.max_offset().y);
    for back in [10., 30., 50.] {
        scroll_to(&view, px(back) - end, cx);
        for (key, at) in [("1", "decide move bead-s 1"), ("2", "decide move bead-s 2")] {
            assert!(seen(&view, at, cx), "{back} {key}");
            cx.simulate_keystrokes(key);
            let_go(cx, key);
            frames(cx);
            assert_eq!(scrolled(&view, cx), px(back) - end, "{key}");
        }
    }
    assert_eq!(picked(cx), Some(2));
}

/// Nor does it on its bead's page, where some of the moves are out of view and
/// the one that is picked is not.
#[gpui::test]
fn a_number_moves_no_page_whose_move_is_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = parked_low(&yard, true, 16, cx);
    let end = view.read_with(cx, |v, _| v.decision.max_offset().y);
    let (first, last) = ("waiting move bead-s 1", "waiting move bead-s 6");
    // The page is scrolled so that the last one stands under the pane's edge.
    scroll_to(&view, -end, cx);
    let foot = view.read_with(cx, |v, _| v.decision.bounds().bottom());
    let by = foot - bounds_of(cx, last).center().y;
    scroll_to(&view, by - end, cx);
    assert!(seen(&view, first, cx) && !seen(&view, last, cx));
    for key in ["1", "9"] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        frames(cx);
        assert_eq!(scrolled(&view, cx), by - end, "{key}");
    }
    cx.simulate_keystrokes("6");
    let_go(cx, "6");
    frames(cx);
    assert!(seen(&view, last, cx));
}

/// A refusal that comes while the settings stand over its card is in view once
/// they are shut.
#[gpui::test]
fn a_refusal_that_came_under_the_settings_is_in_view_after(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = in_a_low_pane(&yard, &file, 18, cx);
    yard.answer("DeclineAsk", r#"{"error": "airy is no peer of this yard"}"#);
    begins_to_decline(cx);
    cx.simulate_input("not this week");
    frames(cx);
    view.update_in(cx, |v, window, cx| {
        v.decide(window, cx);
        v.decision.set_offset(gpui::Point::default());
        v.toggle_settings(window, cx);
    });
    wait(cx, "the refusal", |cx| {
        !refused_of(&view, cx, "bead-s", 7).is_empty()
    });
    frames(cx);
    assert!(!drawn(cx, "refused bead-s 7"));
    view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
    frames(cx);
    assert!(!drawn(cx, "decide pinned"), "no foot has room here");
    assert!(seen(&view, "refused bead-s 7", cx));
}

/// What was to be brought into view is of the card or the page it was said on:
/// another one that is opened from over the settings opens at its top.
fn a_refusal_stays_with_its_bead(page: bool, cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = parked_low(&yard, page, 16, cx);
    let mut other: Value =
        serde_json::from_str(&bead_parked("bead-n", "More plain moves")).unwrap();
    other["result"]["body"] = json!("The link was made in the spring. ".repeat(40).trim());
    yard.answer_for("Bead", "bead", "bead-n", &other.to_string());
    let open = |bead: &str, cx: &mut VisualTestContext| {
        let row = match page {
            true => Selected::Bead(bead.into()),
            false => Selected::Waiting(bead.into()),
        };
        view.update_in(cx, |v, window, cx| v.select(row, window, cx));
    };
    // Both were read before, so that the other one opens at its full length.
    for bead in ["bead-n", "bead-s"] {
        open(bead, cx);
        wait(cx, "the bead", |cx| has_bead(&view, cx, bead));
        frames(cx);
    }
    view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
    frames(cx);
    let at = ("bead-s".to_string(), 0);
    view.update(cx, |v, cx| {
        v.refused_in(v.session, at, "the bead was moved meanwhile".into(), cx)
    });
    open("bead-n", cx);
    frames(cx);
    assert!(view.read_with(cx, |v, _| v.decision.max_offset().y) > px(0.));
    assert_eq!(scrolled(&view, cx), px(0.));
}

#[gpui::test]
fn a_refusal_under_the_settings_moves_no_other_card(cx: &mut TestAppContext) {
    a_refusal_stays_with_its_bead(false, cx);
}

#[gpui::test]
fn a_refusal_under_the_settings_moves_no_other_page(cx: &mut TestAppContext) {
    a_refusal_stays_with_its_bead(true, cx);
}
