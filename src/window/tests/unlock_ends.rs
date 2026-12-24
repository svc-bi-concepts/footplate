//! Window tests of when a prompt of the system's unlock goes by itself: once
//! its card would send another thing than it was asked for, or nothing. And of a
//! secret's value, which goes under the name that it was typed for alone.

use super::*;

use super::answer_in_place::queue;
use super::decide_cards::{hold_cards, later, let_go};
use super::declines::{passes, to_card, unlock_stands_until};
use super::read_first::noted;
#[cfg(unix)]
use super::seams::{lost_and_found, watched};
use crate::api::OpenQueue;
use crate::model::{Effect, Width};

/// Whether a prompt that is up was taken away.
type Closed = std::rc::Rc<std::cell::Cell<bool>>;

/// Opens ask 7 of bead-s from the history, once that was read.
fn in_history(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().decided_count() == 1)
    });
    open_decided(view, cx, "bead-s", 7);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    frames(cx);
}

/// The weighty question who a sender is, whose first person was picked and
/// waits for the unlock.
fn picked_under_a_prompt<'a>(
    yard: &Yard,
    file: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Footplate>,
    async_channel::Sender<bool>,
    Closed,
    &'a mut VisualTestContext,
) {
    let (view, cx) = opened_on_a_weighty_mapping_ask(yard, file, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("1 enter");
    frames(cx);
    assert_eq!(chosen_of(&view, cx, "bead-s", 7), 1);
    assert!(!closed.get());
    (view, prompt, closed, cx)
}

/// Esc takes the pick back while its prompt is up: the prompt goes, and passed
/// all the same it sends no pick that no longer stands on the card.
#[gpui::test]
fn esc_on_a_pick_takes_its_prompt_away(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, prompt, closed, cx) = picked_under_a_prompt(&yard, &file, cx);
    cx.simulate_keystrokes("escape");
    frames(cx);
    assert_eq!(chosen_of(&view, cx, "bead-s", 7), 0);
    assert!(closed.get());
    passes(&prompt, cx);
    frames(cx);
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// So does the last box that is cleared, on a question with several answers.
#[gpui::test]
fn clearing_the_last_box_takes_its_prompt_away(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut row: Value = serde_json::from_str(&asks_three()).unwrap();
    let row = &mut row["result"]["open"][0];
    row["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
    yard.answer("UserAsks", &queue(std::slice::from_ref(row)));
    let mut bead: Value = serde_json::from_str(&bead_three()).unwrap();
    let ask = &mut bead["result"]["asks"][0];
    (ask["several"], ask["recommend"]) = (json!(true), json!(0));
    yard.answer("Bead", &bead.to_string());
    yard.answer("AnswerAsk", "{}");
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    super::declines::to_card(&view, "bead-a", cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let ticks = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().ticks("bead-a", 3))
    };
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("1 enter");
    frames(cx);
    assert_eq!((ticks(cx), closed.get()), (vec![1], false));
    cx.simulate_keystrokes("1");
    frames(cx);
    assert_eq!((ticks(cx), closed.get()), (vec![], true));
    passes(&prompt, cx);
    frames(cx);
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// A yard that is lost and found while the prompt is up takes no pick back: the
/// prompt stands before the question's bead is read again and after, and the
/// pick goes.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn a_prompt_stands_while_its_yard_is_read_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &queue(&[queued_mapping(7)]));
        yard.answer("Bead", &bead_mapping());
        yard.answer("AnswerAsk", "{}");
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    super::declines::to_card(&view, "bead-s", cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("1 enter");
    frames(cx);
    // Found again it does not say what is on the bead at first.
    let unread = || {
        let yard = start();
        yard.answer(
            "Bead",
            r#"{"error": {"code": "away", "message": "the yard is away"}}"#,
        );
        yard
    };
    let yard = lost_and_found(yard, unread, &view, cx);
    frames(cx);
    assert!(!has_bead(&view, cx, "bead-s"));
    assert!(!closed.get());
    yard.answer("Bead", &bead_mapping());
    noted(&yard, 21, "bead-s");
    wait(cx, "the bead read again", |cx| {
        has_bead(&view, cx, "bead-s")
    });
    frames(cx);
    assert!(!closed.get());
    passes(&prompt, cx);
    wait(cx, "the pick", |_| !yard.asked("AnswerAsk").is_empty());
    assert_eq!(yard.asked("AnswerAsk")[0]["option"], json!(1));
}

/// A value typed anew under a secret's prompt is the one that is meant: the
/// prompt of the wrong one goes, the card says so, and the right one stays in
/// the field for a press of its own.
#[gpui::test]
fn a_value_typed_under_its_prompt_takes_the_prompt_away(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-wrong-one");
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert!(!closed.get());
    cx.simulate_input("the-right-one");
    frames(cx);
    assert!(closed.get());
    passes(&prompt, cx);
    frames(cx);
    assert!(yard.asked("GiveSecret").is_empty());
    assert_eq!(secret_field(&view, cx).0, "the-right-one");
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::UNLOCK_TYPED);
    let (prompt, _) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert_eq!(refused_of(&view, cx, "bead-s", 7), "");
    passes(&prompt, cx);
    wait(cx, "the value", |_| !yard.asked("GiveSecret").is_empty());
    assert_eq!(
        yard.asked("GiveSecret")[0]["values"],
        json!({"BOOKS_TOKEN": "the-right-one"})
    );
}

/// The yard asks for `secret` on the same ask from now on, which it tells as
/// its event `seq`, and the window reads it.
fn asks_for_another(
    yard: &Yard,
    seq: u64,
    secret: &Value,
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) {
    let mut bead: Value = serde_json::from_str(&bead_secret(&[], &[7])).unwrap();
    bead["result"]["asks"][0]["secret"] = secret.clone();
    yard.answer("Bead", &bead.to_string());
    let mut row = queued_secret(&[], 7, "", &[]);
    row["secret"] = secret.clone();
    yard.answer("UserAsks", &queue(&[row]));
    noted(yard, seq, "bead-s");
    let wanted: crate::api::Secret = serde_json::from_value(secret.clone()).unwrap();
    wait_reread(cx, "what it asks for now", |cx| {
        view.read_with(cx, |v, _| v.giving().as_ref() == Some(&wanted))
    });
    frames(cx);
}

/// The first of two values is typed as the yard asks for another name in its
/// place: it goes under no other, and the card says to type it anew. The two
/// that are typed then go under their own names.
#[gpui::test]
fn a_first_value_goes_under_no_other_name(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let names = ["BOOKS_USER", "BOOKS_TOKEN"];
    let (view, cx) = opened_on_a_secret_ask(&yard, &names, &file, cx);
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-user");
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert!(secret_field(&view, cx).2.starts_with("BOOKS_TOKEN"));
    let other = json!({"source": "books", "env": ["MAIL_USER", "BOOKS_TOKEN"], "line": ""});
    asks_for_another(&yard, 21, &other, &view, cx);
    assert!(secret_field(&view, cx).2.starts_with("MAIL_USER"));
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::VALUE_CHANGED);
    for value in ["the-mail-user", "the-token"] {
        cx.simulate_input(value);
        cx.simulate_keystrokes("enter");
        frames(cx);
    }
    wait(cx, "the values", |_| !yard.asked("GiveSecret").is_empty());
    assert_eq!(
        yard.asked("GiveSecret")[0]["values"],
        json!({"MAIL_USER": "the-mail-user", "BOOKS_TOKEN": "the-token"})
    );
}

/// A value that stands in the field goes with the name, and with the source or
/// the group, it was typed for, and Return gives nothing then. Asked for in other words alone
/// it stays.
#[gpui::test]
fn a_value_in_the_field_goes_with_the_name_it_was_typed_for(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    cx.simulate_keystrokes("escape i");
    let wants = |source: &str, name: &str, line: &str| json!({"source": source, "env": [name], "line": line});
    let group = |name: &str| json!({"source": "", "env": ["MAIL_TOKEN"], "group": name, "line": "Set for a group"});
    for (seq, other, stays) in [
        (21, wants("books", "BOOKS_TOKEN", "Set in books.env"), true),
        (22, wants("books", "MAIL_TOKEN", "Set in books.env"), false),
        (23, wants("mail", "MAIL_TOKEN", "Set in books.env"), false),
        (24, group("signers"), false),
        (25, group("post"), false),
    ] {
        cx.simulate_input("the-value");
        asks_for_another(&yard, seq, &other, &view, cx);
        let says = refused_of(&view, cx, "bead-s", 7);
        let (field, _, _) = secret_field(&view, cx);
        match stays {
            true => assert_eq!((field.as_str(), says.as_str()), ("the-value", "")),
            false => assert_eq!((field.as_str(), says.as_str()), ("", asks::VALUE_CHANGED)),
        }
        if stays {
            view.update(cx, |v, cx| v.forget_secret(cx));
        }
        cx.simulate_keystrokes("enter");
        frames(cx);
        assert!(yard.asked("GiveSecret").is_empty());
    }
}

/// Nor is a value put back under another name whose give got no answer: neither
/// where the ask changed while the give was out, nor where it is found changed
/// by the read that asks what became of it. The card says to type it anew, and
/// never to give that one again.
#[gpui::test]
fn a_value_with_no_answer_comes_back_under_no_other_name(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    cx.simulate_keystrokes("escape i");
    yard.answer_nothing("GiveSecret");
    for (given, name, meanwhile) in [(1, "MAIL_TOKEN", true), (2, "CRM_TOKEN", false)] {
        let asks = queue(&[queued_secret(&[name], 7, "", &[])]);
        yard.answer("UserAsks", &asks);
        yard.answer("Bead", &bead_secret(&[name], &[7]));
        cx.simulate_input("the-value");
        view.update_in(cx, |v, window, cx| {
            v.give(window, cx);
            if meanwhile {
                let asks: Value = serde_json::from_str(&asks).unwrap();
                let asks = serde_json::from_value(asks["result"].clone()).unwrap();
                v.change(cx, |m| m.asks(asks));
            }
        });
        wait(cx, "what became of it", |cx| {
            sending_of(&view, cx, "bead-s", 7).is_none()
        });
        frames(cx);
        assert_eq!(yard.asked("GiveSecret").len(), given);
        let (field, _, wants) = secret_field(&view, cx);
        assert!(field.is_empty() && wants.starts_with(name), "{wants}");
        assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::VALUE_CHANGED);
    }
}

/// A command that is approved from another device while its prompt is up takes
/// the prompt with it, and the next one is approved at once.
#[gpui::test]
fn a_prompt_goes_with_a_command_that_was_dealt_with_elsewhere(cx: &mut TestAppContext) {
    for aside in [false, true] {
        dealt_with_elsewhere(aside, cx);
    }
}

/// The same, for a command that is open or was put aside at the press.
fn dealt_with_elsewhere(aside: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let command = |ask: u64, state: &str| {
        let mut row = queued_run(state, false);
        row["ask"] = json!(ask);
        row["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
        row
    };
    let queued = match aside {
        true => json!({"open": [command(8, "")], "decided": [command(7, "put aside")]}),
        false => json!({"open": [command(7, ""), command(8, "")]}),
    };
    yard.answer("UserAsks", &json!({ "result": queued }).to_string());
    let on_bead = |state: &str| {
        let mut bead: Value = serde_json::from_str(&weighty_run_bead(None, "open")).unwrap();
        let mut asks = [
            bead["result"]["asks"][0].clone(),
            bead["result"]["asks"][0].clone(),
        ];
        (asks[0]["state"], asks[1]["ask"]) = (json!(state), json!(8));
        for ask in &mut asks {
            ask["run"] = run_of();
        }
        bead["result"]["asks"] = json!(asks);
        bead.to_string()
    };
    yard.answer("Bead", &on_bead(if aside { "put aside" } else { "open" }));
    yard.answer("ApproveAsk", "{}");
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    cx.simulate_resize(gpui::size(px(1200.), px(1600.)));
    frames(cx);
    if aside {
        in_history(&view, cx);
    }
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    click_on(cx, "approve bead-s 7");
    frames(cx);
    assert!(view.read_with(cx, |v, _| v.approving.is_some()) && !closed.get());

    let dealt = json!({"result": {"open": [command(8, "")], "decided": [command(7, "answered")]}});
    yard.answer("UserAsks", &dealt.to_string());
    yard.answer("Bead", &on_bead("answered"));
    noted(&yard, 21, "bead-s");
    wait(cx, "the prompt gone", |cx| {
        cx.update(|window, _| window.refresh());
        closed.get()
    });
    assert!(yard.asked("ApproveAsk").is_empty());
    assert_eq!(notice(&view, cx), asks::ASK_GONE);
    super::declines::to_card(&view, "bead-s", cx);
    view.update(cx, |v, cx| v.select_ask("bead-s".into(), 8, cx));
    frames(cx);
    let (prompt, _) = unlock_stands_until(&view, cx);
    click_on(cx, "approve bead-s 8");
    passes(&prompt, cx);
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
    // By name at a listener, and in their order at a socket.
    let sent = &yard.asked("ApproveAsk")[0];
    assert_eq!(sent.get("ask").unwrap_or(&sent[1]), &json!(8));
}

/// A question that was put aside is answered early from its card, and its prompt
/// is no prompt of an ask that is open no more: it stands as the ask comes back
/// meanwhile, whichever of its bead and the queue is read first, and the pick
/// goes.
#[gpui::test]
fn a_prompt_of_a_question_put_aside_stands_as_it_comes_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut aside = queued_mapping(7);
    aside["state"] = json!("put aside");
    let open = [queued_mapping(8)];
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": open, "decided": [aside]}}).to_string(),
    );
    let mut bead: Value = serde_json::from_str(&bead_mapping()).unwrap();
    bead["result"]["asks"][0]["state"] = json!("put aside");
    yard.answer("Bead", &bead.to_string());
    yard.answer("AnswerAsk", "{}");
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().decided_count() == 1)
    });
    open_decided(&view, cx, "bead-s", 7);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("1 enter");
    frames(cx);
    assert_eq!(view.read_with(cx, |v, _| v.unlocks.len()), 1);

    // The bead says so first, and then the queue.
    yard.answer("Bead", &bead_mapping());
    yard.answer("UserAsks", &queue(&[queued_mapping(7), queued_mapping(8)]));
    let bead = "bead-s".to_string();
    for read in [Effect::Bead { bead }, Effect::Asks(Width::Whole)] {
        view.update(cx, |v, cx| v.run_in(v.session, vec![read], cx));
        frames(cx);
        assert!(!closed.get());
    }
    passes(&prompt, cx);
    wait(cx, "the pick", |_| !yard.asked("AnswerAsk").is_empty());
    assert_eq!(yard.asked("AnswerAsk")[0]["ask"], json!(7));
}

/// A file dropped on a card while the prompt of its answer is up takes the
/// prompt away, since an answer carries none: it stays on the card, and Return
/// says why nothing goes.
#[gpui::test]
fn a_file_put_on_a_card_takes_its_prompt_away(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, prompt, closed, cx) = picked_under_a_prompt(&yard, &file, cx);
    let why = dir.path().join("why.txt");
    std::fs::write(&why, "She is new here.").unwrap();
    view.update(cx, |v, cx| v.dropped(std::slice::from_ref(&why), cx));
    wait(cx, "the file", |cx| {
        card_attached(&view, cx, "bead-s", 7).len() == 1
    });
    frames(cx);
    assert!(closed.get());
    passes(&prompt, cx);
    frames(cx);
    assert!(yard.asked("AnswerAsk").is_empty());
    assert_eq!(card_attached(&view, cx, "bead-s", 7).len(), 1);
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert_eq!(
        notice(&view, cx),
        "an answer carries no file: remove it, then send"
    );
}

/// The bead of the question who a sender is, in a `state`.
fn mapping_bead(state: &str) -> String {
    let mut bead: Value = serde_json::from_str(&bead_mapping()).unwrap();
    bead["result"]["asks"][0]["state"] = json!(state);
    bead.to_string()
}

/// A question put aside at the press, which comes back meanwhile and is then
/// dealt with elsewhere, has no prompt any more either.
#[gpui::test]
fn a_prompt_goes_with_a_question_that_came_back_and_was_dealt_with(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let row = |state: &str| {
        let mut row = queued_mapping(7);
        row["state"] = json!(state);
        row
    };
    let asks = |open: &[Value], decided: &[Value]| {
        json!({"result": {"open": open, "decided": decided}}).to_string()
    };
    yard.answer("UserAsks", &asks(&[queued_mapping(8)], &[row("put aside")]));
    yard.answer("Bead", &mapping_bead("put aside"));
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    in_history(&view, cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("1 enter");
    frames(cx);
    for (state, gone) in [("open", false), ("answered", true)] {
        yard.answer("Bead", &mapping_bead(state));
        yard.answer(
            "UserAsks",
            &match gone {
                false => asks(&[queued_mapping(7), queued_mapping(8)], &[]),
                true => asks(&[queued_mapping(8)], &[row(state)]),
            },
        );
        let bead = "bead-s".to_string();
        let reads = vec![Effect::Bead { bead }, Effect::Asks(Width::Whole)];
        view.update(cx, |v, cx| v.run_in(v.session, reads, cx));
        frames(cx);
        assert_eq!(closed.get(), gone, "{state}");
    }
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// The weighty secret ask 7 for `names`, in a `state`: its row and its bead.
fn weighty_secret(names: &[&str], state: &str) -> (Value, String) {
    let weight = weighed("credential", "gives a credential");
    let mut row = queued_secret(names, 7, state, &[]);
    row["weight"] = weight.clone();
    let mut bead: Value = serde_json::from_str(&bead_secret(names, &[7])).unwrap();
    bead["result"]["asks"][0]["weight"] = weight;
    if !state.is_empty() {
        bead["result"]["asks"][0]["state"] = json!(state);
    }
    (row, bead.to_string())
}

/// Of several values it is the last that is typed anew under the prompt: the
/// field says so, and the others are kept.
#[gpui::test]
fn the_last_of_two_values_is_typed_anew_under_the_prompt(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (row, bead) = weighty_secret(&["BOOKS_USER", "BOOKS_TOKEN"], "");
    yard.answer("UserAsks", &queue(&[row]));
    yard.answer("Bead", &bead);
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    let wants = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            v.secret.read(cx).presentation().placeholder().to_string()
        })
    };
    cx.simulate_keystrokes("escape i");
    assert!(wants(cx).starts_with("BOOKS_USER"));
    for value in ["the-user", "the-wrong-token"] {
        cx.simulate_input(value);
        cx.simulate_keystrokes("enter");
        frames(cx);
        assert!(wants(cx).starts_with("BOOKS_TOKEN"), "{}", wants(cx));
    }
    assert!(!closed.get());
    cx.simulate_input("the-right-token");
    frames(cx);
    assert!(closed.get());
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::UNLOCK_TYPED);
    assert_eq!(secret_field(&view, cx).0, "the-right-token");
    let (prompt, _) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("enter");
    frames(cx);
    passes(&prompt, cx);
    wait(cx, "the values", |_| !yard.asked("GiveSecret").is_empty());
    assert_eq!(
        yard.asked("GiveSecret")[0]["values"],
        json!({"BOOKS_USER": "the-user", "BOOKS_TOKEN": "the-right-token"})
    );
}

/// The same where the value typed anew and its Return come at once.
#[gpui::test]
fn a_value_typed_and_given_under_the_prompt_goes_with_its_name(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (row, bead) = weighty_secret(&["BOOKS_USER", "BOOKS_TOKEN"], "");
    yard.answer("UserAsks", &queue(&[row]));
    yard.answer("Bead", &bead);
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    let (_first, closed) = unlock_stands_until(&view, cx);
    let give = |value: &str, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            v.secret
                .update(cx, |field, cx| field.set_value(value, window, cx));
            v.give(window, cx);
        });
    };
    give("the-user", cx);
    give("the-wrong-token", cx);
    assert!(!closed.get());
    let (prompt, _) = unlock_stands_until(&view, cx);
    give("the-right-token", cx);
    assert!(closed.get());
    passes(&prompt, cx);
    wait(cx, "the values", |_| !yard.asked("GiveSecret").is_empty());
    assert_eq!(
        yard.asked("GiveSecret")[0]["values"],
        json!({"BOOKS_USER": "the-user", "BOOKS_TOKEN": "the-right-token"})
    );
}

/// A value that waits for its prompt as its ask is put aside from elsewhere is
/// not given, and the window says so.
#[gpui::test]
fn a_secret_put_aside_elsewhere_says_that_nothing_was_given(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert!(!closed.get());
    let (row, bead) = weighty_secret(&["BOOKS_TOKEN"], "put aside");
    let aside = json!({"result": {"open": [], "decided": [row]}});
    yard.answer("UserAsks", &aside.to_string());
    yard.answer("Bead", &bead);
    let reads = vec![Effect::Asks(Width::Whole)];
    view.update(cx, |v, cx| v.run_in(v.session, reads, cx));
    frames(cx);
    assert!(closed.get());
    assert_eq!(notice(&view, cx), asks::VALUE_GONE);
    assert!(yard.asked("GiveSecret").is_empty());
}

/// The open card stays where an older ask of its bead comes back, and with it
/// what is typed there.
#[gpui::test]
fn an_older_ask_takes_no_value_that_is_being_typed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let names = ["BOOKS_TOKEN"];
    let (view, cx) = opened_on_a_secret_ask(&yard, &names, &file, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-value");
    yard.answer("Bead", &bead_secret(&names, &[6, 7]));
    let older = queued_secret(&["MAIL_TOKEN"], 6, "", &[]);
    yard.answer(
        "UserAsks",
        &queue(&[older, queued_secret(&names, 7, "", &[])]),
    );
    let reads = vec![Effect::Asks(Width::Open)];
    view.update(cx, |v, cx| v.run_in(v.session, reads, cx));
    frames(cx);
    let open = view.read_with(cx, |v, _| v.open_ask());
    assert_eq!(open, Some(("bead-s".to_string(), 7)));
    assert_eq!(secret_field(&view, cx).0, "the-value");
}

/// A give that got no answer says nothing of what is typed since for the name
/// the ask wants by now: that is not dropped.
#[gpui::test]
fn a_value_for_the_new_name_is_not_said_to_be_dropped(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    cx.simulate_keystrokes("escape i");
    yard.answer_nothing("GiveSecret");
    let now = queue(&[queued_secret(&["MAIL_TOKEN"], 7, "", &[])]);
    yard.answer("UserAsks", &now);
    yard.answer("Bead", &bead_secret(&["MAIL_TOKEN"], &[7]));
    cx.simulate_input("the-value");
    view.update_in(cx, |v, window, cx| {
        v.give(window, cx);
        let now: Value = serde_json::from_str(&now).unwrap();
        let now = serde_json::from_value(now["result"].clone()).unwrap();
        v.change(cx, |m| m.asks(now));
    });
    assert!(sending_of(&view, cx, "bead-s", 7).is_some());
    view.update_in(cx, |v, window, cx| {
        v.secret
            .update(cx, |field, cx| field.set_value("the-mail", window, cx));
    });
    wait(cx, "what became of it", |cx| {
        sending_of(&view, cx, "bead-s", 7).is_none()
    });
    frames(cx);
    assert_eq!(secret_field(&view, cx).0, "the-mail");
    assert_ne!(refused_of(&view, cx, "bead-s", 7), asks::VALUE_CHANGED);
}

/// A card that was given to elsewhere does not ask for a value anew.
#[gpui::test]
fn a_card_that_was_given_to_asks_for_no_value(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-value");
    let other = json!({"source": "books", "env": ["MAIL_TOKEN"], "line": ""});
    asks_for_another(&yard, 21, &other, &view, cx);
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::VALUE_CHANGED);
    let mut row = queued_secret(&["MAIL_TOKEN"], 7, "answered", &["MAIL_TOKEN"]);
    row["secret"] = other;
    let given = json!({"result": {"open": [], "decided": [row]}});
    yard.answer("UserAsks", &given.to_string());
    let reads = vec![Effect::Asks(Width::Whole)];
    view.update(cx, |v, cx| v.run_in(v.session, reads, cx));
    in_history(&view, cx);
    assert!(!drawn(cx, "refused bead-s 7"));
}

/// The prompt of a command that was put aside stands while its yard is lost and
/// read again.
#[cfg(unix)]
#[gpui::test]
fn a_prompt_of_a_command_put_aside_stands_in_a_yard_found_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        let row = |ask: u64, state: &str| {
            let mut row = queued_mapping(ask);
            row["state"] = json!(state);
            row
        };
        let open = json!({"open": [row(8, "open")]});
        let whole = json!({"open": [row(8, "open")], "decided": [row(7, "put aside")]});
        yard.answer("UserOpenAsks", &json!({ "result": open }).to_string());
        yard.answer("UserAsks", &json!({ "result": whole }).to_string());
        yard.answer("Bead", &mapping_bead("put aside"));
        yard.answer("AnswerAsk", "{}");
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    super::declines::to_card(&view, "bead-s", cx);
    in_history(&view, cx);
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("1 enter");
    frames(cx);
    assert_eq!(view.read_with(cx, |v, _| v.unlocks.len()), 1);
    let yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the bead read again", |cx| {
        has_bead(&view, cx, "bead-s")
    });
    frames(cx);
    assert!(!closed.get());
    passes(&prompt, cx);
    wait(cx, "the pick", |_| !yard.asked("AnswerAsk").is_empty());
}

/// The yard's queue has these asks open, and these in the history, from now on,
/// and the window has read it.
pub(super) fn reads_anew(
    yard: &Yard,
    (open, decided): (&[Value], &[Value]),
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) {
    let asks = json!({"open": open, "decided": decided});
    yard.answer("UserAsks", &json!({ "result": asks }).to_string());
    let read = OpenQueue::whole(serde_json::from_value(asks).unwrap());
    view.update(cx, |v, cx| {
        let stamp = v.stamp_in(v.session);
        assert!(v.queue_in(v.session, stamp, read, cx));
    });
    frames(cx);
}

/// A value that is still being typed as its ask is dealt with elsewhere runs on
/// into no field of the next one, and Return gives nothing there: the window
/// says that it is dropped. After a pause the next value is taken whole. The
/// same where its card was left before and is `back`.
fn typed_on_past_its_ask(back: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    yard.answer("GiveSecret", r#"{"result": {"given": ["MAIL_TOKEN"]}}"#);
    yard.answer("Bead", &bead_secret(&["MAIL_TOKEN"], &[7, 8]));
    let clock = hold_cards(&view, cx);
    if back {
        for key in ["[", "]"] {
            cx.simulate_keystrokes(&format!("secondary-{key}"));
            let_go(cx, key);
            frames(cx);
        }
        later(&clock, 5_000);
    }
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-");
    let next = queued_secret(&["MAIL_TOKEN"], 8, "", &[]);
    let given = queued_secret(&["BOOKS_TOKEN"], 7, "answered", &["BOOKS_TOKEN"]);
    reads_anew(&yard, (&[next], &[given]), &view, cx);
    let open = view.read_with(cx, |v, _| v.open_ask());
    assert_eq!(open, Some(("bead-s".to_string(), 8)));
    assert_eq!(notice(&view, cx), asks::VALUE_GONE);
    // Each letter comes within the hold that the one before it began again.
    for letter in ["v", "a", "l", "u", "e", "enter"] {
        later(&clock, 300);
        cx.simulate_keystrokes(letter);
        frames(cx);
    }
    assert!(yard.asked("GiveSecret").is_empty());
    assert_eq!(secret_field(&view, cx).0, "");
    later(&clock, 700);
    cx.simulate_input("mail-value");
    frames(cx);
    assert_eq!(secret_field(&view, cx).0, "mail-value");
    cx.simulate_keystrokes("enter");
    wait(cx, "the value", |_| !yard.asked("GiveSecret").is_empty());
    let sent = &yard.asked("GiveSecret")[0];
    assert_eq!(sent["ask"], json!(8));
    assert_eq!(sent["values"], json!({"MAIL_TOKEN": "mail-value"}));
}

#[gpui::test]
fn a_value_typed_on_goes_to_no_other_ask(cx: &mut TestAppContext) {
    typed_on_past_its_ask(false, cx);
}

#[gpui::test]
fn a_value_typed_on_a_card_come_back_to_goes_to_no_other_ask(cx: &mut TestAppContext) {
    typed_on_past_its_ask(true, cx);
}

/// A value for the new name an ask wants, once the first one was cut, is said to
/// be dropped as well where the ask is given to elsewhere.
#[gpui::test]
fn a_value_for_the_new_name_is_said_to_be_dropped_with_its_ask(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    let clock = hold_cards(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-");
    let renamed = queued_secret(&["MAIL_TOKEN"], 7, "", &[]);
    reads_anew(&yard, (&[renamed], &[]), &view, cx);
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::VALUE_CHANGED);
    later(&clock, 5_000);
    cx.simulate_input("mail-");
    assert_eq!(secret_field(&view, cx).0, "mail-");
    let given = queued_secret(&["MAIL_TOKEN"], 7, "answered", &["MAIL_TOKEN"]);
    reads_anew(&yard, (&[], &[given]), &view, cx);
    assert_eq!(notice(&view, cx), asks::VALUE_GONE);
    assert_eq!(secret_field(&view, cx).0, "");
}

/// A Return typed on over a secret's card that opened by itself gives nothing;
/// after a pause it does.
#[gpui::test]
fn a_return_typed_on_gives_no_value(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    let clock = hold_cards(&view, cx);
    cx.simulate_keystrokes("escape i");
    view.update(cx, |v, cx| v.card_shows(cx));
    for letter in ["v", "a", "l", "enter"] {
        later(&clock, 300);
        cx.simulate_keystrokes(letter);
        frames(cx);
    }
    assert!(yard.asked("GiveSecret").is_empty());
    assert_eq!(secret_field(&view, cx).0, "val");
    later(&clock, 700);
    cx.simulate_keystrokes("enter");
    wait(cx, "the value", |_| !yard.asked("GiveSecret").is_empty());
}

/// The same under another name of the very ask, whose card says why.
#[gpui::test]
fn a_value_typed_on_goes_under_no_other_name(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    yard.answer("GiveSecret", r#"{"result": {"given": ["MAIL_TOKEN"]}}"#);
    let clock = hold_cards(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-");
    let other = json!({"source": "books", "env": ["MAIL_TOKEN"], "line": ""});
    asks_for_another(&yard, 21, &other, &view, cx);
    cx.simulate_input("value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert!(yard.asked("GiveSecret").is_empty());
    assert_eq!(secret_field(&view, cx).0, "");
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::VALUE_CHANGED);
    later(&clock, 700);
    cx.simulate_input("mail-value");
    cx.simulate_keystrokes("enter");
    wait(cx, "the value", |_| !yard.asked("GiveSecret").is_empty());
    assert_eq!(
        yard.asked("GiveSecret")[0]["values"],
        json!({"MAIL_TOKEN": "mail-value"})
    );
}

/// The lines a card prints as what comes of it are what its prompt is good for:
/// where the yard says other ones meanwhile the prompt goes, and the card says
/// so. A value that was typed stays in its field, since it is wanted still.
#[gpui::test]
fn a_prompt_is_good_for_the_consequence_its_card_says(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (mut row, bead) = weighty_secret(&["BOOKS_TOKEN"], "");
    yard.answer("UserAsks", &queue(std::slice::from_ref(&row)));
    yard.answer("Bead", &bead);
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    let (mut prompt, mut closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-value");
    for part in ["reach", "weight"] {
        cx.simulate_keystrokes("enter");
        reads_anew(&yard, (std::slice::from_ref(&row), &[]), &view, cx);
        let up = view.read_with(cx, |v, _| v.unlocks.len());
        assert_eq!(
            (up, closed.get()),
            (1, false),
            "{part}: nothing changed yet"
        );
        match part {
            "reach" => row["secret"]["reach"] = json!(["read by: every agent of the yard"]),
            _ => row["weight"] = weighed("credential", "gives it to every agent of the yard"),
        }
        reads_anew(&yard, (std::slice::from_ref(&row), &[]), &view, cx);
        assert!(closed.get(), "{part}");
        passes(&prompt, cx);
        frames(cx);
        assert!(yard.asked("GiveSecret").is_empty());
        assert_eq!(secret_field(&view, cx).0, "the-value");
        assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::UNLOCK_CHANGED);
        (prompt, closed) = unlock_stands_until(&view, cx);
    }
}

/// So are those of the commands that run after its own.
#[gpui::test]
fn a_prompt_is_good_for_what_follows_its_command(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut follows = follows_of_run();
    let mut row = queued_run("", false);
    row["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
    row["follows"] = follows.clone();
    yard.answer("UserAsks", &queue(std::slice::from_ref(&row)));
    let on_bead = |follows: &Value| {
        let bead = weighty_run_bead(Some(follows.clone()), "open");
        let mut bead: Value = serde_json::from_str(&bead).unwrap();
        bead["result"]["asks"][0]["run"] = run_of();
        bead.to_string()
    };
    yard.answer("Bead", &on_bead(&follows));
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    cx.simulate_resize(gpui::size(px(1200.), px(1600.)));
    frames(cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    click_on(cx, "approve bead-s 7");
    reads_anew(&yard, (std::slice::from_ref(&row), &[]), &view, cx);
    assert!(view.read_with(cx, |v, _| v.approving.is_some()) && !closed.get());
    follows[0]["does"] = json!(["reads every mail of airy."]);
    row["follows"] = follows.clone();
    yard.answer("Bead", &on_bead(&follows));
    noted(&yard, 21, "bead-s");
    reads_anew(&yard, (&[row], &[]), &view, cx);
    wait_reread(cx, "the prompt gone", |cx| {
        cx.update(|window, _| window.refresh());
        closed.get()
    });
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::UNLOCK_CHANGED);
}

/// A value that stands in the field as its ask is put aside from another device
/// is dropped, and the window says so. Where the person leaves the card, or puts
/// the ask aside themselves, the value goes without a word.
#[gpui::test]
fn a_value_whose_ask_waits_no_more_is_said_to_be_dropped(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    let row = |state: &str| queued_secret(&["BOOKS_TOKEN"], 7, state, &[]);
    let types = |cx: &mut VisualTestContext| {
        super::declines::to_card(&view, "bead-s", cx);
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        cx.simulate_keystrokes("i");
        cx.simulate_input("the-value");
        assert_eq!(secret_field(&view, cx).0, "the-value");
    };
    types(cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Conversation("yardmaster".into()), window, cx)
    });
    reads_anew(&yard, (&[row("")], &[]), &view, cx);
    assert_eq!(secret_field(&view, cx).0, "");
    assert_eq!(notice(&view, cx), "");

    for own in [true, false] {
        types(cx);
        if own {
            yard.answer("DeferAsk", "{}");
            click_on(cx, "later bead-s 7");
            wait(cx, "it put aside", |_| !yard.asked("DeferAsk").is_empty());
            frames(cx);
        }
        reads_anew(&yard, (&[], &[row("put aside")]), &view, cx);
        assert_eq!(secret_field(&view, cx).0, "");
        assert_eq!(notice(&view, cx) == asks::VALUE_GONE, !own, "own: {own}");
        reads_anew(&yard, (&[row("")], &[]), &view, cx);
    }
}

/// So is one on a card of the history, once its ask is declined elsewhere.
#[gpui::test]
fn a_value_on_a_card_put_aside_goes_as_it_is_declined_elsewhere(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = secret_put_aside(&yard, &file, cx);
    let row = |ask: u64, state: &str| queued_secret(&["BOOKS_TOKEN"], ask, state, &[]);
    reads_anew(&yard, (&[row(6, "")], &[row(7, "declined")]), &view, cx);
    assert_eq!(secret_field(&view, cx).0, "");
    assert_eq!(notice(&view, cx), asks::VALUE_GONE);
}

/// The window on the secret ask 7 of bead-s, which was put aside, with a value
/// typed in its field. Ask 6 of the bead is open.
fn secret_put_aside<'a>(
    yard: &Yard,
    file: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let names = ["BOOKS_TOKEN"];
    let row = |ask: u64, state: &str| queued_secret(&names, ask, state, &[]);
    let asks = json!({"open": [row(6, "")], "decided": [row(7, "put aside")]});
    yard.answer("UserAsks", &json!({ "result": asks }).to_string());
    let mut bead: Value = serde_json::from_str(&bead_secret(&names, &[6, 7])).unwrap();
    bead["result"]["asks"][1]["state"] = json!("put aside");
    yard.answer("Bead", &bead.to_string());
    let at = env_on(yard, file);
    let (view, cx) = opened_on_the_ask(at, file, cx);
    in_history(&view, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-value");
    assert_eq!(secret_field(&view, cx).0, "the-value");
    (view, cx)
}

/// The card of a secret that was put aside stays the open one as its ask comes
/// back, before an older one of its bead, and what is typed on it stays.
#[gpui::test]
fn a_card_put_aside_stays_open_with_its_value_as_it_comes_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = secret_put_aside(&yard, &file, cx);
    // In a low window its pane is scrolled down to the field.
    cx.simulate_resize(gpui::size(px(960.), px(420.)));
    frames(cx);
    let at = view.update(cx, |v, cx| {
        let at = gpui::point(px(0.), px(-30.));
        assert!(v.decision.max_offset().y > px(30.));
        v.decision.set_offset(at);
        cx.notify();
        at
    });
    frames(cx);
    let row = |ask: u64| queued_secret(&["BOOKS_TOKEN"], ask, "", &[]);
    yard.answer("Bead", &bead_secret(&["BOOKS_TOKEN"], &[6, 7]));
    reads_anew(&yard, (&[row(6), row(7)], &[]), &view, cx);
    assert_eq!(view.read_with(cx, |v, _| v.decision.offset()), at);
    let open = view.read_with(cx, |v, _| v.open_ask());
    assert_eq!(open, Some(("bead-s".to_string(), 7)));
    assert_eq!(secret_field(&view, cx).0, "the-value");
    assert_eq!(notice(&view, cx), "");
    assert!(drawn(cx, "decide open bead-s 7"));
}

/// "Not given yet" does not stand on a card that was given to since.
#[gpui::test]
fn a_value_typed_anew_is_not_asked_for_on_a_card_that_was_given_to(cx: &mut TestAppContext) {
    warned_and_given_to(asks::UNLOCK_TYPED, cx);
}

/// Nor does "Not sent: this changed", also where it asks for the value anew.
#[gpui::test]
fn no_card_that_was_given_to_is_said_to_have_changed(cx: &mut TestAppContext) {
    warned_and_given_to(asks::UNLOCK_CHANGED, cx);
}

/// A prompt for a value ends with the `warning`, and the ask is given to from
/// another device then: its card in the history says nothing of it.
fn warned_and_given_to(warning: &str, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    let (_prompt, _) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    match warning {
        asks::UNLOCK_TYPED => cx.simulate_input("another"),
        // For another name, so that the value is to be typed anew as well.
        _ => {
            let (row, bead) = weighty_secret(&["MAIL_TOKEN"], "");
            yard.answer("Bead", &bead);
            reads_anew(&yard, (&[row], &[]), &view, cx);
        }
    }
    frames(cx);
    assert!(refused_of(&view, cx, "bead-s", 7).starts_with(warning));
    let (row, bead) = weighty_secret(&["MAIL_TOKEN"], "answered");
    yard.answer("Bead", &bead);
    reads_anew(&yard, (&[], &[row]), &view, cx);
    in_history(&view, cx);
    assert!(!drawn(cx, "refused bead-s 7"));
}

/// Return with nothing picked sends the recommended answer: its prompt goes as
/// the yard recommends another, and the card says so.
#[gpui::test]
fn a_prompt_goes_as_another_answer_is_recommended(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let recommends = |option: u64| {
        let mut bead: Value = serde_json::from_str(&bead_mapping()).unwrap();
        bead["result"]["asks"][0]["recommend"] = json!(option);
        bead.to_string()
    };
    yard.answer("UserAsks", &queue(&[queued_mapping(7)]));
    yard.answer("Bead", &recommends(1));
    let at = env_on(&yard, &file);
    let (view, cx) = opened_on_the_ask(at, &file, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert_eq!(view.read_with(cx, |v, _| v.unlocks.len()), 1);
    yard.answer("Bead", &recommends(2));
    noted(&yard, 21, "bead-s");
    wait_reread(cx, "the prompt gone", |cx| {
        cx.update(|window, _| window.refresh());
        closed.get()
    });
    passes(&prompt, cx);
    frames(cx);
    assert!(yard.asked("AnswerAsk").is_empty());
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::UNLOCK_CHANGED);
    assert_eq!(notice(&view, cx), "");
}

/// A prompt whose card is not in view as its question changes says so over the
/// window, with the question it is of.
#[gpui::test]
fn a_prompt_that_goes_out_of_view_says_so_over_the_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, _prompt, closed, cx) = picked_under_a_prompt(&yard, &file, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Conversation("yardmaster".into()), window, cx)
    });
    frames(cx);
    assert!(!closed.get());
    let mut other = queued_mapping(7);
    other["identity"]["sender"] = json!("U111");
    reads_anew(&yard, (&[other], &[]), &view, cx);
    assert!(closed.get());
    let says = format!("ask 7 on bead-s: {}", asks::UNLOCK_CHANGED);
    assert_eq!(notice(&view, cx), says);
    assert_eq!(refused_of(&view, cx, "bead-s", 7), asks::UNLOCK_CHANGED);
}

/// A yard that is opened anew while a value waits for its prompt says that
/// nothing was sent, by the name it has then: it may be `renamed` meanwhile.
fn opened_anew_under_a_prompt(renamed: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    if renamed {
        view.update_in(cx, |v, window, cx| {
            v.adding = Some(Adding::Rename(v.yard.clone()));
            (v.yard_name).update(cx, |field, cx| field.set_value("shed", window, cx));
        });
        view.update(cx, |v, cx| v.rename_yard(cx));
        frames(cx);
    }
    assert!(!closed.get());
    let name = view.read_with(cx, |v, _| v.yard.clone());
    assert_eq!(name == "shed", renamed);
    view.update(cx, |v, cx| v.reopen_anew(Some(&name), cx));
    wait(cx, "the bead read again", |cx| {
        view.read_with(cx, |v, _| v.model.is_some()) && has_bead(&view, cx, "bead-s")
    });
    frames(cx);
    assert!(closed.get());
    let says = notice(&view, cx);
    let begins = format!("Not sent: the connection to {name} ");
    assert!(says.starts_with(&begins), "{says}");
    assert!(yard.asked("GiveSecret").is_empty());
}

#[gpui::test]
fn a_prompt_of_a_yard_opened_anew_says_that_nothing_was_sent(cx: &mut TestAppContext) {
    opened_anew_under_a_prompt(false, cx);
}

#[gpui::test]
fn a_prompt_of_a_yard_with_another_name_says_that_one(cx: &mut TestAppContext) {
    opened_anew_under_a_prompt(true, cx);
}

/// The same of a yard that the environment names, which is in no list.
#[gpui::test]
fn a_prompt_of_the_environment_s_yard_says_that_nothing_was_sent(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start_tcp();
    a_yard_of_jo(&yard);
    let (row, bead) = weighty_secret(&["BOOKS_TOKEN"], "");
    yard.answer("UserAsks", &queue(&[row]));
    yard.answer("Bead", &bead);
    let token = dir.path().join("mac.token");
    yard::keep_token(&token, crate::fake::TOKEN).unwrap();
    let env = Env {
        yard: Some(yard.address().to_string()),
        token_file: Some(token),
        socket: dir.path().join("yard.sock"),
    };
    let (view, cx) = opened_on_the_ask(env, &file, cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert!(!closed.get());
    view.update(cx, |v, cx| v.reopen_anew(None, cx));
    wait(cx, "the yard again", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    frames(cx);
    assert!(closed.get());
    let says = notice(&view, cx);
    assert!(says.starts_with("Not sent: the connection to "), "{says}");
}

/// An event of the yard has the open asks read alone, which does not say what
/// became of one that is gone from them: the window says no more than it knows.
#[gpui::test]
fn an_ask_put_aside_elsewhere_is_not_said_to_be_dealt_with(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, _prompt, closed, cx) = picked_under_a_prompt(&yard, &file, cx);
    let open = json!({"result": {"open": [queued_mapping(8)]}}).to_string();
    yard.answer("UserOpenAsks", &open);
    yard.answer("Bead", &mapping_bead("put aside"));
    noted(&yard, 21, "bead-s");
    wait_reread(cx, "the prompt gone", |cx| {
        cx.update(|window, _| window.refresh());
        closed.get()
    });
    assert_eq!(
        notice(&view, cx),
        "Not sent: this was put aside or dealt with elsewhere meanwhile."
    );
}

/// A prompt that is cancelled while the settings stand over its card puts the
/// value in no field that nobody sees: the card says to type it anew. So does
/// one that goes there by itself.
#[gpui::test]
fn a_value_whose_prompt_ends_under_the_settings_is_typed_anew(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    let changed = format!("{} Then type the value anew.", asks::UNLOCK_CHANGED);
    for says in [asks::VALUE_UNSEEN, &changed] {
        let (prompt, _) = unlock_stands_until(&view, cx);
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        cx.simulate_keystrokes("i");
        cx.simulate_input("the-value");
        cx.simulate_keystrokes("enter");
        frames(cx);
        assert_eq!(view.read_with(cx, |v, _| v.unlocks.len()), 1);
        view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
        frames(cx);
        if says == asks::VALUE_UNSEEN {
            prompt.try_send(false).unwrap();
        } else {
            let (mut row, bead) = weighty_secret(&["BOOKS_TOKEN"], "");
            row["weight"] = weighed("credential", "gives it to every agent");
            yard.answer("Bead", &bead);
            reads_anew(&yard, (&[row], &[]), &view, cx);
        }
        frames(cx);
        assert_eq!(secret_field(&view, cx).0, "");
        view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
        frames(cx);
        assert_eq!(secret_field(&view, cx).0, "");
        assert!(drawn(cx, "refused bead-s 7"));
        assert_eq!(refused_of(&view, cx, "bead-s", 7), says);
    }
    assert!(yard.asked("GiveSecret").is_empty());
}

/// Esc in a secret's field takes the prompt of its value away: passed all the
/// same nothing is given, and nothing of it is kept.
#[gpui::test]
fn esc_in_a_secret_s_field_takes_its_prompt_away(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert!(!closed.get());
    cx.simulate_keystrokes("escape");
    frames(cx);
    assert!(closed.get());
    passes(&prompt, cx);
    frames(cx);
    assert!(yard.asked("GiveSecret").is_empty());
    assert_eq!(secret_field(&view, cx).0, "");
}

/// The secret ask 7 in a yard, and a second yard beside it in the list.
fn beside_a_second_yard<'a>(
    dir: &std::path::Path,
    (near, second): (&Yard, &Yard),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(near);
    let row = queued_secret(&["BOOKS_TOKEN"], 7, "", &[]);
    near.answer("UserAsks", &queue(&[row]));
    near.answer("Bead", &bead_secret(&["BOOKS_TOKEN"], &[7]));
    a_second_yard_of_jo(second);
    let file = dir.join("footplate/settings.json");
    Settings::default()
        .with_yard(None, listed("second home", second, &file), Some(&file))
        .unwrap()
        .write(&file)
        .unwrap();
    let (view, cx) = opened_on_the_ask(env_on(near, &file), &file, cx);
    wait(cx, "what waits in the other", |cx| {
        view.read_with(cx, |v, _| v.held.values().any(|h| h.model.is_some()))
    });
    (view, cx)
}

/// A value the person leaves with its yard was dropped by nobody else: nothing
/// is said of it in the next one, and what is typed there at once stands.
#[gpui::test]
fn a_value_left_with_its_yard_cuts_nothing_in_the_next(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = beside_a_second_yard(dir.path(), (&near, &second), cx);
    let clock = hold_cards(&view, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-value");
    assert_eq!(secret_field(&view, cx).0, "the-value");
    later(&clock, 5_000);
    cx.simulate_keystrokes("secondary-2");
    frames(cx);
    let yard = view.read_with(cx, |v, _| v.yard.clone());
    assert_eq!(yard, "second home");
    assert_eq!(notice(&view, cx), "");
    to_chat(&view, cx);
    for letter in ["h", "e", "l", "l", "o"] {
        later(&clock, 150);
        cx.simulate_input(letter);
        let_go(cx, letter);
    }
    frames(cx);
    assert_eq!(typed(&view, cx), "hello");
    assert_eq!(secret_field(&view, cx).0, "");
}

/// Two yards may have an ask of the same bead and number: nothing is said of the
/// one's in the other, and what is typed there at once is taken.
#[gpui::test]
fn a_value_left_with_its_yard_is_not_said_to_be_dropped_by_the_next(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = beside_a_second_yard(dir.path(), (&near, &second), cx);
    let row = queued_secret(&["MAIL_TOKEN"], 7, "", &[]);
    second.answer("Bead", &bead_secret(&["MAIL_TOKEN"], &[7]));
    let clock = hold_cards(&view, cx);
    cx.simulate_keystrokes("secondary-2");
    let_go(cx, "2");
    reads_anew(&second, (&[row], &[]), &view, cx);
    to_card(&view, "bead-s", cx);
    cx.simulate_keystrokes("secondary-1");
    let_go(cx, "1");
    frames(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    later(&clock, 5_000);
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-value");
    assert_eq!(secret_field(&view, cx).0, "the-value");
    later(&clock, 5_000);
    cx.simulate_keystrokes("secondary-2");
    let_go(cx, "2");
    frames(cx);
    let open = view.read_with(cx, |v, _| (v.yard.clone(), v.open_ask()));
    let at = ("bead-s".to_string(), 7);
    assert_eq!(open, ("second home".to_string(), Some(at)));
    assert_eq!(refused_of(&view, cx, "bead-s", 7), "");
    cx.simulate_keystrokes("i");
    for letter in ["n", "e", "w"] {
        later(&clock, 150);
        cx.simulate_keystrokes(letter);
        let_go(cx, letter);
        frames(cx);
    }
    assert_eq!(secret_field(&view, cx).0, "new");
}

/// A yard that is taken from the list while a prompt of it is up says why it is
/// gone, and not to answer there again.
fn removed_under_a_prompt(by_its_owner: bool, says: &str, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = beside_a_second_yard(dir.path(), (&near, &second), cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    let (row, bead) = weighty_secret(&["BOOKS_TOKEN"], "");
    near.answer("Bead", &bead);
    reads_anew(&near, (&[row], &[]), &view, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert_eq!(view.read_with(cx, |v, _| v.unlocks.len()), 1);
    view.update(cx, |v, cx| {
        let name = v.yard.clone();
        if !by_its_owner {
            return v.remove_yard(&name, cx);
        }
        let entry = v.settings.yards.iter_mut().find(|y| y.name == name);
        let entry = entry.unwrap();
        entry.address = "127.0.0.1:9".into();
        entry.session_file = "yard-near.session".into();
        entry.account = "jo@example.test".into();
        entry.handle = "jo".into();
        entry.edge_yard = "alice/lab".into();
        v.yard_removed(&name, cx);
    });
    frames(cx);
    assert!(closed.get());
    let said = notice(&view, cx);
    assert!(said.contains(says), "{said}");
}

#[gpui::test]
fn a_yard_removed_under_a_prompt_says_that_it_is_removed(cx: &mut TestAppContext) {
    removed_under_a_prompt(false, "is removed from the list", cx);
}

#[gpui::test]
fn a_yard_taken_away_under_a_prompt_says_who_did(cx: &mut TestAppContext) {
    removed_under_a_prompt(true, "alice removed your access", cx);
}

/// Decide is come back to on the question it was left on, with what is typed on
/// it, where an older one of the same bead came back meanwhile: while its card
/// was open, or once another view showed.
fn back_in_decide(meanwhile: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let all: Value = serde_json::from_str(&asks_three()).unwrap();
    let rows = all["result"]["open"].as_array().unwrap().clone();
    yard.answer("UserAsks", &queue(&rows[1..2]));
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    to_card(&view, "bead-a", cx);
    let open =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.open_ask().map(|(_, ask)| ask));
    assert_eq!(open(cx), Some(4));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("half a word");
    if !meanwhile {
        reads_anew(&yard, (&rows[..2], &[]), &view, cx);
        assert_eq!(open(cx), Some(4));
    }
    cx.simulate_keystrokes("secondary-[");
    frames(cx);
    assert_eq!(open(cx), None);
    if meanwhile {
        reads_anew(&yard, (&rows[..2], &[]), &view, cx);
    }
    cx.simulate_keystrokes("secondary-]");
    frames(cx);
    assert_eq!(open(cx), Some(4));
    assert_eq!(typed(&view, cx), "half a word");
}

#[gpui::test]
fn decide_is_come_back_to_on_the_ask_it_was_left_on(cx: &mut TestAppContext) {
    back_in_decide(false, cx);
}

#[gpui::test]
fn an_older_ask_that_came_meanwhile_does_not_take_its_place(cx: &mut TestAppContext) {
    back_in_decide(true, cx);
}

/// So is a yard: on the question it was left on, though an older one of the same
/// bead came back while another yard showed.
#[gpui::test]
fn a_yard_is_come_back_to_on_the_ask_it_was_left_on(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = beside_a_second_yard(dir.path(), (&near, &second), cx);
    let all: Value = serde_json::from_str(&asks_three()).unwrap();
    let rows = all["result"]["open"].as_array().unwrap().clone();
    near.answer("Bead", &bead_three());
    reads_anew(&near, (&rows[1..2], &[]), &view, cx);
    to_card(&view, "bead-a", cx);
    let open = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.open_ask());
    let at = Some(("bead-a".to_string(), 4));
    assert_eq!(open(cx), at);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("half a word");
    let session = view.read_with(cx, |v, _| v.session);
    cx.simulate_keystrokes("secondary-2");
    frames(cx);
    let asks = json!({"open": rows[..2], "decided": []});
    near.answer("UserAsks", &json!({ "result": asks }).to_string());
    let read = OpenQueue::whole(serde_json::from_value(asks).unwrap());
    view.update(cx, |v, cx| {
        let stamp = v.stamp_in(session);
        assert!(v.queue_in(session, stamp, read, cx));
    });
    frames(cx);
    cx.simulate_keystrokes("secondary-1");
    frames(cx);
    assert_eq!(open(cx), at);
    assert_eq!(typed(&view, cx), "half a word");
}

/// A card under Put Aside that was open as Decide was left is come back to where
/// its question waits again by now: among the ones that wait, with its own card.
#[gpui::test]
fn a_put_aside_card_that_waits_again_is_come_back_to(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let all: Value = serde_json::from_str(&asks_three()).unwrap();
    let rows = all["result"]["open"].as_array().unwrap().clone();
    let mut aside = rows[1].clone();
    aside["state"] = json!("put aside");
    let whole = json!({"open": rows[..1], "decided": [aside]});
    yard.answer("UserAsks", &json!({ "result": whole }).to_string());
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| {
            (v.model.as_ref()).is_some_and(|m| m.decided_count() == 1)
        })
    });
    to_decisions(&view, cx);
    view.update(cx, |v, _| {
        v.decide_section = super::decide::DecideSection::Aside
    });
    open_decided(&view, cx, "bead-a", 4);
    frames(cx);
    let at = Some(("bead-a".to_string(), 4));
    assert_eq!(view.read_with(cx, |v, _| v.open_ask()), at);
    cx.simulate_keystrokes("secondary-[");
    frames(cx);
    reads_anew(&yard, (&rows[..2], &[]), &view, cx);
    cx.simulate_keystrokes("secondary-]");
    frames(cx);
    let stands = view.read_with(cx, |v, _| (v.open_ask(), v.decide_history_list()));
    assert_eq!(stands, (at, false));
}
