//! Window tests of an ask that was put aside and is open again while its card is
//! typed on, and of a card that goes from under what is typed: nothing of it goes
//! to another ask, into a mail or to a key of the card.

use super::*;

use super::decide_cards::{hold_cards, later, let_go};
#[cfg(unix)]
use super::declines::to_card;
use super::read_first::{frames, noted};
#[cfg(unix)]
use super::seams::{lost_and_found, watched};
use super::unlock_ends::reads_anew;
use crate::select::RefTarget;

const BOOKS: [&str; 1] = ["BOOKS_TOKEN"];

/// The secret asks 6 and 7 of a bead, 7 as `state` and for `names`.
fn six_and_seven(yard: &Yard, state: &str, names: &[&str]) {
    let (six, seven) = (
        queued_secret(&BOOKS, 6, "", &[]),
        queued_secret(names, 7, state, &[]),
    );
    let asks = match state.is_empty() {
        true => json!({"open": [six, seven], "decided": []}),
        false => json!({"open": [six], "decided": [seven]}),
    };
    yard.answer("UserAsks", &json!({ "result": asks }).to_string());
    bead_of_both(yard, state);
}

fn bead_of_both(yard: &Yard, state: &str) {
    let mut bead: Value = serde_json::from_str(&bead_secret(&BOOKS, &[6, 7])).unwrap();
    if !state.is_empty() {
        bead["result"]["asks"][1]["state"] = json!(state);
    }
    yard.answer("Bead", &bead.to_string());
}

fn history_is_there(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| m.decided_count() == 1)
        })
    });
}

fn types(view: &Entity<Footplate>, value: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input(value);
    frames(cx);
}

/// Each letter `gap` after the one before it.
fn types_on(
    clock: &Rc<Cell<std::time::Instant>>,
    letters: &[&'static str],
    gap: u64,
    cx: &mut VisualTestContext,
) {
    for letter in letters {
        later(clock, gap);
        cx.simulate_keystrokes(letter);
        let_go(cx, letter);
        frames(cx);
    }
}

/// Decide with the put aside ask 7 open from its list, in `yard`.
fn on_the_put_aside<'a>(
    yard: &Yard,
    file: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    six_and_seven(yard, "put aside", &BOOKS);
    let (view, cx) = opened_on_the_ask(env_on(yard, file), file, cx);
    history_is_there(&view, cx);
    view.update(cx, |v, cx| {
        v.show_decide(super::decide::DecideSection::Aside, cx)
    });
    open_decided(&view, cx, "bead-s", 7);
    frames(cx);
    (view, cx)
}

/// The put aside ask of a value that is half typed is open again as its yard is
/// found again, and an older one of the bead with it: the card is its own still,
/// with what was typed, or says that it wants `another` value. It was opened by
/// its `link` in a mail, or from the list, which goes.
#[cfg(unix)]
fn open_again_over_a_loss(link: bool, another: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = |state: &str, names: &[&str]| {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        six_and_seven(&yard, state, names);
        yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
        yard
    };
    let yard = start("put aside", &BOOKS);
    let (view, cx) = watched(&dir, cx);
    history_is_there(&view, cx);
    if link {
        let (bead, open) = ("bead-s".to_string(), false);
        let ask = RefTarget::Ask { bead, ask: 7, open };
        view.update_in(cx, |v, window, cx| v.open_reference(ask, window, cx));
    } else {
        to_card(&view, "bead-s", cx);
        view.update(cx, |v, cx| {
            v.show_decide(super::decide::DecideSection::Aside, cx)
        });
        open_decided(&view, cx, "bead-s", 7);
    }
    wait(cx, "its bead", |cx| has_bead(&view, cx, "bead-s"));
    frames(cx);
    let clock = hold_cards(&view, cx);
    later(&clock, 5_000);
    types(&view, "the-", cx);
    assert_eq!(secret_field(&view, cx).0, "the-");
    let names = if another { ["MAIL_TOKEN"] } else { BOOKS };
    let yard = lost_and_found(yard, || start("", &names), &view, cx);
    wait(cx, "that it is open again", |cx| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().asks_still("bead-s", 7))
    });
    frames(cx);
    let at = Some(("bead-s".to_string(), 7));
    assert_eq!(view.read_with(cx, |v, _| v.open_ask()), at);
    assert!(drawn(cx, "decide open bead-s 7"));
    types_on(&clock, &["v", "a", "l"], 150, cx);
    later(&clock, 800);
    let (field, said) = match another {
        true => ("", asks::VALUE_CHANGED),
        false => ("the-val", ""),
    };
    assert_eq!(secret_field(&view, cx).0, field);
    assert_eq!(refused_of(&view, cx, "bead-s", 7), said);
    cx.simulate_keystrokes("enter");
    frames(cx);
    if another {
        return assert!(yard.asked("GiveSecret").is_empty());
    }
    wait(cx, "the call", |_| !yard.asked("GiveSecret").is_empty());
    let sent = &yard.asked("GiveSecret")[0];
    assert_eq!(
        (&sent["ask"], &sent["values"]),
        (&json!(7), &json!({"BOOKS_TOKEN": "the-val"}))
    );
}

#[cfg(unix)]
#[gpui::test]
fn a_card_opened_by_a_link_stays_as_its_ask_is_open_again(cx: &mut TestAppContext) {
    open_again_over_a_loss(true, false, cx);
}

#[cfg(unix)]
#[gpui::test]
fn a_card_opened_from_its_list_stays_as_its_ask_is_open_again(cx: &mut TestAppContext) {
    open_again_over_a_loss(false, false, cx);
}

#[cfg(unix)]
#[gpui::test]
fn a_card_whose_ask_is_open_for_another_value_says_so(cx: &mut TestAppContext) {
    open_again_over_a_loss(false, true, cx);
}

/// The bead is read before the queue, so that for a while the card of an ask that
/// is open again reads only. A letter of a value that comes then, or right after,
/// is no key of the card, and the value is not given without it: it is dropped,
/// and said to be. After a pause another one is taken.
fn a_value_over_a_card_that_reads_only(after: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = on_the_put_aside(&yard, &file, cx);
    for method in ["DeferAsk", "DeclineAsk"] {
        yard.answer(method, "{}");
    }
    let clock = hold_cards(&view, cx);
    later(&clock, 5_000);
    types(&view, "the-value", cx);
    bead_of_both(&yard, "");
    noted(&yard, 21, "bead-s");
    wait_reread(cx, "its bead", |cx| {
        view.read_with(cx, |v, _| {
            let ask = v.model.as_ref().unwrap().bead_ask("bead-s", 7);
            ask.is_some_and(|ask| ask.state == "open")
        })
    });
    frames(cx);
    assert!(view.read_with(cx, |v, _| v.reads_only()));
    let said = |cx: &mut VisualTestContext| {
        assert_eq!(notice(&view, cx), asks::VALUE_BROKEN);
        assert_eq!(secret_field(&view, cx).0, "");
    };
    if !after {
        types_on(&clock, &["-", "o"], 200, cx);
        said(cx);
    }
    let both = [6, 7].map(|ask| queued_secret(&BOOKS, ask, "", &[]));
    reads_anew(&yard, (&both, &[]), &view, cx);
    types_on(&clock, &["d", "a", "t"], 200, cx);
    said(cx);
    assert!(yard.asked("DeclineAsk").is_empty() && yard.asked("DeferAsk").is_empty());
    let at = Some(("bead-s".to_string(), 7));
    assert_eq!(view.read_with(cx, |v, _| v.open_ask()), at);
    later(&clock, 5_000);
    cx.simulate_keystrokes("i");
    types_on(&clock, &["n", "e", "w"], 200, cx);
    assert_eq!(secret_field(&view, cx).0, "new");
}

#[gpui::test]
fn a_value_typed_on_over_a_card_that_reads_only_is_dropped(cx: &mut TestAppContext) {
    a_value_over_a_card_that_reads_only(false, cx);
}

#[gpui::test]
fn a_value_typed_on_as_its_card_answers_again_is_dropped(cx: &mut TestAppContext) {
    a_value_over_a_card_that_reads_only(true, cx);
}

/// A secret put aside that was given elsewhere under another name has the card of
/// the history still: what was typed for the first one is said to be dropped.
#[gpui::test]
fn a_value_for_an_ask_of_the_history_is_said_to_be_dropped(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = on_the_put_aside(&yard, &file, cx);
    types(&view, "the-value", cx);
    let mail = ["MAIL_TOKEN"];
    let six = queued_secret(&BOOKS, 6, "", &[]);
    let given = queued_secret(&mail, 7, "answered", &mail);
    reads_anew(&yard, (&[six], &[given]), &view, cx);
    assert_eq!(notice(&view, cx), asks::VALUE_GONE);
    assert_eq!(secret_field(&view, cx).0, "");
    assert_eq!(refused_of(&view, cx, "bead-s", 7), "");
}

/// A secret's card that was opened from a conversation is left for it as the ask
/// goes. Dealt with elsewhere, the message's line has no keys then: the value that
/// is typed next would stand in it, and go by mail. Given from here, it has them.
fn back_from_a_secret(elsewhere: bool, begun: &str, pause: u64, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Mail", "{}");
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    yard.answer("UserAsks", &{
        let open = [queued_secret(&BOOKS, 7, "", &[])];
        json!({"result": {"open": open, "decided": []}}).to_string()
    });
    yard.answer("Bead", &bead_secret(&BOOKS, &[7]));
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    let clock = hold_cards(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Conversation("yardmaster".into()), window, cx);
        let (bead, open) = ("bead-s".to_string(), true);
        v.open_reference(RefTarget::Ask { bead, ask: 7, open }, window, cx);
    });
    wait(cx, "its bead", |cx| has_bead(&view, cx, "bead-s"));
    frames(cx);
    later(&clock, 5_000);
    types(&view, begun, cx);
    if !elsewhere {
        cx.simulate_keystrokes("enter");
        let_go(cx, "enter");
        wait(cx, "the call", |_| !yard.asked("GiveSecret").is_empty());
        frames(cx);
    }
    let given = queued_secret(&BOOKS, 7, "answered", &BOOKS);
    reads_anew(&yard, (&[], &[given]), &view, cx);
    let row = view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned());
    assert_eq!(row, Some(Selected::Conversation("yardmaster".into())));
    later(&clock, pause);
    types_on(&clock, &["h", "u", "n", "t"], 100, cx);
    let line = if elsewhere { "" } else { "hunt" };
    assert_eq!(typed(&view, cx), line);
    cx.simulate_keystrokes("enter");
    frames(cx);
    if elsewhere {
        assert!(yard.asked("Mail").is_empty());
    } else {
        wait(cx, "the mail", |_| !yard.asked("Mail").is_empty());
    }
}

#[gpui::test]
fn a_value_not_begun_yet_goes_into_no_mail(cx: &mut TestAppContext) {
    back_from_a_secret(true, "", 100, cx);
}

#[gpui::test]
fn the_rest_of_a_value_goes_into_no_mail(cx: &mut TestAppContext) {
    back_from_a_secret(true, "the-", 700, cx);
}

#[gpui::test]
fn the_line_has_the_keys_once_a_value_was_given_from_here(cx: &mut TestAppContext) {
    back_from_a_secret(false, "the-value", 700, cx);
}

/// A question that is opened from a mail, or by its card, is in view though
/// Decide was left on the list of what was put aside.
#[gpui::test]
fn a_question_opened_from_elsewhere_stands_over_no_list(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = on_the_put_aside(&yard, &file, cx);
    for link in [true, false] {
        view.update_in(cx, |v, window, cx| {
            v.show_decide(super::decide::DecideSection::Aside, cx);
            v.select(Selected::Conversation("yardmaster".into()), window, cx);
        });
        frames(cx);
        assert!(!drawn(cx, "decide open bead-s 6"));
        view.update_in(cx, |v, window, cx| {
            let (bead, open) = ("bead-s".to_string(), true);
            match link {
                true => v.open_reference(RefTarget::Ask { bead, ask: 6, open }, window, cx),
                false => v.open_card(bead, 6, cx),
            }
        });
        frames(cx);
        assert!(drawn(cx, "decide open bead-s 6"), "{link}");
        assert!(!view.read_with(cx, |v, _| v.decide_history_list()));
    }
}
