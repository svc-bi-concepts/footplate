use super::*;

use super::answer_in_place::queue;
use super::decide_cards::{hold_cards, later, let_go};
use super::declines::{to_card, unlock_stands_until};
use super::read_first::frames;
#[cfg(unix)]
use super::seams::{lost_and_found, watched};
use crate::api::OpenQueue;

fn reads(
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

fn other_secret(ask: u64) -> Value {
    let mut row = queued_secret(&["MAIL_TOKEN"], ask, "", &[]);
    row["bead"] = json!("bead-t");
    row["bead_title"] = json!("The mail");
    row
}

fn two_secrets(yard: &Yard) {
    a_yard_of_jo(yard);
    yard.answer(
        "UserAsks",
        &queue(&[queued_secret(&["BOOKS_TOKEN"], 7, "", &[]), other_secret(9)]),
    );
    yard.answer("Bead", &bead_secret(&["BOOKS_TOKEN"], &[7]));
    let mut bead: Value = serde_json::from_str(&bead_secret(&["MAIL_TOKEN"], &[9])).unwrap();
    bead["result"]["id"] = json!("bead-t");
    bead["result"]["title"] = json!("The mail");
    yard.answer_for("Bead", "bead", "bead-t", &bead.to_string());
}

fn given_elsewhere() -> Value {
    queued_secret(&["BOOKS_TOKEN"], 7, "answered", &["BOOKS_TOKEN"])
}

/// Card of ask 7 opened again (its bead read already), a value typed, and the
/// ask given to elsewhere as the queue is read.
fn revisited(revisit: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    two_secrets(&yard);
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    let clock = hold_cards(&view, cx);
    to_card(&view, "bead-s", cx);
    if revisit {
        to_card(&view, "bead-t", cx);
        to_card(&view, "bead-s", cx);
    }
    frames(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    later(&clock, 5_000);
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-");
    println!("secret_open {:?}", view.read_with(cx, |v, _| v.secret_open));
    assert_eq!(secret_field(&view, cx).0, "the-");
    later(&clock, 200);
    reads(&yard, (&[other_secret(9)], &[given_elsewhere()]), &view, cx);
    let open = view.read_with(cx, |v, _| v.open_ask());
    println!("open {open:?} notice {:?}", notice(&view, cx));
    let keys = view.update_in(cx, |v, window, cx| {
        v.secret.focus_handle(cx).is_focused(window)
    });
    println!("field focused {keys}");
    for letter in ["v", "a", "l", "u", "e"] {
        later(&clock, 200);
        cx.simulate_keystrokes(letter);
        frames(cx);
    }
    let field = secret_field(&view, cx).0;
    println!("field {field:?}");
    later(&clock, 200);
    cx.simulate_keystrokes("enter");
    frames(cx);
    println!("given {:?}", yard.asked("GiveSecret"));
    assert_eq!(
        (notice(&view, cx).as_str(), field.as_str()),
        (asks::VALUE_GONE, "")
    );
}

#[gpui::test]
fn zz_a_first_visit(cx: &mut TestAppContext) {
    revisited(false, cx);
}

#[gpui::test]
fn zz_b_revisit(cx: &mut TestAppContext) {
    revisited(true, cx);
}

/// The same where the yard was away as it was given to.
#[cfg(unix)]
fn lost(revisit: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = |gone: bool| {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        two_secrets(&yard);
        if gone {
            let asks = json!({"open": [other_secret(9)], "decided": [given_elsewhere()]});
            yard.answer("UserAsks", &json!({ "result": asks }).to_string());
            yard.answer(
                "UserOpenAsks",
                &json!({ "result": {"open": [other_secret(9)]} }).to_string(),
            );
        }
        yard
    };
    let yard = start(false);
    let (view, cx) = watched(&dir, cx);
    let clock = hold_cards(&view, cx);
    to_card(&view, "bead-s", cx);
    if revisit {
        to_card(&view, "bead-t", cx);
        to_card(&view, "bead-s", cx);
    }
    frames(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    later(&clock, 5_000);
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-");
    assert_eq!(secret_field(&view, cx).0, "the-");
    println!("secret_open {:?}", view.read_with(cx, |v, _| v.secret_open));
    let yard = lost_and_found(yard, || start(true), &view, cx);
    frames(cx);
    let open = view.read_with(cx, |v, _| v.open_ask());
    println!("open {open:?} notice {:?}", notice(&view, cx));
    for letter in ["v", "a", "l", "u", "e"] {
        later(&clock, 200);
        cx.simulate_keystrokes(letter);
        frames(cx);
    }
    let field = secret_field(&view, cx).0;
    println!("field {field:?} notice {:?}", notice(&view, cx));
    println!("given {:?}", yard.asked("GiveSecret"));
    assert_eq!(
        (notice(&view, cx).as_str(), field.as_str()),
        (asks::VALUE_GONE, "")
    );
}

#[cfg(unix)]
#[gpui::test]
fn zz_c_lost_first_visit(cx: &mut TestAppContext) {
    lost(false, cx);
}

#[cfg(unix)]
#[gpui::test]
fn zz_d_lost_revisit(cx: &mut TestAppContext) {
    lost(true, cx);
}

/// The whole of it: after a pause Return gives the rest of the value for the
/// other ask.
#[cfg(unix)]
#[gpui::test]
fn zz_e_rest_is_given_for_the_other(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = |gone: bool| {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        two_secrets(&yard);
        yard.answer("GiveSecret", r#"{"result": {"given": ["MAIL_TOKEN"]}}"#);
        if gone {
            let asks = json!({"open": [other_secret(9)], "decided": [given_elsewhere()]});
            yard.answer("UserAsks", &json!({ "result": asks }).to_string());
        }
        yard
    };
    let yard = start(false);
    let (view, cx) = watched(&dir, cx);
    let clock = hold_cards(&view, cx);
    to_card(&view, "bead-s", cx);
    // To the conversations and back, by the keys along the rail.
    cx.simulate_keystrokes("secondary-[");
    let_go(cx, "[");
    frames(cx);
    cx.simulate_keystrokes("secondary-]");
    let_go(cx, "]");
    frames(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.open_ask()),
        Some(("bead-s".to_string(), 7))
    );
    later(&clock, 5_000);
    cx.simulate_keystrokes("i");
    let_go(cx, "i");
    cx.simulate_input("the-");
    let yard = lost_and_found(yard, || start(true), &view, cx);
    frames(cx);
    for letter in ["v", "a", "l", "u", "e"] {
        later(&clock, 200);
        cx.simulate_keystrokes(letter);
        let_go(cx, letter);
        frames(cx);
    }
    // A moment to find Return.
    later(&clock, 700);
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    frames(cx);
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        cx.run_until_parked();
    }
    println!(
        "notice {:?} given {:?}",
        notice(&view, cx),
        yard.asked("GiveSecret")
    );
    assert!(yard.asked("GiveSecret").is_empty());
}

/// The same where the yard tells by its stream that it was given to.
#[gpui::test]
fn zz_f_told_by_the_stream(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    two_secrets(&yard);
    let (view, cx) = watching_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    let _clock = hold_cards(&view, cx);
    to_card(&view, "bead-s", cx);
    to_card(&view, "bead-t", cx);
    to_card(&view, "bead-s", cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-");
    let asks = json!({"open": [other_secret(9)], "decided": [given_elsewhere()]});
    yard.answer("UserAsks", &json!({ "result": asks }).to_string());
    super::read_first::noted(&yard, 41, "bead-s");
    wait_reread(cx, "the other card", |cx| {
        view.read_with(cx, |v, _| v.open_ask()) == Some(("bead-t".to_string(), 9))
    });
    frames(cx);
    assert_eq!(notice(&view, cx), asks::VALUE_GONE);
}

/// A value for the new name, once the first was cut, and its ask given to
/// elsewhere.
#[gpui::test]
fn zz_g_after_another_name(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    two_secrets(&yard);
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    let clock = hold_cards(&view, cx);
    to_card(&view, "bead-s", cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-");
    reads(
        &yard,
        (
            &[queued_secret(&["POST_TOKEN"], 7, "", &[]), other_secret(9)],
            &[],
        ),
        &view,
        cx,
    );
    println!(
        "refused {:?} secret_open {:?}",
        refused_of(&view, cx, "bead-s", 7),
        view.read_with(cx, |v, _| v.secret_open)
    );
    later(&clock, 5_000);
    cx.simulate_input("post-");
    assert_eq!(secret_field(&view, cx).0, "post-");
    reads(&yard, (&[other_secret(9)], &[given_elsewhere()]), &view, cx);
    assert_eq!(notice(&view, cx), asks::VALUE_GONE);
}

/// Two yards with the same bead and ask, which want another name each.
#[gpui::test]
fn zz_h_two_yards_same_numbers(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let file = dir.path().join("footplate/settings.json");
    for (yard, name) in [(&near, "BOOKS_TOKEN"), (&second, "MAIL_TOKEN")] {
        a_yard_of_jo(yard);
        yard.answer("UserAsks", &queue(&[queued_secret(&[name], 7, "", &[])]));
        yard.answer("Bead", &bead_secret(&[name], &[7]));
    }
    Settings::default()
        .with_yard(None, listed("second home", &second, &file), Some(&file))
        .unwrap()
        .write(&file)
        .unwrap();
    let (view, cx) = opened_on_the_ask(env_on(&near, &file), &file, cx);
    wait(cx, "what waits in the other", |cx| {
        view.read_with(cx, |v, _| v.held.values().any(|h| h.model.is_some()))
    });
    let clock = hold_cards(&view, cx);
    let at = Some(("bead-s".to_string(), 7));
    // Its card open in either.
    cx.simulate_keystrokes("secondary-2");
    frames(cx);
    to_card(&view, "bead-s", cx);
    later(&clock, 5_000);
    cx.simulate_keystrokes("secondary-1");
    frames(cx);
    assert_eq!(view.read_with(cx, |v, _| v.open_ask()), at);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    later(&clock, 5_000);
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-value");
    assert_eq!(secret_field(&view, cx).0, "the-value");
    later(&clock, 5_000);
    cx.simulate_keystrokes("secondary-2");
    let_go(cx, "2");
    frames(cx);
    assert_eq!(view.read_with(cx, |v, _| v.open_ask()), at);
    let said = refused_of(&view, cx, "bead-s", 7);
    println!(
        "yard {} said {said:?} notice {:?}",
        view.read_with(cx, |v, _| v.yard.clone()),
        notice(&view, cx)
    );
    cx.simulate_keystrokes("i");
    let_go(cx, "i");
    frames(cx);
    for letter in ["n", "e", "w"] {
        later(&clock, 150);
        cx.simulate_keystrokes(letter);
        let_go(cx, letter);
        frames(cx);
    }
    let field = secret_field(&view, cx).0;
    assert_eq!((said.as_str(), field.as_str()), ("", "new"));
}

/// The yard is left on ask 4 of three, an older one comes back, and the yard is
/// shown again.
#[gpui::test]
fn zz_i_another_yard_and_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let file = dir.path().join("footplate/settings.json");
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    let all: Value = serde_json::from_str(&asks_three()).unwrap();
    let rows = all["result"]["open"].as_array().unwrap().clone();
    near.answer("UserAsks", &queue(&rows[1..2]));
    near.answer("Bead", &bead_three());
    Settings::default()
        .with_yard(None, listed("second home", &second, &file), Some(&file))
        .unwrap()
        .write(&file)
        .unwrap();
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "what waits in the other", |cx| {
        view.read_with(cx, |v, _| {
            v.model.is_some() && v.held.values().any(|h| h.model.is_some())
        })
    });
    to_card(&view, "bead-a", cx);
    let open =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.open_ask().map(|(_, ask)| ask));
    assert_eq!(open(cx), Some(4));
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
    assert_eq!(
        (open(cx), typed(&view, cx).as_str()),
        (Some(4), "half a word")
    );
}

/// A yard named by the environment opened anew under a prompt of it.
#[gpui::test]
fn zz_j_environments_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start_tcp();
    a_yard_of_jo(&yard);
    let mut row = queued_secret(&["BOOKS_TOKEN"], 7, "", &[]);
    row["weight"] = weighed("credential", "gives a credential");
    yard.answer("UserAsks", &queue(&[row]));
    let mut bead: Value = serde_json::from_str(&bead_secret(&["BOOKS_TOKEN"], &[7])).unwrap();
    bead["result"]["asks"][0]["weight"] = weighed("credential", "gives a credential");
    yard.answer("Bead", &bead.to_string());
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
    assert_eq!(view.read_with(cx, |v, _| v.unlocks.len()), 1);
    view.update(cx, |v, cx| v.reopen_anew(None, cx));
    wait(cx, "the yard again", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    frames(cx);
    assert!(closed.get());
    let said = notice(&view, cx);
    assert!(said.contains("ended while the unlock"), "{said:?}");
}

/// Any order of leaving Decide, coming back, presses and reads: the card is the
/// one that was left or pressed, and an open one.
#[gpui::test]
fn zz_k_any_order(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let all: Vec<(&str, u64)> = vec![
        ("bead-a", 3),
        ("bead-a", 4),
        ("bead-a", 5),
        ("bead-b", 6),
        ("bead-b", 7),
        ("bead-c", 8),
    ];
    let row = |(bead, ask): (&str, u64), state: &str| {
        let mut row = json!({"bead": bead, "bead_title": bead, "topic": "", "ask": ask,
            "question": format!("Question {ask}?"), "asker": "yardmaster",
            "since": format!("2026-10-10T1{ask}:00:00Z")});
        if !state.is_empty() {
            row["state"] = json!(state);
        }
        row
    };
    for bead in ["bead-a", "bead-b", "bead-c"] {
        let asks: Vec<Value> = (all.iter().filter(|(b, _)| *b == bead))
            .map(|(_, ask)| {
                json!({"ask": ask, "to": "jo", "asker": "yardmaster",
                "since": "2026-10-10T10:00:00Z", "question": format!("Question {ask}?"),
                "context": [], "options": [{"label": "Yes"}, {"label": "No"}], "state": "open"})
            })
            .collect();
        yard.answer_for(
            "Bead",
            "bead",
            bead,
            &json!({"result": {"id": bead, "title": bead,
            "body": "b", "stage": "new", "labels": [], "notes": [], "asks": asks}})
            .to_string(),
        );
    }
    let rows: Vec<Value> = all.iter().map(|at| row(*at, "")).collect();
    yard.answer("UserAsks", &queue(&rows));
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    let mut seed: u64 = 7;
    let mut next = move |n: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let mut state: Vec<&str> = vec![""; all.len()];
    let mut left: Option<(String, u64)> = None;
    let mut log: Vec<String> = Vec::new();
    let mut odd = 0;
    for turn in 0..3000 {
        let sel = view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned());
        let before = view.read_with(cx, |v, _| v.open_ask());
        let is_open = |state: &[&str], at: &(String, u64)| {
            all.iter()
                .position(|a| a.0 == at.0 && a.1 == at.1)
                .is_some_and(|i| state[i].is_empty())
        };
        let what;
        let mut want: Option<(String, u64)> = None;
        match next(8) {
            0 | 1 => {
                let mode = [Mode::Chat, Mode::Timetable, Mode::Decisions][next(3) as usize];
                let was = view.read_with(cx, |v, _| v.mode());
                view.update_in(cx, |v, window, cx| v.set_mode(mode, window, cx));
                what = format!("mode {mode:?}");
                if mode == Mode::Decisions {
                    want = match was == mode {
                        true => before.clone(),
                        false => left.clone(),
                    };
                }
            }
            2 => {
                view.update_in(cx, |v, window, cx| {
                    v.select(Selected::Conversation("yardmaster".into()), window, cx)
                });
                what = "conversation".into();
            }
            3 => {
                let at = all[next(6) as usize];
                view.update_in(cx, |v, window, cx| {
                    v.select(Selected::Decision(at.0.into()), window, cx)
                });
                what = format!("press {}", at.0);
            }
            4 => {
                let cards = view.read_with(cx, |v, _| v.model.as_ref().unwrap().decide_cards());
                if cards.is_empty() {
                    continue;
                }
                let card = cards[next(cards.len() as u64) as usize].clone();
                want = Some((card.bead.clone(), card.ask.unwrap()));
                what = format!("open {want:?}");
                view.update_in(cx, |v, window, cx| {
                    v.set_mode(Mode::Decisions, window, cx);
                    v.open_decide(card, cx)
                });
            }
            5 => {
                let decided: Vec<usize> =
                    (0..all.len()).filter(|i| !state[*i].is_empty()).collect();
                if decided.is_empty() {
                    continue;
                }
                let at = all[decided[next(decided.len() as u64) as usize]];
                what = format!("history {at:?}");
                want = Some((at.0.to_string(), at.1));
                view.update(cx, |v, cx| {
                    v.change(cx, |m| {
                        if !m.decided_expanded() {
                            let _ = m.toggle_decided();
                        }
                        m.select(Selected::Decided(at.0.into(), at.1))
                    })
                });
            }
            _ => {
                let i = next(6) as usize;
                state[i] = match state[i] {
                    "" => ["put aside", "answered"][next(2) as usize],
                    _ => "",
                };
                what = format!("read {:?} {:?}", all[i], state[i]);
                let open: Vec<Value> = (0..6)
                    .filter(|i| state[*i].is_empty())
                    .map(|i| row(all[i], ""))
                    .collect();
                let dealt: Vec<Value> = (0..6)
                    .filter(|i| !state[*i].is_empty())
                    .map(|i| row(all[i], state[i]))
                    .collect();
                let read = OpenQueue::whole(
                    serde_json::from_value(json!({"open": open, "decided": dealt})).unwrap(),
                );
                view.update(cx, |v, cx| {
                    let stamp = v.stamp_in(v.session);
                    assert!(v.queue_in(v.session, stamp, read, cx));
                });
                want = before.clone().filter(|at| {
                    is_open(&state, at) || matches!(sel, Some(Selected::Decided(_, _)))
                });
            }
        }
        cx.run_until_parked();
        log.push(what);
        let (now, at, of) = view.read_with(cx, |v, _| {
            let m = v.model.as_ref().unwrap();
            (v.open_ask(), m.selected().cloned(), v.mode())
        });
        if let Some(Selected::Decision(_)) = &at {
            assert!(
                now.as_ref().is_some_and(|now| is_open(&state, now)),
                "{turn}: {now:?} is not open {:?}",
                &log[log.len().saturating_sub(12)..]
            );
        }
        if let Some(want) =
            want.filter(|w| is_open(&state, w) || matches!(at, Some(Selected::Decided(_, _))))
            && now.as_ref() != Some(&want)
        {
            odd += 1;
            if odd < 6 {
                println!(
                    "{turn}: want {want:?} now {now:?} {at:?} {:?}",
                    &log[log.len().saturating_sub(10)..]
                );
            }
        }
        if of == Mode::Decisions {
            left = now;
        }
    }
    assert_eq!(odd, 0);
}

/// A yard that was given another name under a prompt, and is opened anew.
#[gpui::test]
fn zz_m_renamed_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut row = queued_secret(&["BOOKS_TOKEN"], 7, "", &[]);
    row["weight"] = weighed("credential", "gives a credential");
    yard.answer("UserAsks", &queue(&[row]));
    let mut bead: Value = serde_json::from_str(&bead_secret(&["BOOKS_TOKEN"], &[7])).unwrap();
    bead["result"]["asks"][0]["weight"] = weighed("credential", "gives a credential");
    yard.answer("Bead", &bead.to_string());
    let (view, cx) = opened_on_the_ask(env_on(&yard, &file), &file, cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    view.update_in(cx, |v, window, cx| {
        v.adding = Some(Adding::Rename(v.yard.clone()));
        v.yard_name
            .update(cx, |field, cx| field.set_value("home", window, cx));
    });
    frames(cx);
    view.update(cx, |v, cx| v.rename_yard(cx));
    frames(cx);
    assert_eq!(view.read_with(cx, |v, _| v.yard.clone()), "home");
    assert!(!closed.get());
    view.update(cx, |v, cx| v.reopen_anew(Some("home"), cx));
    wait(cx, "the yard again", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    frames(cx);
    assert!(closed.get());
    let said = notice(&view, cx);
    assert!(said.contains("ended while the unlock"), "{said:?}");
}

/// Left on ask 4 for the conversations, the yard lost, and found with an older
/// one back, or without 4.
#[cfg(unix)]
fn away_in_chat(four: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let all: Value = serde_json::from_str(&asks_three()).unwrap();
    let rows = all["result"]["open"].as_array().unwrap().clone();
    let start = |rows: &[Value]| {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &queue(rows));
        yard.answer("Bead", &bead_three());
        yard.answer("AnswerAsk", "{}");
        yard
    };
    let yard = start(&rows[1..]);
    let (view, cx) = watched(&dir, cx);
    let clock = hold_cards(&view, cx);
    to_card(&view, "bead-a", cx);
    let open =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.open_ask().map(|(_, ask)| ask));
    assert_eq!(open(cx), Some(4));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("2 i");
    cx.simulate_input("half a word");
    cx.simulate_keystrokes("secondary-[");
    frames(cx);
    let found = match four {
        true => rows[..2].to_vec(),
        false => vec![rows[0].clone(), rows[2].clone()],
    };
    let yard = lost_and_found(yard, || start(&found), &view, cx);
    later(&clock, 5_000);
    cx.simulate_keystrokes("secondary-]");
    let_go(cx, "]");
    frames(cx);
    if !four {
        assert_eq!(open(cx), Some(3));
        assert_eq!(typed(&view, cx), "");
        assert_eq!(chosen_of(&view, cx, "bead-a", 3), 0);
        println!("notice {:?}", notice(&view, cx));
        return;
    }
    assert_eq!(
        (open(cx), typed(&view, cx).as_str()),
        (Some(4), "half a word")
    );
    assert_eq!(chosen_of(&view, cx, "bead-a", 4), 2);
    // A press on the bead's row, as a notification makes it, then back.
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Conversation("yardmaster".into()), window, cx)
    });
    frames(cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Decision("bead-a".into()), window, cx)
    });
    frames(cx);
    assert_eq!((open(cx), typed(&view, cx).as_str()), (Some(3), ""));
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
    assert_eq!(yard.asked("AnswerAsk")[0]["ask"], json!(3));
    assert_eq!(yard.asked("AnswerAsk")[0]["option"], json!(1));
}

#[cfg(unix)]
#[gpui::test]
fn zz_n_lost_in_chat_with_it(cx: &mut TestAppContext) {
    away_in_chat(true, cx);
}

#[cfg(unix)]
#[gpui::test]
fn zz_o_lost_in_chat_without_it(cx: &mut TestAppContext) {
    away_in_chat(false, cx);
}

/// A secret's decline that the yard refused, a value typed after it, and the ask
/// given to elsewhere.
#[gpui::test]
fn zz_p_after_a_refused_decline(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    two_secrets(&yard);
    yard.answer(
        "DeclineAsk",
        r#"{"error": {"code": "error", "message": "not now"}}"#,
    );
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    let clock = hold_cards(&view, cx);
    to_card(&view, "bead-s", cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    later(&clock, 5_000);
    cx.simulate_keystrokes("d");
    let_go(cx, "d");
    wait(cx, "the refusal", |cx| {
        !yard.asked("DeclineAsk").is_empty() && sending_of(&view, cx, "bead-s", 7).is_none()
    });
    frames(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("the-");
    assert_eq!(secret_field(&view, cx).0, "the-");
    reads(&yard, (&[other_secret(9)], &[given_elsewhere()]), &view, cx);
    assert_eq!(notice(&view, cx), asks::VALUE_GONE);
}

/// A card of the history left for the conversations with words on it, put aside,
/// that waits again as Decide is come back to.
#[gpui::test]
fn zz_q_put_aside_comes_back_meanwhile(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let all: Value = serde_json::from_str(&asks_three()).unwrap();
    let rows = all["result"]["open"].as_array().unwrap().clone();
    let mut aside = rows[1].clone();
    aside["state"] = json!("put aside");
    let mut other = rows[2].clone();
    other["bead"] = json!("bead-z");
    other["since"] = json!("2026-10-11T11:30:00Z");
    let whole = json!({"open": [other], "decided": [aside]});
    yard.answer("UserAsks", &json!({ "result": whole }).to_string());
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(|m| m.decided_count() == 1)
        })
    });
    to_decisions(&view, cx);
    open_decided(&view, cx, "bead-a", 4);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    frames(cx);
    let open = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.open_ask());
    let at = Some(("bead-a".to_string(), 4));
    assert_eq!(open(cx), at);
    view.update_in(cx, |v, window, cx| {
        window.focus(&v.line.focus_handle(cx), cx)
    });
    cx.simulate_input("half a word");
    println!("typed {:?}", typed(&view, cx));
    cx.simulate_keystrokes("secondary-[");
    frames(cx);
    println!("kept {:?}", view.read_with(cx, |v, _| v.ask_words.clone()));
    reads(&yard, (&[other.clone(), rows[1].clone()], &[]), &view, cx);
    cx.simulate_keystrokes("secondary-]");
    frames(cx);
    println!("notice {:?}", notice(&view, cx));
    println!("kept {:?}", view.read_with(cx, |v, _| v.ask_words.clone()));
    assert_eq!((open(cx), typed(&view, cx).as_str()), (at, "half a word"));
}
