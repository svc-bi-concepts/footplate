//! Window tests of when a prompt of the system's unlock goes by itself: once
//! its card would send another thing than it was asked for, or nothing. And of a
//! secret's value, which goes under the name that it was typed for alone.

use super::*;

use super::answer_in_place::queue;
use super::declines::{passes, unlock_stands_until};
use super::read_first::noted;
#[cfg(unix)]
use super::seams::{lost_and_found, watched};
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

/// A value that stands in the field goes with the name, and with the source, it
/// was typed for, and Return gives nothing then. Asked for in other words alone
/// it stays.
#[gpui::test]
fn a_value_in_the_field_goes_with_the_name_it_was_typed_for(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    cx.simulate_keystrokes("escape i");
    let wants = |source: &str, name: &str, line: &str| json!({"source": source, "env": [name], "line": line});
    for (seq, other, stays) in [
        (21, wants("books", "BOOKS_TOKEN", "Set in books.env"), true),
        (22, wants("books", "MAIL_TOKEN", "Set in books.env"), false),
        (23, wants("mail", "MAIL_TOKEN", "Set in books.env"), false),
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
    assert_eq!(notice(&view, cx), asks::UNLOCK_DEALT);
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
    assert_eq!(notice(&view, cx), asks::UNLOCK_ASIDE);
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
