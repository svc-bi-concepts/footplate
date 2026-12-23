//! Window tests of an ask answered on its bead's page.

use super::*;

use super::decide_cards::{hold_cards, later, let_go};
use super::decide_list::{a_long_command, long_command, next_frame};
use super::declines::begins;

use crate::model::{CardNote, CrewNote};
use crate::window::asks::reveal_by;
use crate::window::bead::crew_note_leads;
use crate::window::words::arrives;

/// An open ask of bead-a as the queue has it.
pub(super) fn queued(ask: u64) -> Value {
    json!({"bead": "bead-a", "bead_title": "Move the links", "ask": ask,
        "question": "q", "asker": "yardmaster", "since": "2026-10-10T11:00:00Z"})
}

/// The queue with these open asks.
pub(super) fn queue(open: &[Value]) -> String {
    json!({"result": {"open": open, "decided": []}}).to_string()
}

/// The page of `bead`, opened over a yard whose queue has these asks.
fn page_of<'a>(
    yard: &Yard,
    open: &[Value],
    bead: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("UserAsks", &queue(open));
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_page(&view, bead, cx);
    (view, cx)
}

pub(super) fn to_page(view: &Entity<Footplate>, bead: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Bead(bead.into()), window, cx)
    });
    wait(cx, "the page", |cx| drawn(cx, "bead page"));
    cx.run_until_parked();
}

/// Whether the card of an ask of bead-a has the keys itself.
fn card_has_keys(view: &Entity<Footplate>, ask: u64, cx: &mut VisualTestContext) -> bool {
    view.update_in(cx, |v, window, _| {
        v.inline_cards
            .get(&("bead-a".into(), ask))
            .is_some_and(|card| card.focus.is_focused(window))
    })
}

/// The words typed on the card of an ask of bead-a.
fn words_on(view: &Entity<Footplate>, ask: u64, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| {
        let card = &v.inline_cards[&("bead-a".into(), ask)];
        card.words
            .as_ref()
            .expect("a field")
            .read(cx)
            .value()
            .to_string()
    })
}

/// A press on an option and on the card's button answers the ask, and the
/// page stays where it was.
#[gpui::test]
fn an_ask_is_answered_on_its_bead_s_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(4)], "bead-a", cx);
    yard.answer("AnswerAsk", "{}");
    assert!(drawn(cx, "inline card bead-a 4"));
    assert!(drawn(cx, "inline open bead-a 4"));
    assert!(!drawn(cx, "open card bead-a 4"));
    // The page names the bead once: its card's quiet line fits where the
    // whole of it, bead and depot too, would not.
    let line = bounds_of(cx, "ask line bead-a 4");
    assert!(line.size.width < px(60.), "{line:?}");
    click_on(cx, "pick bead-a 4 2");
    yard.answer("UserAsks", &queue(&[]));
    click_on(cx, "send bead-a 4");
    wait(cx, "the answer", |_| {
        yard.asked("AnswerAsk") == [json!({"bead": "bead-a", "ask": 4, "option": 2, "actor": "jo"})]
    });
    wait(cx, "the card gone", |cx| !drawn(cx, "inline card bead-a 4"));
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("bead-a".into())));
    assert_eq!(yard.asked("AnswerAsk").len(), 1);
}

/// F6 walks the page's cards in the yard's order, each brought into view;
/// digits pick on the card that has the keys, its words take every letter,
/// the page's keys among them, and Esc goes from the field to the card and
/// from the card to the window. Each card keeps words of its own.
#[gpui::test]
fn the_keys_reach_a_page_s_cards(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(3), queued(4)], "bead-a", cx);
    yard.answer("AnswerAsk", "{}");
    cx.simulate_resize(gpui::size(px(960.), px(420.)));
    // Return answers nothing before a card has the keys.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(yard.asked("AnswerAsk").is_empty());
    cx.simulate_keystrokes("?");
    assert!(drawn(cx, "keys row F6 \u{b7} shift+F6"));
    cx.simulate_keystrokes("escape");

    cx.simulate_keystrokes("f6");
    frames(cx);
    assert!(card_has_keys(&view, 3, cx));
    cx.simulate_keystrokes("f6");
    frames(cx);
    assert!(card_has_keys(&view, 4, cx));
    let (card, pane) = (
        bounds_now(cx, "inline card bead-a 4"),
        view.read_with(cx, |v, _| v.decision.bounds()),
    );
    assert!(
        card.top() >= pane.top() - px(1.) && card.top() < pane.bottom(),
        "{card:?} {pane:?}"
    );
    // Past the last is the first, and back again.
    cx.simulate_keystrokes("f6");
    assert!(card_has_keys(&view, 3, cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("do 3 of d, x and n?");
    assert_eq!(words_on(&view, 3, cx), "do 3 of d, x and n?");
    assert_eq!(words_on(&view, 4, cx), "");
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("bead-a".into())));
    cx.simulate_keystrokes("escape");
    assert!(card_has_keys(&view, 3, cx));
    cx.simulate_keystrokes("shift-f6");
    assert!(card_has_keys(&view, 4, cx));
    cx.simulate_keystrokes("2 enter");
    wait(cx, "the answer", |_| {
        yard.asked("AnswerAsk") == [json!({"bead": "bead-a", "ask": 4, "option": 2, "actor": "jo"})]
    });
    // The other card's words are still its own.
    assert_eq!(words_on(&view, 3, cx), "do 3 of d, x and n?");
    if card_has_keys(&view, 4, cx) {
        cx.simulate_keystrokes("escape");
    }
    view.update_in(cx, |v, window, _| assert!(v.focus.is_focused(window)));
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("bead-a".into())));
}

/// What is typed on a card stands through another read of its bead, and
/// stays with its ask: another page opened over it, or the ask opened in
/// Decide, whose line has it, and it is on the card again after.
#[gpui::test]
fn a_page_s_words_stay_with_their_ask(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(3), queued(4)], "bead-a", cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    click_on(cx, "words bead-a 4");
    cx.simulate_input("keep these");
    let reads = yard.asked("Bead").len();
    yard.emit(&noted_on_the_links(21));
    wait(cx, "read again", |_| yard.asked("Bead").len() > reads);
    cx.run_until_parked();
    assert_eq!(words_on(&view, 4, cx), "keep these");
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Bead("bead-b".into()), window, cx)
    });
    cx.run_until_parked();
    to_page(&view, "bead-a", cx);
    assert_eq!(words_on(&view, 4, cx), "keep these");
    assert_eq!(words_on(&view, 3, cx), "");

    click_on(cx, "inline open bead-a 4");
    assert_eq!(current_ask_of(&view, cx), 4);
    assert_eq!(typed(&view, cx), "keep these");
    cx.simulate_keystrokes("i");
    cx.simulate_input(" too");
    to_page(&view, "bead-a", cx);
    assert_eq!(words_on(&view, 4, cx), "keep these too");
    assert_eq!(words_on(&view, 3, cx), "");
}

/// The note for a move, typed on the page of a bead whose moves the yard tells
/// for its page alone, stays with the bead too: another page opened over it, it
/// is in the line again once its moves are read.
#[gpui::test]
fn a_page_s_note_stays_with_its_bead(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let mut moves: Value = serde_json::from_str(&parked_board()).unwrap();
    let mut moves = moves["result"][0].take();
    moves["bead"] = json!("bead-a");
    yard.answer("Waiting", r#"{"result": []}"#);
    yard.answer("BeadMoves", r#"{"result": null}"#);
    let moves = json!({ "result": moves }).to_string();
    yard.answer_for("BeadMoves", "bead", "bead-a", &moves);
    let bead = json!({"result": {"id": "bead-a", "title": "Move the links",
        "stage": "triage", "labels": [], "notes": [], "asks": []}});
    yard.answer_for("Bead", "bead", "bead-a", &bead.to_string());
    let (view, cx) = page_of(&yard, &[], "bead-a", cx);
    wait(cx, "the moves", |cx| drawn(cx, "waiting move bead-a 2"));
    cx.simulate_keystrokes("2 i");
    cx.simulate_input("page 2 fails the check");
    assert_eq!(typed(&view, cx), "page 2 fails the check");
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Bead("bead-b".into()), window, cx)
    });
    cx.run_until_parked();
    assert_eq!(typed(&view, cx), "");
    to_page(&view, "bead-a", cx);
    wait(cx, "the note again", |cx| {
        typed(&view, cx) == "page 2 fails the check"
    });
}

/// Words on a card in a letter stay with its ask as another conversation
/// opens, and none of them goes to a line that writes mail.
#[gpui::test]
fn a_letter_s_card_keeps_its_words(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(4)]));
    yard.answer("Bead", &bead_three());
    let mail = "after ask 2 comes ask 4";
    mails(&yard, &[mail]);
    let (view, cx) = opened(&yard, &[mail], cx);
    let there = "words bead-a 4";
    wait(cx, "the card", |cx| drawn(cx, there));
    cx.simulate_input("a letter begun");
    click_on(cx, there);
    cx.simulate_input("not on Friday");
    let row = |name: &str| Selected::Conversation(name.into());
    view.update_in(cx, |v, window, cx| v.select(row("assembly"), window, cx));
    cx.run_until_parked();
    assert_eq!(typed(&view, cx), "");
    view.update_in(cx, |v, window, cx| v.select(row("yardmaster"), window, cx));
    wait(cx, "the card again", |cx| drawn(cx, there));
    assert_eq!(typed(&view, cx), "a letter begun");
    assert_eq!(words_on(&view, 4, cx), "not on Friday");
}

/// Words that went with an answer are kept for nothing: not where the page
/// was left while they were with the yard, and not where the answer to them
/// was lost and the queue says the yard has it. What it refused is there.
#[gpui::test]
fn words_the_yard_took_are_kept_with_no_ask(cx: &mut TestAppContext) {
    let kept = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.ask_words.get(&("bead-a".to_string(), 4)).cloned()
        })
    };
    let typed_on = |cx: &mut VisualTestContext| {
        click_on(cx, "words bead-a 4");
        cx.simulate_input("not on Friday");
        click_on(cx, "pick bead-a 4 2");
    };
    let taken = json!({"result": {"open": [], "decided": [{
        "bead": "bead-a", "bead_title": "Move the links", "ask": 4,
        "question": "q", "asker": "yardmaster",
        "since": "2026-10-10T11:00:00Z", "state": "answered", "option": 2,
        "option_label": "wait", "words": "not on Friday", "by": "jo",
    }]}})
    .to_string();
    for (said, stays) in [
        ("{}", false),
        (r#"{"error":{"code":"error","message":"not now"}}"#, true),
    ] {
        let yard = Yard::start();
        let (view, cx) = page_of(&yard, &[queued(4)], "bead-a", cx);
        yard.answer("AnswerAsk", said);
        typed_on(cx);
        if !stays {
            yard.answer("UserAsks", &taken);
        }
        // Another page is opened before the yard has said a word.
        view.update_in(cx, |v, window, cx| {
            v.answer_inline("bead-a".into(), 4, cx);
            v.select(Selected::Bead("bead-b".into()), window, cx);
            let at = ("bead-a".to_string(), 4);
            assert_eq!(
                v.ask_words.get(&at).map(String::as_str),
                Some("not on Friday")
            );
        });
        wait(cx, "what the yard said", |cx| {
            view.read_with(cx, |v, _| {
                let model = v.model.as_ref().unwrap();
                model.writing("bead-a", 4).is_none()
            })
        });
        assert_eq!(yard.asked("AnswerAsk").len(), 1);
        let left = stays.then_some("not on Friday");
        assert_eq!(kept(&view, cx).as_deref(), left, "{said}");
    }

    // The answer lost: the words stand until the queue says it was taken.
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(4)], "bead-a", cx);
    yard.answer_nothing("AnswerAsk");
    typed_on(cx);
    yard.answer("UserAsks", &taken);
    click_on(cx, "send bead-a 4");
    wait(cx, "the queue's word", |cx| {
        !drawn(cx, "inline card bead-a 4")
    });
    cx.run_until_parked();
    assert_eq!(kept(&view, cx), None);
    assert!(!notice(&view, cx).contains("kept with it"));
}

/// A question answered on the phone while words are typed on its card in the
/// page goes with them: the notice says where they are, and leads there.
#[gpui::test]
fn a_page_s_card_answered_elsewhere_says_where_its_words_are(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(3), queued(4)], "bead-a", cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    click_on(cx, "words bead-a 4");
    cx.simulate_input("keep these");
    let mut answered = queued(4);
    answered["state"] = json!("answered");
    answered["option"] = json!(2);
    let after = json!({"result": {"open": [queued(3)], "decided": [answered]}});
    serves_open_asks(&yard, &after.to_string());
    yard.emit(&noted_on_the_links(21));
    wait(cx, "the notice", |cx| {
        notice(&view, cx).contains("kept with it")
    });
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("bead-a".into())));
    click_on(cx, "toast show");
    wait(cx, "its card", |cx| {
        open_row(&view, cx) == Some(Selected::Decided("bead-a".into(), 4))
    });
    assert_eq!(typed(&view, cx), "keep these");
}

/// A decline that was begun in Decide waits for its words while its card stands
/// on the page or in a letter, and the question is answered on the phone: the
/// notice says where the words are, and leads there. With none typed there is
/// nothing to say.
#[gpui::test]
fn a_decline_that_waits_in_place_says_where_its_words_are_once_answered(cx: &mut TestAppContext) {
    for (letter, said) in [
        (false, "not mine to take"),
        (true, "not mine to take"),
        (false, ""),
    ] {
        let yard = Yard::start();
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &queue(&[queued(3), queued(4)]));
        yard.answer("Bead", &bead_three());
        let mail = "after ask 2 comes ask 4";
        mails(&yard, &[mail]);
        let (view, cx) = opened(&yard, &[mail], cx);
        cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
        let place = open_row(&view, cx).unwrap();
        to_page(&view, "bead-a", cx);
        begins_in_decide(&view, ("bead-a", 4), said, cx);
        match letter {
            false => to_page(&view, "bead-a", cx),
            true => view.update_in(cx, |v, window, cx| v.select(place, window, cx)),
        }
        wait(cx, "the card", |cx| drawn(cx, "inline declining bead-a 4"));
        let mut answered = queued(4);
        (answered["state"], answered["option"]) = (json!("answered"), json!(2));
        let after = json!({"result": {"open": [queued(3)], "decided": [answered]}});
        serves_open_asks(&yard, &after.to_string());
        yard.emit(&noted_on_the_links(21));
        wait(cx, "the card gone", |cx| !drawn(cx, "inline card bead-a 4"));
        cx.run_until_parked();
        if said.is_empty() {
            assert!(!notice(&view, cx).contains("kept with it"));
            continue;
        }
        assert!(notice(&view, cx).contains("kept with it"), "{letter}");
        click_on(cx, "toast show");
        wait(cx, "its card", |cx| {
            open_row(&view, cx) == Some(Selected::Decided("bead-a".into(), 4))
        });
        assert_eq!(typed(&view, cx), said);
    }
}

/// Opens the card of an ask in Decide from its bead's page, and begins to
/// decline it in the words `said`.
fn begins_in_decide(
    view: &Entity<Footplate>,
    (bead, ask): (&str, u64),
    said: &str,
    cx: &mut VisualTestContext,
) {
    click_on(cx, &format!("inline open {bead} {ask}"));
    wait(cx, "the card", |cx| {
        drawn(cx, &format!("decline {bead} {ask}"))
    });
    begins(view, said, cx);
}

/// A command is approved on its page after a decline of it was begun in Decide
/// and left: what its run came to is said, and nothing of the words that were
/// typed for the decline, which are kept with it.
#[gpui::test]
fn an_approval_in_place_is_said_over_the_words_of_a_decline_that_was_left(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued_run("", false)]));
    yard.answer("Bead", &bead_run_about("Take more mail from airy?", &[]));
    yard.answer("ApproveAsk", r#"{"result": {"result": "done"}}"#);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    to_page(&view, "bead-s", cx);
    begins_in_decide(&view, ("bead-s", 7), "not this week", cx);
    cx.simulate_keystrokes("escape");
    to_page(&view, "bead-s", cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.ask_words[&("bead-s".to_string(), 7)], "not this week")
    });
    let after = json!({"result": {"open": [], "decided": [queued_run("approved", true)]}});
    yard.answer("UserAsks", &after.to_string());
    click_on(cx, "approve bead-s 7");
    wait(cx, "the card gone", |cx| !drawn(cx, "inline card bead-s 7"));
    cx.run_until_parked();
    let said = notice(&view, cx);
    assert!(said.starts_with("approved, ran"), "{said}");
}

/// The answer given on a card in the page or in a letter got no reply, and the
/// question was answered with another option meanwhile: the notice says where
/// the words of the one that did not count are, as for a card of Decide.
#[gpui::test]
fn an_answer_in_place_that_did_not_count_says_where_its_words_are(cx: &mut TestAppContext) {
    for letter in [false, true] {
        let yard = Yard::start();
        let (view, cx) = match letter {
            false => page_of(&yard, &[queued(4)], "bead-a", cx),
            true => {
                a_yard_of_jo(&yard);
                yard.answer("UserAsks", &queue(&[queued(4)]));
                yard.answer("Bead", &bead_three());
                let mail = "after ask 2 comes ask 4";
                mails(&yard, &[mail]);
                let (view, cx) = opened(&yard, &[mail], cx);
                wait(cx, "the card", |cx| drawn(cx, "words bead-a 4"));
                cx.simulate_input("a letter begun");
                (view, cx)
            }
        };
        click_on(cx, "words bead-a 4");
        cx.simulate_input("not on Friday");
        click_on(cx, "pick bead-a 4 2");
        let mut answered = queued(4);
        (answered["state"], answered["option"]) = (json!("answered"), json!(1));
        let after = json!({"result": {"open": [], "decided": [answered]}});
        serves_open_asks(&yard, &after.to_string());
        yard.answer_nothing("AnswerAsk");
        click_on(cx, "send bead-a 4");
        wait(cx, "the notice", |cx| {
            notice(&view, cx).contains("kept with it")
        });
        assert!(!drawn(cx, "inline card bead-a 4"), "letter: {letter}");
        let line = if letter { "a letter begun" } else { "" };
        assert_eq!(typed(&view, cx), line);
        view.read_with(cx, |v, _| {
            assert_eq!(v.ask_words[&("bead-a".to_string(), 4)], "not on Friday")
        });
        assert_eq!(yard.asked("AnswerAsk").len(), 1);
    }
}

/// A move that needs a note, pressed on a page taller than its window, has
/// the line it is typed in brought into view.
#[gpui::test]
fn a_move_s_note_is_typed_in_view_on_a_tall_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_page(&view, "bead-p", cx);
    wait(cx, "the moves", |cx| drawn(cx, "waiting move bead-p 2"));
    cx.simulate_resize(gpui::size(px(624.), px(300.)));
    cx.run_until_parked();
    cx.simulate_keystrokes("i");
    frames(cx);
    let note = bounds_now(cx, "waiting note bead-p");
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    assert!(
        note.top() >= pane.top() && note.bottom() <= pane.bottom(),
        "{note:?} {pane:?}"
    );
    cx.simulate_input("page 2 fails");
    assert_eq!(typed(&view, cx), "page 2 fails");
}

/// The yard's refusal stands on the card it was made on, whole.
#[gpui::test]
fn a_refused_answer_is_said_on_the_page_s_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_, cx) = page_of(&yard, &[queued(4)], "bead-a", cx);
    yard.answer(
        "AnswerAsk",
        r#"{"error":{"code":"error","message":"the ask was taken back"}}"#,
    );
    click_on(cx, "pick bead-a 4 1");
    click_on(cx, "send bead-a 4");
    wait(cx, "the refusal", |cx| drawn(cx, "refused bead-a 4"));
    assert!(drawn(cx, "inline card bead-a 4"));
    reads_as_body(cx, "refused bead-a 4");
}

/// A run that carries weight is approved on the page as in a conversation:
/// Return approves nothing, the number has to be typed back, and only the
/// run's own key sends it.
#[gpui::test]
fn a_run_on_the_page_needs_its_number_and_its_own_key(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut run = queued_run("", false);
    run["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
    yard.answer("UserAsks", &queue(&[run]));
    yard.answer("Bead", &bead_run_about("Take more mail from airy?", &[]));
    yard.answer(
        "ApproveAsk",
        r#"{"error":{"code":"error","message":"try again"}}"#,
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    to_page(&view, "bead-s", cx);
    for said in [
        "run command bead-s 7",
        "weight bead-s 7 0",
        "typeback bead-s 7",
    ] {
        assert!(drawn(cx, said), "{said}");
    }
    cx.simulate_keystrokes("f6 enter secondary-enter");
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
    cx.simulate_keystrokes("t");
    cx.simulate_input("7");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
    cx.simulate_keystrokes("escape secondary-enter");
    wait(cx, "the approval", |_| {
        yard.asked("ApproveAsk") == [weighed_approval(&yard)]
    });
}

/// A run's button names its key only while the key approves: with the keys in
/// its card, and not from beside it. A weighty one waits for its number: a
/// press before it does nothing and says no fault, and with the number the
/// press approves.
#[gpui::test]
fn a_run_s_button_says_when_it_and_its_key_approve(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut run = queued_run("", false);
    run["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
    yard.answer("UserAsks", &queue(&[run]));
    yard.answer("Bead", &bead_run_about("Take more mail from airy?", &[]));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    to_page(&view, "bead-s", cx);
    assert!(!drawn(cx, "approve bead-s 7 key"));
    cx.simulate_keystrokes("f6");
    assert!(drawn(cx, "approve bead-s 7 key"));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "approve bead-s 7 key"));

    click_on(cx, "approve bead-s 7");
    cx.run_until_parked();
    assert_eq!(notice(&view, cx), "");
    assert!(yard.asked("ApproveAsk").is_empty());
    cx.simulate_keystrokes("f6 t");
    cx.simulate_input("7");
    click_on(cx, "approve bead-s 7");
    wait(cx, "the approval", |_| {
        yard.asked("ApproveAsk") == [weighed_approval(&yard)]
    });
}

/// A secret and a sign-in code are answered in Decide alone, and so is
/// every ask in the drawer: each has a card that opens it there.
#[gpui::test]
fn what_a_page_s_card_may_not_take_opens_in_decide(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let mut secret = queued(3);
    secret["secret"] = json!({"line": "TOKEN for api"});
    let mut code = queued(5);
    code["shows_code"] = json!(true);
    let (view, cx) = page_of(&yard, &[secret, queued(4), code], "bead-a", cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    for ask in [3, 5] {
        assert!(drawn(cx, &format!("open card bead-a {ask}")), "{ask}");
        assert!(!drawn(cx, &format!("inline card bead-a {ask}")), "{ask}");
    }
    assert!(drawn(cx, "inline card bead-a 4"));
    click_on(cx, "open card bead-a 5");
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-a".into()))
    );
    assert_eq!(current_ask_of(&view, cx), 5);

    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Conversation("yardmaster".into()), window, cx);
        v.open_bead("bead-a".into(), window, cx);
    });
    wait(cx, "the drawer", |cx| drawn(cx, "bead asks bead-a"));
    assert!(drawn(cx, "open card bead-a 4"));
    assert!(!drawn(cx, "bead back"));
    click_on(cx, "open card bead-a 4");
    assert_eq!(current_ask_of(&view, cx), 4);
}

/// Presses `door` on a page opened from a conversation, or with none opens
/// the ask in Decide straight from the conversation, and has the queue read
/// again with one ask more: what was opened, and what is open after.
fn led_to(door: Option<&str>, cx: &mut TestAppContext) -> [Option<Selected>; 2] {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(4)], "bead-a", cx);
    match door {
        Some(door) => click_on(cx, door),
        None => view.update_in(cx, |v, window, cx| {
            v.set_mode(Mode::Chat, window, cx);
            v.open_inline("bead-a", 4, window, cx);
        }),
    }
    let opened = open_row(&view, cx);
    yard.answer("UserAsks", &queue(&[queued(4), queued(5)]));
    yard.emit(&noted_on_the_links(21));
    wait(cx, "the queue read again", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().bead_open_asks("bead-a").len() == 2
        })
    });
    [opened, open_row(&view, cx)]
}

/// The list a page's way back opens stays open when the yard is read again,
/// where the page itself was opened from a mail.
#[gpui::test]
fn the_way_back_from_a_page_is_not_undone_by_the_next_read(cx: &mut TestAppContext) {
    let there = Some(Selected::Conversation("yardmaster".into()));
    assert_eq!(led_to(Some("bead back"), cx), [there.clone(), there]);
    let there = Some(Selected::Arrivals);
    assert_eq!(led_to(Some("row arrivals"), cx), [there.clone(), there]);
}

/// Where the way back from the open bead's page leads, and its name.
fn back_of(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (Selected, String) {
    view.read_with(cx, |v, _| {
        let model = v.model.as_ref().unwrap();
        let back = model.bead_opened_from();
        let name = bead_back_name(&back, model.departures());
        (back, name)
    })
}

/// A page opened from a mail leads back to that mail, where it stood, and
/// so does a page opened from that page. One opened from a card of Decide
/// leads back to the card, or once that is answered to the page's own row.
#[gpui::test]
fn a_page_leads_back_to_the_mail_or_the_card_it_was_opened_from(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(4)]));
    yard.answer("Bead", &bead_three());
    long_conversation(&yard, 120);
    let (view, cx) = opened_on(&yard, 50, cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(800.)));
    frames(cx);
    view.read_with(cx, |v, _| v.mail.scroll_by(px(-300.)));
    frames(cx);
    let stood = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let top = v.mail.logical_scroll_top();
            (top.item_ix, top.offset_in_item)
        })
    };
    let before = stood(cx);
    let mail = Selected::Conversation("yardmaster".into());
    for bead in ["bead-a", "bead-b"] {
        // No drawer fits, so the bead a mail names opens as a page.
        view.update_in(cx, |v, window, cx| v.open_bead(bead.into(), window, cx));
        wait(cx, "the page", |cx| {
            open_row(&view, cx) == Some(Selected::Bead(bead.into())) && drawn(cx, "bead back")
        });
        assert_eq!(back_of(&view, cx), (mail.clone(), "yardmaster".into()));
    }
    click_on(cx, "bead back");
    frames(cx);
    assert_eq!(open_row(&view, cx), Some(mail));
    assert_eq!(stood(cx), before);

    let card = Selected::Decision("bead-a".into());
    view.update_in(cx, |v, window, cx| {
        v.set_mode(Mode::Decisions, window, cx);
        v.select(card.clone(), window, cx);
        v.open_bead("bead-a".into(), window, cx);
    });
    wait(cx, "the page", |cx| drawn(cx, "bead page"));
    assert_eq!(back_of(&view, cx), (card, "Decide".into()));
    yard.answer("UserAsks", &queue(&[]));
    yard.emit(&noted_on_the_links(121));
    wait(cx, "the card gone", |cx| {
        back_of(&view, cx) == (Selected::Arrivals, "All Depots".into())
    });
}

/// The yard's notices and a card that is dealt with are led back to as well,
/// the card in the list it was opened from.
#[gpui::test]
fn a_page_leads_back_to_the_notices_and_to_a_card_dealt_with(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut aside = queued(4);
    aside["state"] = json!("put aside");
    aside["by"] = json!("jo");
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [], "decided": [aside]}}).to_string(),
    );
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let page_from = |from: &Selected, name: &str, cx: &mut VisualTestContext| {
        assert_eq!(open_row(&view, cx).as_ref(), Some(from));
        to_page(&view, "bead-a", cx);
        assert_eq!(back_of(&view, cx), (from.clone(), name.to_string()));
        click_on(cx, "bead back");
        cx.run_until_parked();
        assert_eq!(open_row(&view, cx).as_ref(), Some(from));
        assert!(!drawn(cx, "bead page"));
    };
    view.update_in(cx, |v, window, cx| v.select(Selected::Yard, window, cx));
    page_from(&Selected::Yard, "Yard Notices", cx);

    wait(cx, "what is dealt with", |cx| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().put_aside().len() == 1)
    });
    view.update_in(cx, |v, window, cx| {
        v.open_answer("bead-a".into(), 4, window, cx);
    });
    cx.run_until_parked();
    page_from(&Selected::Decided("bead-a".into(), 4), "Decide", cx);
    let section = view.read_with(cx, |v, _| v.decide_section);
    assert_eq!(section, super::decide::DecideSection::Aside);
}

/// Before a yard is taken off the list the question says that what is
/// written for it goes, and the words on a card in a letter or on a page are
/// written for it as the line's are.
#[gpui::test]
fn words_on_a_card_are_counted_before_a_yard_goes(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(4)], "bead-a", cx);
    let unsent =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, cx| v.holds_unsent(&v.yard, cx));
    assert!(!unsent(cx));
    click_on(cx, "words bead-a 4");
    cx.simulate_input("not on Friday");
    assert!(unsent(cx));
}

/// So does the ask that its card opened in Decide, and one that a letter's
/// card did, for as long as it is open.
#[gpui::test]
fn an_ask_opened_from_a_page_stays_open_in_decide(cx: &mut TestAppContext) {
    let there = Some(Selected::Decision("bead-a".into()));
    assert_eq!(led_to(None, cx), [there.clone(), there.clone()]);
    assert_eq!(
        led_to(Some("inline open bead-a 4"), cx),
        [there.clone(), there]
    );
}

/// The page's head stands with its way back before the bead is read and at
/// every width of the window, and the title under it is never cut.
#[gpui::test]
fn a_page_has_its_way_back_at_every_width(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(4)], "bead-a", cx);
    for (w, h) in [(1280., 860.), (960., 640.), (624., 418.)] {
        cx.simulate_resize(gpui::size(px(w), px(h)));
        cx.run_until_parked();
        for part in ["bead back", "bead title bead-a", "bead page"] {
            let at = bounds_of(cx, part);
            assert!(at.left() >= px(0.) && at.right() <= px(w), "{part} at {w}");
        }
    }
    yard.answer_for(
        "Bead",
        "bead",
        "bead-lost",
        r#"{"error":{"code":"error","message":"no bead bead-lost"}}"#,
    );
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Bead("bead-lost".into()), window, cx)
    });
    cx.run_until_parked();
    assert!(!drawn(cx, "bead page"));
    click_on(cx, "bead back");
    assert_ne!(
        open_row(&view, cx),
        Some(Selected::Bead("bead-lost".into()))
    );
}

/// A note whose pages the browser cannot reach says so once, with the way
/// to set the address, as a page in a mail does.
#[gpui::test]
fn a_note_s_pages_have_the_way_to_set_the_web_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Bead", &bead_three_with_note("two pages", 2));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    set_view(&view, cx, &view_refused());
    to_page(&view, "bead-a", cx);
    wait(cx, "the view refused", |cx| {
        view_answered(&view, cx) == Some(Reach::Refused)
    });
    let note = view.read_with(cx, |v, _| {
        let m = v.model.as_ref().unwrap();
        m.arrival_detail("bead-a").unwrap().notes.len() - 1
    });
    assert!(drawn(cx, &format!("note view refused {note}")));
    click_on(cx, &format!("note address {note}"));
    cx.run_until_parked();
    assert!(drawn(cx, "agents content"));
}

/// A card scrolls its page only as far as it has to: not at all in view,
/// whole where it fits, and from its top where it is taller than the view.
#[test]
fn a_card_is_brought_into_view_and_no_further() {
    let view = gpui::Bounds::new(gpui::point(px(0.), px(50.)), gpui::size(px(600.), px(400.)));
    let card = |top: f32, h: f32| {
        gpui::Bounds::new(gpui::point(px(0.), px(top)), gpui::size(px(500.), px(h)))
    };
    assert_eq!(reveal_by(view, card(60., 100.)), px(0.));
    assert_eq!(reveal_by(view, card(10., 100.)), px(40.));
    assert_eq!(reveal_by(view, card(400., 100.)), px(-50.));
    assert_eq!(reveal_by(view, card(300., 500.)), px(-250.));
}

#[test]
fn a_time_no_one_expects_is_not_said() {
    assert_eq!(
        arrives("5h\u{2013}8h").as_deref(),
        Some("arrives 5h\u{2013}8h")
    );
    assert_eq!(arrives("\u{2014}"), None);
    assert_eq!(arrives(""), None);
}

/// The crew's newest note stands over the body where it would not be met
/// right under it: under a long body, or behind a newer note.
#[gpui::test]
fn the_crew_s_note_leads_where_it_is_not_met_at_once(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[], "bead-a", cx);
    let mut detail = view.read_with(cx, |v, _| {
        let m = v.model.as_ref().unwrap();
        m.arrival_detail("bead-a").unwrap()
    });
    let note = |author: &str, at: &str| CardNote {
        author: author.into(),
        at: at.into(),
        text: "still late".into(),
        files: Vec::new(),
    };
    let crew = CrewNote {
        author: "yardmaster".into(),
        line: "still late".into(),
        at: "2026-10-10T11:30:00Z".into(),
    };
    detail.body = "One line.".into();
    detail.notes = vec![
        note("assembly", "2026-10-10T10:30:00Z"),
        note(&crew.author, &crew.at),
    ];
    assert!(!crew_note_leads(&detail.body, &detail.notes, &crew));
    detail.body = "a line\n".repeat(60);
    assert!(crew_note_leads(&detail.body, &detail.notes, &crew));
    detail.body = "One line.".into();
    detail.notes.push(note("jo", "2026-10-10T12:30:00Z"));
    assert!(crew_note_leads(&detail.body, &detail.notes, &crew));
}

/// The Return that answers a card in a conversation, made twice or held, does
/// not send what the person had begun to write beside it.
#[gpui::test]
fn a_second_return_on_a_card_sends_no_draft(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(4)]));
    yard.answer("Bead", &bead_three());
    yard.answer("AnswerAsk", "{}");
    yard.answer("Mail", "{}");
    let mail = "ask 4 waits for you";
    mails(&yard, &[mail]);
    let (view, cx) = opened(&yard, &[mail], cx);
    wait(cx, "the card", |cx| {
        has_bead(&view, cx, "bead-a") && drawn(cx, "inline card bead-a 4")
    });
    cx.simulate_input("keep this draft");
    let clock = hold_cards(&view, cx);
    let mut done = queued(4);
    done["state"] = json!("answered");
    done["option"] = json!(1);
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [], "decided": [done]}}).to_string(),
    );
    cx.simulate_keystrokes("f6 1 enter");
    let_go(cx, "enter");
    wait(cx, "the answer", |cx| {
        !yard.asked("AnswerAsk").is_empty() && !drawn(cx, "inline card bead-a 4")
    });
    assert!(view.update_in(cx, |v, window, cx| {
        v.line.focus_handle(cx).is_focused(window)
    }));
    later(&clock, 300);
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    cx.run_until_parked();
    assert!(yard.asked("Mail").is_empty());
    assert_eq!(typed(&view, cx), "keep this draft");
    later(&clock, 600);
    cx.simulate_keystrokes("enter");
    wait(cx, "the mail", |_| !yard.asked("Mail").is_empty());
}

/// A command longer than the view is shown from its start to its end before
/// its key approves it, in a conversation and on its bead's page as in
/// Decide: also where the card was taken by its lower end, at which a
/// conversation stands as it opens.
#[gpui::test]
fn a_long_command_is_shown_in_place_before_it_is_approved(cx: &mut TestAppContext) {
    for (page, pressed) in [(false, false), (false, true), (true, false)] {
        let at = format!("page: {page}, pressed: {pressed}");
        let yard = Yard::start();
        a_long_command(&yard, "open");
        yard.answer("ApproveAsk", "{}");
        let mail = "ask 7 waits for you";
        mails(&yard, &[mail]);
        let (view, cx) = opened(&yard, &[mail], cx);
        cx.simulate_resize(gpui::size(px(960.), px(640.)));
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
        if page {
            to_page(&view, "bead-s", cx);
        }
        let (card, run) = ("inline card bead-s 7", "run bead-s 7");
        wait(cx, "the command", |cx| drawn(cx, run));
        match pressed {
            true => {
                let low = bounds_of(cx, card).bottom_left() + gpui::point(px(6.), px(-6.));
                cx.simulate_click(low, gpui::Modifiers::none());
            }
            false => cx.simulate_keystrokes("f6"),
        }
        let pane = |cx: &mut VisualTestContext| {
            view.read_with(cx, |v, _| match page {
                true => v.decision.bounds(),
                false => v.mail.viewport_bounds(),
            })
        };
        let (mut presses, mut started) = (0, false);
        loop {
            let (now, pane) = (bounds_of(cx, run), pane(cx));
            started |= now.top() >= pane.top() && now.top() < pane.bottom();
            if started && now.bottom() <= pane.bottom() {
                break;
            }
            cx.simulate_keystrokes("secondary-enter");
            cx.run_until_parked();
            assert!(yard.asked("ApproveAsk").is_empty(), "{at}");
            assert_ne!(bounds_of(cx, run), now, "it goes on, {at}");
            presses += 1;
            assert!(presses < 60, "{at}");
        }
        assert!(presses > 1, "{at}");
        cx.simulate_keystrokes("secondary-enter");
        wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
    }
}

/// The window on a long command, in a conversation or on its bead's page, moved
/// to its end: the card's button is in view, and the command's start is not.
/// `about` says more of the ask, to the yard, before it is read.
pub(super) fn at_the_end_of_a_long_command<'a>(
    page: bool,
    yard: &Yard,
    about: impl FnOnce(&Yard),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_long_command(yard, "open");
    about(yard);
    yard.answer("ApproveAsk", "{}");
    let mail = "ask 7 waits for you";
    mails(yard, &[mail]);
    let (view, cx) = opened(yard, &[mail], cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
    if page {
        to_page(&view, "bead-s", cx);
    }
    to_end(page, &view, cx);
    (view, cx)
}

/// The pane, or the conversation, at its end.
pub(super) fn to_end(page: bool, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    for _ in 0..3 {
        view.update(cx, |v, cx| {
            match page {
                true => {
                    let end = gpui::point(px(0.), -v.decision.max_offset().y);
                    v.decision.set_offset(end);
                }
                false => v.mail.scroll_to_end(),
            }
            cx.notify();
        });
        cx.run_until_parked();
        next_frame(cx);
        cx.run_until_parked();
    }
}

pub(super) const SHOWS: &str = "show command bead-s 7";
pub(super) const APPROVES: &str = "approve bead-s 7";

/// The button of a command whose start was not in view leads there and
/// approves nothing, with the pointer as with the key, and a press made twice
/// on it does not either. Read to its end from there the button approves.
#[gpui::test]
fn a_press_in_place_shows_a_long_command_before_it_approves_it(cx: &mut TestAppContext) {
    for page in [false, true] {
        let yard = Yard::start();
        let (view, cx) = at_the_end_of_a_long_command(page, &yard, |_| (), cx);
        let clock = hold_cards(&view, cx);
        assert!(drawn(cx, SHOWS) && !drawn(cx, APPROVES), "page: {page}");
        let pane = view.read_with(cx, |v, _| match page {
            true => v.decision.bounds(),
            false => v.mail.viewport_bounds(),
        });
        let run = "run bead-s 7";
        assert!(bounds_of(cx, run).top() < pane.top(), "page: {page}");
        click_on(cx, SHOWS);
        cx.run_until_parked();
        let start = bounds_of(cx, run).top();
        assert!(start >= pane.top() && start < pane.top() + px(60.));
        assert!(yard.asked("ApproveAsk").is_empty(), "page: {page}");

        // Read on to its end, the button approves: not by the press that comes
        // as it turns, long after the one that led to the start.
        later(&clock, 2_000);
        to_end(page, &view, cx);
        assert!(drawn(cx, APPROVES) && !drawn(cx, SHOWS), "page: {page}");
        click_on(cx, APPROVES);
        cx.run_until_parked();
        assert!(yard.asked("ApproveAsk").is_empty(), "page: {page}");
        later(&clock, 600);
        click_on(cx, APPROVES);
        wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
        assert_eq!(yard.asked("ApproveAsk").len(), 1);
    }
}

/// A conversation that opens at the end of a long command and stands still says
/// Show Command by itself: nothing else has to draw it again.
#[gpui::test]
fn a_command_out_of_view_is_offered_no_approval_as_it_opens(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_long_command(&yard, "open");
    let mail = "ask 7 waits for you";
    mails(&yard, &[mail]);
    let (view, cx) = opened(&yard, &[mail], cx);
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
    cx.run_until_parked();
    let frame = |cx: &mut VisualTestContext| {
        next_frame(cx);
        cx.run_until_parked();
    };
    // What the last frame drew: `drawn` draws one of its own.
    let shot = |cx: &mut VisualTestContext| {
        (
            cx.debug_bounds(SHOWS).is_some(),
            cx.debug_bounds(APPROVES).is_some(),
        )
    };
    for _ in 0..4 {
        frame(cx);
    }
    assert_eq!(shot(cx), (true, false));
    // Nor does the end alone, scrolled to in one step, change what it says; the
    // start, and then the end, do.
    let scrolls = |cx: &mut VisualTestContext, by: f32| {
        let at = view.read_with(cx, |v, _| v.mail.viewport_bounds().center());
        cx.simulate_event(gpui::ScrollEvent {
            position: at,
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(by))),
            ..Default::default()
        });
        frame(cx);
        frame(cx);
    };
    scrolls(cx, -40_000.);
    assert_eq!(shot(cx), (true, false));
    let run = "run bead-s 7";
    let top = view.read_with(cx, |v, _| v.mail.viewport_bounds().top());
    let up = top - bounds_of(cx, run).top() + px(20.);
    scrolls(cx, f32::from(up));
    scrolls(cx, -40_000.);
    assert_eq!(shot(cx), (false, true));
}

/// F6 leads to a card out of view by its end, and lays the conversation out
/// twice for it in one frame: what stood in view in the first of the two was
/// never seen, so neither the key nor the button approves the command.
#[gpui::test]
fn a_command_led_to_by_its_end_is_not_read_yet(cx: &mut TestAppContext) {
    for back in [false, true] {
        let yard = Yard::start();
        a_long_command(&yard, "open");
        let mut bead: Value =
            serde_json::from_str(&bead_run_about("Take more mail from airy?", &["it asks."]))
                .unwrap();
        bead["result"]["asks"][0]["run"]["command"] = json!(long_command());
        yard.answer("Bead", &bead.to_string());
        yard.answer("ApproveAsk", "{}");
        let after = ["A line of a letter that came after it."; 30].join("\n\n");
        let texts = ["ask 7 waits for you", after.as_str(), after.as_str()];
        mails(&yard, &texts);
        let (view, cx) = opened(&yard, &texts, cx);
        cx.simulate_resize(gpui::size(px(960.), px(640.)));
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
        to_end(false, &view, cx);
        assert!(!drawn(cx, SHOWS) && !drawn(cx, APPROVES), "out of view");
        cx.simulate_keystrokes(if back { "shift-f6" } else { "f6" });
        cx.run_until_parked();
        let pane = view.read_with(cx, |v, _| v.mail.viewport_bounds());
        let run = bounds_of(cx, "run bead-s 7");
        assert!(run.top() < pane.top() && run.bottom() <= pane.bottom());
        for _ in 0..3 {
            next_frame(cx);
            cx.run_until_parked();
        }
        assert!(drawn(cx, SHOWS) && !drawn(cx, APPROVES), "back: {back}");
        cx.simulate_keystrokes("secondary-enter");
        cx.run_until_parked();
        assert!(yard.asked("ApproveAsk").is_empty(), "back: {back}");
        assert!(bounds_of(cx, "run bead-s 7").top() >= pane.top());
    }
}

/// The yard row, `high` in all, at two mails of the yard's own that name `ask`
/// of `bead`.
fn on_the_yard_row<'a>(
    yard: &Yard,
    (bead, ask): (&str, u64),
    high: f32,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let mail = |seq: u64, text: &str| {
        json!({"seq": seq, "at": "2026-10-08T09:31:00Z", "from": "yard", "to": "jo",
            "text": text, "read": true})
    };
    let mails = [
        mail(30, &format!("ask {ask} waits for you")),
        mail(31, &format!("ask {ask} waits still")),
    ];
    yard.converse("yard", mails.into());
    super::mails(yard, &["Hello."]);
    let (view, cx) = opened(yard, &["Hello."], cx);
    cx.simulate_resize(gpui::size(px(960.), px(high)));
    view.update_in(cx, |v, window, cx| v.select(Selected::Yard, window, cx));
    wait(cx, "the card", |cx| {
        drawn(cx, &format!("inline card {bead} {ask}"))
    });
    for _ in 0..3 {
        next_frame(cx);
        cx.run_until_parked();
    }
    (view, cx)
}

/// A card under a mail of Yard Notices is answered there as in a conversation:
/// a command in view by one press, a long one once it was shown, by the button
/// and by the keys F6 gives it.
#[gpui::test]
fn a_command_named_on_the_yard_row_is_approved_there(cx: &mut TestAppContext) {
    for (long, keys) in [(false, false), (false, true), (true, false), (true, true)] {
        let at = format!("long: {long}, keys: {keys}");
        let yard = Yard::start();
        match long {
            true => a_long_command(&yard, "open"),
            false => {
                a_yard_of_jo(&yard);
                yard.answer("UserAsks", &queue(&[queued_run("", false)]));
                yard.answer(
                    "Bead",
                    &bead_run_about("Take more mail from airy?", &["It asks."]),
                );
            }
        }
        yard.answer("ApproveAsk", "{}");
        let high = if long { 640. } else { 860. };
        let (view, cx) = on_the_yard_row(&yard, ("bead-s", 7), high, cx);
        let (row, run) = (
            |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.conversation.bounds()),
            "run bead-s 7",
        );
        if keys {
            cx.simulate_keystrokes("f6");
            cx.run_until_parked();
        }
        let mut presses = 0;
        while yard.asked("ApproveAsk").is_empty() {
            let (shows, approves) = (drawn(cx, SHOWS), drawn(cx, APPROVES));
            assert!(shows != approves, "{at}: one of the two after {presses}");
            assert!(long || approves, "{at}");
            match (keys, shows) {
                (true, _) => cx.simulate_keystrokes("secondary-enter"),
                (false, true) => click_on(cx, SHOWS),
                (false, false) => click_on(cx, APPROVES),
            }
            cx.run_until_parked();
            presses += 1;
            if presses == 1 && long {
                let (now, row) = (bounds_of(cx, run), row(cx));
                assert!(now.top() >= row.top() && now.top() < row.bottom(), "{at}");
            }
            for _ in 0..2 {
                next_frame(cx);
                cx.run_until_parked();
            }
            // The button is under the command: from its start a person scrolls
            // down to it, where the keys go on by themselves.
            if shows && !keys {
                view.update(cx, |v, cx| {
                    let end = gpui::point(px(0.), -v.conversation.max_offset().y);
                    v.conversation.set_offset(end);
                    cx.notify();
                });
                for _ in 0..2 {
                    next_frame(cx);
                    cx.run_until_parked();
                }
            }
            assert!(presses < 40, "{at}: it leads nowhere");
        }
        assert_eq!(long, presses > 1, "{at}");
        assert_eq!(yard.asked("ApproveAsk").len(), 1, "{at}");
    }
}

/// A question named there takes words with its pick, by its own field.
#[gpui::test]
fn a_question_named_on_the_yard_row_takes_words_there(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    yard.answer("AnswerAsk", "{}");
    let (_, cx) = on_the_yard_row(&yard, ("bead-a", 3), 860., cx);
    cx.simulate_keystrokes("f6 1 i");
    cx.simulate_input("as we said");
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
    let sent = yard.asked("AnswerAsk")[0].clone();
    assert_eq!(sent["option"], 1);
    assert_eq!(sent["words"], "as we said");
}

/// What is drawn under a sheet nobody has seen: a command that stood in view
/// there alone is shown before it is approved.
#[gpui::test]
fn a_command_drawn_under_a_sheet_is_not_read_yet(cx: &mut TestAppContext) {
    for hidden in [false, true] {
        let yard = Yard::start();
        a_long_command(&yard, "open");
        yard.answer("ApproveAsk", "{}");
        let mail = "ask 7 waits for you";
        mails(&yard, &[mail]);
        let (view, cx) = opened(&yard, &[mail], cx);
        view.update(cx, |v, cx| {
            v.show_keys = hidden;
            cx.notify();
        });
        cx.simulate_resize(gpui::size(px(1280.), px(4000.)));
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
        to_end(false, &view, cx);
        let (pane, run) = (
            view.read_with(cx, |v, _| v.mail.viewport_bounds()),
            bounds_of(cx, "run bead-s 7"),
        );
        assert!(run.top() > pane.top() && run.bottom() < pane.bottom());
        cx.simulate_resize(gpui::size(px(1280.), px(640.)));
        to_end(false, &view, cx);
        view.update(cx, |v, cx| {
            v.show_keys = false;
            cx.notify();
        });
        for _ in 0..3 {
            next_frame(cx);
            cx.run_until_parked();
        }
        assert_eq!(
            (drawn(cx, SHOWS), drawn(cx, APPROVES)),
            (hidden, !hidden),
            "hidden: {hidden}"
        );
        click_on(cx, if hidden { SHOWS } else { APPROVES });
        cx.run_until_parked();
        assert_eq!(yard.asked("ApproveAsk").is_empty(), hidden);
    }
}

/// The number of a weighty command typed back is no reading of it: neither the
/// approval's key in the number's field nor the button approves what was not in
/// view, and the number stays for the press that does.
#[gpui::test]
fn a_number_typed_in_place_approves_no_command_out_of_view(cx: &mut TestAppContext) {
    for page in [false, true] {
        let yard = Yard::start();
        let weighty = |yard: &Yard| {
            let mut run = queued_run_about("Take more mail from airy?", "", false);
            run["run"]["command"] = json!(long_command());
            run["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
            yard.answer("UserAsks", &queue(&[run]));
        };
        let (view, cx) = at_the_end_of_a_long_command(page, &yard, weighty, cx);
        assert!(drawn(cx, SHOWS) && !drawn(cx, APPROVES), "page: {page}");
        let number = |cx: &mut VisualTestContext| {
            view.read_with(cx, |v, cx| {
                let card = &v.inline_cards[&("bead-s".to_string(), 7)];
                card.number_typed(cx)
            })
        };
        click_on(cx, "typeback bead-s 7");
        cx.simulate_input("7");
        assert_eq!(number(cx), "7");
        cx.simulate_keystrokes("secondary-enter");
        cx.run_until_parked();
        assert!(yard.asked("ApproveAsk").is_empty(), "page: {page}");
        assert_eq!(number(cx), "7");
        // Its start stands in view for more than a frame.
        next_frame(cx);
        cx.run_until_parked();
        to_end(page, &view, cx);
        assert!(drawn(cx, APPROVES) && !drawn(cx, SHOWS), "page: {page}");
        click_on(cx, APPROVES);
        wait(cx, "the approval", |_| {
            yard.asked("ApproveAsk") == [weighed_approval(&yard)]
        });
    }
}

/// A command that was read, and that the yard has say another thing since, is
/// to be read again: in a conversation, on its bead's page and in Decide.
#[gpui::test]
fn a_command_that_changed_is_shown_again_before_it_is_approved(cx: &mut TestAppContext) {
    for place in ["conversation", "page", "decide"] {
        let yard = Yard::start();
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &queue(&[queued_run("", false)]));
        yard.answer("Bead", &bead_run_about("Take more mail from airy?", &[]));
        yard.answer("ApproveAsk", "{}");
        let mail = "ask 7 waits for you";
        mails(&yard, &[mail]);
        let (view, cx) = opened(&yard, &[mail], cx);
        cx.simulate_resize(gpui::size(px(960.), px(640.)));
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
        match place {
            "conversation" => to_end(false, &view, cx),
            "page" => to_page(&view, "bead-s", cx),
            _ => {
                to_decisions(&view, cx);
                wait(cx, "the decision", |cx| {
                    open_row(&view, cx) == Some(Selected::Decision("bead-s".into()))
                });
            }
        }
        let frames = |cx: &mut VisualTestContext| {
            for _ in 0..3 {
                next_frame(cx);
                cx.run_until_parked();
            }
        };
        frames(cx);
        assert!(drawn(cx, APPROVES) && !drawn(cx, SHOWS), "{place}");

        a_long_command(&yard, "open");
        yard.emit(
            &json!({"seq": 21, "kind": "noted", "actor": "yardmaster", "bead": "bead-s",
                "data": {"note": 21}, "at": "2026-10-10T12:00:00Z"})
            .to_string(),
        );
        let leads = match place {
            "decide" => "pinned show command bead-s 7",
            _ => SHOWS,
        };
        wait(cx, place, |cx| {
            frames(cx);
            drawn(cx, leads)
        });
        view.update(cx, |v, cx| match place {
            "decide" => v.approve(cx),
            _ => v.approve_inline("bead-s".into(), 7, cx),
        });
        cx.run_until_parked();
        assert!(yard.asked("ApproveAsk").is_empty(), "{place}");
    }
}

/// A command that is in view whole is approved by the first press, and its
/// button never says anything else.
#[gpui::test]
fn a_command_in_view_is_approved_in_place_by_one_press(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued_run("", false)]));
    yard.answer("Bead", &bead_run_about("Take more mail from airy?", &[]));
    yard.answer("ApproveAsk", "{}");
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    to_page(&view, "bead-s", cx);
    assert!(drawn(cx, APPROVES) && !drawn(cx, SHOWS));
    next_frame(cx);
    cx.run_until_parked();
    assert!(drawn(cx, APPROVES) && !drawn(cx, SHOWS));
    click_on(cx, APPROVES);
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}

/// A question that recommends nothing takes words with a pick alone on its
/// bead's page: with words and no pick its button stands as one that waits,
/// and neither it nor Return sends or loses them. The pick goes with them,
/// and what is written to the crew meanwhile stays its own.
#[gpui::test]
fn words_with_no_pick_wait_for_one_on_a_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(5), queued(6)]));
    // Beside it a question with no options, whose button waits for words.
    let mut bead: Value = serde_json::from_str(&bead_three()).unwrap();
    let mut words = bead["result"]["asks"][2].clone();
    (words["ask"], words["options"]) = (json!(6), json!([]));
    bead["result"]["asks"].as_array_mut().unwrap().push(words);
    yard.answer("Bead", &bead.to_string());
    for call in ["AnswerAsk", "AddNote"] {
        yard.answer(call, "{}");
    }
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let mail = Selected::Conversation("yardmaster".into());
    view.update_in(cx, |v, window, cx| v.select(mail.clone(), window, cx));
    cx.simulate_input("a letter begun");
    to_page(&view, "bead-a", cx);
    wait(cx, "both cards", |cx| {
        drawn(cx, "send bead-a 5") && drawn(cx, "send bead-a 6")
    });

    click_on(cx, "words bead-a 5");
    cx.simulate_input("what does it hold?");
    assert_eq!(
        bounds_of(cx, "send bead-a 5").size,
        bounds_of(cx, "send bead-a 6").size,
        "Answer, as on the card that waits for words"
    );
    cx.simulate_keystrokes("enter");
    click_on(cx, "send bead-a 5");
    cx.run_until_parked();
    assert!(yard.asked("AddNote").is_empty() && yard.asked("AnswerAsk").is_empty());
    assert_eq!(words_on(&view, 5, cx), "what does it hold?");

    click_on(cx, "pick bead-a 5 1");
    click_on(cx, "send bead-a 5");
    wait(cx, "the answer", |_| {
        yard.asked("AnswerAsk")
            == [json!({"bead": "bead-a", "ask": 5, "option": 1,
                "words": "what does it hold?", "actor": "jo"})]
    });
    assert!(yard.asked("AddNote").is_empty());
    view.update_in(cx, |v, window, cx| v.select(mail, window, cx));
    assert_eq!(typed(&view, cx), "a letter begun");
}

/// A question whose decline was begun in Decide is declined on its bead's page
/// too: its card has the way back to that in its answer's place, holds none of
/// the words, and Return leads there and answers nothing. A pick leaves the
/// decline, here as there, and the words are the card's to answer with.
#[gpui::test]
fn a_card_that_is_being_declined_answers_nothing_on_a_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(3), queued(4)], "bead-a", cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    yard.answer("AnswerAsk", "{}");
    click_on(cx, "inline open bead-a 4");
    wait(cx, "the card", |cx| drawn(cx, "decline bead-a 4"));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("d");
    cx.simulate_input("not mine to take");
    to_page(&view, "bead-a", cx);
    assert!(drawn(cx, "inline decline bead-a 4") && drawn(cx, "inline declining bead-a 4"));
    assert!(!drawn(cx, "send bead-a 4") && !drawn(cx, "words bead-a 4"));
    assert!(drawn(cx, "send bead-a 3"), "the other card answers");
    for width in [624., 1280.] {
        cx.simulate_resize(gpui::size(px(width), px(1200.)));
        cx.run_until_parked();
        let card = bounds_of(cx, "inline card bead-a 4");
        let (act, said) = ("inline decline bead-a 4", "inline declining bead-a 4");
        for part in [act, said] {
            let at = bounds_of(cx, part);
            assert!(
                card.left() < at.left() && at.right() < card.right(),
                "{part}, {width}"
            );
        }
    }

    for by_key in [true, false] {
        match by_key {
            true => {
                view.update_in(cx, |v, window, cx| {
                    let card = v.inline_cards[&("bead-a".to_string(), 4)].focus.clone();
                    window.focus(&card, cx)
                });
                cx.simulate_keystrokes("enter");
            }
            false => click_on(cx, "inline decline bead-a 4"),
        }
        wait(cx, "the decline", |cx| {
            drawn(cx, "send decline bead-a 4") && typed(&view, cx) == "not mine to take"
        });
        assert!(yard.asked("AnswerAsk").is_empty());
        to_page(&view, "bead-a", cx);
    }

    click_on(cx, "pick bead-a 4 2");
    cx.run_until_parked();
    assert_eq!(words_on(&view, 4, cx), "not mine to take");
    click_on(cx, "send bead-a 4");
    wait(cx, "the answer", |_| {
        yard.asked("AnswerAsk")
            == [json!({"bead": "bead-a", "ask": 4, "option": 2,
                "words": "not mine to take", "actor": "jo"})]
    });
}

/// The words of an answer that Decide sent come back while the same question's
/// card is open on its bead's page: they are in that card's field, before what
/// was typed there since, and go with the next answer from it.
#[gpui::test]
fn words_decide_sent_come_back_to_the_card_that_is_open(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(3), queued(4)], "bead-a", cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    click_on(cx, "inline open bead-a 4");
    wait(cx, "the card", |cx| drawn(cx, "decline bead-a 4"));
    yard.answer(
        "AnswerAsk",
        r#"{"error": {"code": "away", "message": "the yard is away"}}"#,
    );
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("2 i");
    cx.simulate_input("because");
    // The page is open, with the card's field on it, before the refusal is
    // heard: no turn is between the send and that.
    view.update_in(cx, |v, window, cx| v.decide(window, cx));
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Bead("bead-a".into()), window, cx)
    });
    assert!(drawn_untick(cx, "words bead-a 4"));
    view.update_in(cx, |v, window, cx| {
        let field = (v.inline_cards[&("bead-a".to_string(), 4)].words.clone()).unwrap();
        assert_eq!(field.read(cx).value(), "");
        field.update(cx, |field, cx| field.set_value("of Friday", window, cx));
    });
    wait(cx, "why it did not go", |cx| {
        refused_of(&view, cx, "bead-a", 4) == "not answered: the yard is away"
    });
    cx.run_until_parked();
    assert_eq!(words_on(&view, 4, cx), "because of Friday");
    yard.answer("AnswerAsk", "{}");
    click_on(cx, "send bead-a 4");
    wait(cx, "the answer", |_| yard.asked("AnswerAsk").len() == 2);
    assert_eq!(
        yard.asked("AnswerAsk")[1]["words"],
        json!("because of Friday")
    );
}

/// A decline sent from Decide that got no answer says so on the question's
/// card on its page, as any write that waits does, in place of what is said of
/// one that was only begun.
#[gpui::test]
fn a_decline_with_no_answer_says_so_on_a_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = page_of(&yard, &[queued(3), queued(4)], "bead-a", cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    let model = |view: &Entity<Footplate>, cx: &mut VisualTestContext, f: fn(&mut Model)| {
        view.update(cx, |v, cx| {
            v.change(cx, |m| {
                f(m);
                Vec::new()
            })
        });
        cx.run_until_parked();
    };
    let (begun, unsure) = ("inline declining bead-a 4", "decline unsure bead-a 4");
    model(&view, cx, |m| m.begin_decline("bead-a", 4));
    assert!(drawn(cx, begun) && !drawn(cx, unsure));
    model(&view, cx, |m| {
        m.write_out("bead-a", 4, crate::model::Write::Decline);
        let _ = m.write_unanswered("bead-a", 4, crate::model::Write::Decline, "no".into());
    });
    assert!(drawn(cx, unsure) && !drawn(cx, begun));
    assert!(drawn(cx, "inline decline bead-a 4") && !drawn(cx, "send bead-a 4"));
}
