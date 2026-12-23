//! Window tests of what counts as reading a command before it is approved, and
//! of what an unlock is still for once its ask says another thing.

use super::*;

use super::answer_in_place::{
    APPROVES, SHOWS, at_the_end_of_a_long_command, queue, queued, to_end, to_page,
};
use super::decide_cards::{hold_cards, later};
use super::decide_list::{a_long_command, long_command, next_frame, nothing_read_yet};
use super::declines::{
    a_command_and_questions, focus_the_line, passes, to_card, unlock_stands, unlock_stands_until,
};
use super::editors::an_edit_panel;
use super::foot_room::floor;

/// Draws until what the layout of one frame leaves to the next is done.
pub(super) fn frames(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        next_frame(cx);
        cx.run_until_parked();
    }
}

/// Tells the window that something was said on `bead`: it reads it again.
pub(super) fn noted(yard: &Yard, seq: u64, bead: &str) {
    yard.emit(
        &json!({"seq": seq, "kind": "noted", "actor": "yardmaster", "bead": bead,
            "data": {"note": seq}, "at": "2026-10-10T12:00:00Z"})
        .to_string(),
    );
}

/// The run ask 7 of bead-s, asked for `command` under the lines `told`.
pub(super) fn asks_for(yard: &Yard, command: &str, told: &[&str]) {
    let mut row = queued_run("", false);
    row["run"]["command"] = json!(command);
    yard.answer("UserAsks", &queue(&[row]));
    let bead = bead_run_about("Take more mail from airy?", told);
    let mut bead: Value = serde_json::from_str(&bead).unwrap();
    bead["result"]["asks"][0]["run"]["command"] = json!(command);
    yard.answer("Bead", &bead.to_string());
}

pub(super) fn command_of(args: usize) -> String {
    let args: Vec<String> = (0..args).map(|n| format!("--crew=builder-{n}")).collect();
    format!("yardr source grant {}", args.join(" "))
}

/// A conversation of a window `wide` and `high` that stands at the end of a
/// command of `args`, whose start is out of view, and that `grows` then: the
/// button still leads to the command, and the key approves nothing.
fn grown_at_its_end(
    args: usize,
    (wide, high): (f32, f32),
    grows: impl Fn(&mut VisualTestContext),
    cx: &mut TestAppContext,
) {
    let told = ["airy's yard was refused 4 mails in the last hour."; 30];
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(args), &told);
    yard.answer("ApproveAsk", "{}");
    let mail = "ask 7 waits for you";
    mails(&yard, &[mail]);
    let (view, cx) = opened(&yard, &[mail], cx);
    cx.simulate_resize(gpui::size(px(wide), px(high)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
    to_end(false, &view, cx);
    nothing_read_yet(&view, cx);
    frames(cx);
    assert!(drawn(cx, SHOWS), "{args}");
    grows(cx);
    cx.run_until_parked();
    frames(cx);
    let pane = view.read_with(cx, |v, _| v.mail.viewport_bounds());
    let run = bounds_of(cx, "run bead-s 7");
    assert!(
        run.top() < pane.top() && run.bottom() <= pane.bottom(),
        "{args}"
    );
    assert!(drawn(cx, SHOWS) && !drawn(cx, APPROVES), "{args}");
    cx.simulate_keystrokes("f6 secondary-enter");
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty(), "{args}");
}

/// A window made narrower draws a frame at the old place before the
/// conversation stands at its end again. What was in view in that one alone
/// nobody read.
#[gpui::test]
fn a_command_in_view_in_one_frame_of_a_resize_is_not_read(cx: &mut TestAppContext) {
    for args in [160, 200, 260] {
        let narrower = |cx: &mut VisualTestContext| {
            cx.simulate_resize(gpui::size(px(720.), px(900.)));
        };
        grown_at_its_end(args, (1440., 900.), narrower, cx);
    }
}

/// So does one whose text is made larger.
#[gpui::test]
fn a_command_in_view_in_one_frame_of_larger_text_is_not_read(cx: &mut TestAppContext) {
    let larger = |cx: &mut VisualTestContext| cx.simulate_keystrokes("secondary-+");
    grown_at_its_end(150, (1280., 860.), larger, cx);
}

/// A person who scrolls through a command without a halt has read it: it is in
/// view in one frame after another, and need not stand still for it.
#[gpui::test]
fn a_command_scrolled_through_is_read(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = at_the_end_of_a_long_command(false, &yard, |_| (), cx);
    assert!(drawn(cx, SHOWS));
    let top = |cx: &mut VisualTestContext| {
        let pane = view.read_with(cx, |v, _| v.mail.viewport_bounds());
        bounds_of(cx, "run bead-s 7").top() - pane.top()
    };
    for up in [true, false] {
        for _ in 0..400 {
            let there = match up {
                true => top(cx) > px(100.),
                false => view.read_with(cx, |v, _| v.at_bottom()),
            };
            if there {
                break;
            }
            view.update(cx, |v, cx| {
                v.mail.scroll_by(px(if up { -35. } else { 35. }));
                cx.notify();
            });
            cx.run_until_parked();
            next_frame(cx);
        }
    }
    frames(cx);
    assert!(drawn(cx, APPROVES) && !drawn(cx, SHOWS));
}

/// The window on the long command in Decide.
fn in_decide<'a>(
    yard: &Yard,
    file: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened_on_the_ask(env_on(yard, file), file, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    frames(cx);
    (view, cx)
}

/// At its end a card in Decide has its own row in view, over which nothing is
/// pinned. Its button leads to a command whose start was not in view as well,
/// by the pointer and by the key, and approves once that was read.
#[gpui::test]
fn the_end_of_a_card_in_decide_approves_nothing_that_was_not_read(cx: &mut TestAppContext) {
    for keys in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        a_long_command(&yard, "open");
        yard.answer("ApproveAsk", "{}");
        let (view, cx) = in_decide(&yard, &file, cx);
        assert!(drawn(cx, "pinned show command bead-s 7"));
        cx.simulate_keystrokes("secondary-end");
        cx.run_until_parked();
        frames(cx);
        assert!(!drawn(cx, "decide pinned"));
        assert!(drawn(cx, SHOWS) && !drawn(cx, APPROVES), "keys: {keys}");
        match keys {
            true => cx.simulate_keystrokes("secondary-enter"),
            false => click_on(cx, SHOWS),
        }
        cx.run_until_parked();
        frames(cx);
        let pane = view.read_with(cx, |v, _| v.decision.bounds());
        let run = bounds_of(cx, "run bead-s 7");
        assert!(run.top() >= pane.top() && run.top() < pane.top() + px(40.));
        assert!(yard.asked("ApproveAsk").is_empty());

        cx.simulate_keystrokes("secondary-end");
        cx.run_until_parked();
        frames(cx);
        assert!(drawn(cx, APPROVES) && !drawn(cx, SHOWS), "keys: {keys}");
        cx.simulate_keystrokes("secondary-enter");
        wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
    }
}

/// A command that was read and says another thing since, as long as before, is
/// read again from its start, wherever in the card the person stands.
#[gpui::test]
fn a_command_that_changed_under_its_reader_is_read_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_long_command(&yard, "open");
    yard.answer("ApproveAsk", "{}");
    let (view, cx) = in_decide(&yard, &file, cx);
    for keys in ["secondary-enter", "secondary-end"] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        frames(cx);
    }
    assert!(drawn(cx, APPROVES), "it was read");
    let other = long_command().replacen("grant", "purge", 1);
    asks_for(
        &yard,
        &other,
        &["airy's yard was refused 4 mails in the last hour."; 30],
    );
    noted(&yard, 21, "bead-s");
    wait(cx, "the other command", |cx| {
        view.read_with(cx, |v, _| {
            let run = v.model.as_ref().unwrap().run("bead-s", 7);
            run.is_some_and(|run| run.line() == other)
        })
    });
    cx.simulate_keystrokes("secondary-enter");
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
}

/// A short command that turns into another in full view takes no press that was
/// meant for the one before it.
#[gpui::test]
fn a_press_as_a_command_changes_approves_nothing(cx: &mut TestAppContext) {
    for place in ["conversation", "decide"] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        a_yard_of_jo(&yard);
        asks_for(&yard, "yardr source grant crm", &["It asks."]);
        yard.answer("ApproveAsk", "{}");
        let mail = "ask 7 waits for you";
        mails(&yard, &[mail]);
        let (view, cx) = match place {
            "decide" => opened_on_the_ask(env_on(&yard, &file), &file, cx),
            _ => opened(&yard, &[mail], cx),
        };
        cx.simulate_resize(gpui::size(px(960.), px(900.)));
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
        frames(cx);
        let clock = hold_cards(&view, cx);
        later(&clock, 1_000);
        assert!(drawn(cx, APPROVES), "{place}");
        asks_for(&yard, "yardr source purge crm", &["It asks."]);
        noted(&yard, 21, "bead-s");
        wait(cx, "the other command", |cx| {
            view.read_with(cx, |v, _| {
                let run = v.model.as_ref().unwrap().run("bead-s", 7);
                run.is_some_and(|run| run.line().contains("purge"))
            })
        });
        frames(cx);
        assert!(drawn(cx, APPROVES), "{place}");
        click_on(cx, APPROVES);
        cx.run_until_parked();
        assert!(yard.asked("ApproveAsk").is_empty(), "{place}");
        later(&clock, 1_000);
        click_on(cx, APPROVES);
        wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
    }
}

/// A toast stands clear of a command that has room under it, as of a button.
/// Where it has none the command's end under it was not read, and what shows
/// the command takes the toast away.
#[gpui::test]
fn a_command_under_a_toast_is_not_read_yet(cx: &mut TestAppContext) {
    for (args, clear) in [(60, true), (90, false)] {
        let yard = Yard::start();
        a_yard_of_jo(&yard);
        asks_for(&yard, &command_of(args), &["It asks."]);
        yard.answer("ApproveAsk", "{}");
        let mail = "ask 7 waits for you";
        mails(&yard, &[mail]);
        let (view, cx) = opened(&yard, &[mail], cx);
        cx.simulate_resize(gpui::size(px(960.), px(860.)));
        view.update(cx, |v, cx| {
            v.notice("The flows could not be read. ".repeat(9), cx)
        });
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
        to_end(false, &view, cx);
        frames(cx);
        let run = "run bead-s 7";
        let (toast, at) = (bounds_of(cx, "notice"), bounds_of(cx, run));
        let pane = view.read_with(cx, |v, _| v.mail.viewport_bounds());
        assert!(at.top() >= pane.top() && at.bottom() <= pane.bottom());
        assert_eq!(!toast.intersects(&at), clear, "{toast:?} {at:?}");
        assert_eq!(toast.bottom() < at.top(), clear, "{toast:?} {at:?}");
        assert_eq!(drawn(cx, APPROVES), clear, "{args}");
        assert_eq!(drawn(cx, SHOWS), !clear, "{args}");
        if !clear {
            click_on(cx, SHOWS);
            cx.run_until_parked();
            frames(cx);
            assert!(yard.asked("ApproveAsk").is_empty());
            assert_eq!(notice(&view, cx), "");
            to_end(false, &view, cx);
            frames(cx);
            assert!(drawn(cx, APPROVES), "{args}");
        }
        click_on(cx, APPROVES);
        wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
    }
}

/// The keys walk from one card of Yard Notices to the next and back, from a
/// card and from its field, and the notices' own keys go on over a card.
#[gpui::test]
fn the_cards_among_the_notices_have_the_keys_in_turn(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3), queued(4)]));
    yard.answer("Bead", &bead_three());
    yard.answer("UserNotifications", &notices_many(3));
    let mail = |seq: u64, ask: u64| {
        json!({"seq": seq, "at": "2026-10-08T09:31:00Z", "from": "yard", "to": "jo",
            "text": format!("ask {ask} waits for you"), "read": true})
    };
    yard.converse("yard", vec![mail(30, 3), mail(31, 4)]);
    super::mails(&yard, &["Hello."]);
    let (view, cx) = opened(&yard, &["Hello."], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    view.update_in(cx, |v, window, cx| v.select(Selected::Yard, window, cx));
    for ask in [3, 4] {
        wait(cx, "the cards", |cx| {
            drawn(cx, &format!("inline card bead-a {ask}"))
        });
    }
    let has = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        view.update_in(cx, |v, window, cx| v.inline_focused_at(window, cx))
            .map(|(_, ask)| ask)
    };
    for (keys, ask) in [
        ("f6", 3),
        ("f6", 4),
        ("shift-f6", 3),
        ("shift-f6", 4),
        ("i", 4),
        ("f6", 3),
    ] {
        cx.simulate_keystrokes(keys);
        assert_eq!(has(cx), Some(ask), "after {keys}");
    }
    // A letter in its field is text.
    cx.simulate_keystrokes("i x");
    cx.run_until_parked();
    assert!(yard.asked("AckUserNotifications").is_empty());
    assert_eq!(has(cx), Some(3));
    cx.simulate_keystrokes("escape x");
    wait(cx, "one read", |_| {
        yard.asked("AckUserNotifications").len() == 1
    });
    cx.simulate_keystrokes("shift-x");
    wait(cx, "every one read", |_| {
        yard.asked("AckUserNotifications").last() == Some(&json!({"name": "jo", "through": 12}))
    });
    assert_eq!(has(cx), Some(3));
}

/// The same key over a card in a conversation or on a page puts nothing aside
/// there, which the card has no button for.
#[gpui::test]
fn the_notices_keys_are_no_other_card_s(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = at_the_end_of_a_long_command(true, &yard, |_| (), cx);
    yard.answer("DeferAsk", "{}");
    to_page(&view, "bead-s", cx);
    cx.simulate_keystrokes("f6 x shift-x");
    cx.run_until_parked();
    assert!(yard.asked("DeferAsk").is_empty());
}

/// The yardmaster's conversation beside the editor of a group's prompt is one
/// like any: a command there is approved and a question answered, by the
/// pointer and by the keys once a card has them.
#[gpui::test]
fn a_card_beside_a_group_s_prompt_is_answered_there(cx: &mut TestAppContext) {
    for keys in [false, true] {
        let yard = Yard::start();
        let (view, cx) = an_edit_panel(&yard, &routes_answer(), cx);
        yard.answer("ApproveAsk", "{}");
        asks_for(&yard, "yardr source grant crm", &["It asks."]);
        mails(&yard, &["ask 7 waits for you"]);
        noted(&yard, 21, "bead-s");
        yard.emit(
            &json!({"seq": 22, "kind": "mailed", "actor": "yardmaster",
                "data": {"to": "jo"}, "at": "2026-10-10T12:00:01Z"})
            .to_string(),
        );
        view.update(cx, |v, cx| v.edit_group_prompt("builders", cx));
        wait(cx, "the card beside the editor", |cx| {
            drawn(cx, "agents prompt editor") && drawn(cx, "inline card bead-s 7")
        });
        frames(cx);
        match keys {
            true => {
                focus_the_line(&view, cx);
                cx.simulate_keystrokes("f6 secondary-enter");
            }
            false => click_on(cx, APPROVES),
        }
        wait(cx, "the approval", |_| yard.asked("ApproveAsk").len() == 1);
        assert!(drawn(cx, "agents prompt editor"), "keys: {keys}");
    }
}

/// A command that turns into another while its unlock is asked for is not what
/// was pressed for, nor what the prompt names: the prompt goes, passed all the
/// same it runs nothing, and the card says so. The new one takes a press of its
/// own.
#[gpui::test]
fn an_unlock_is_for_the_command_it_was_asked_for(cx: &mut TestAppContext) {
    for place in ["decide", "page", "another yard"] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        a_command_and_questions(&near, &second);
        near.answer("ApproveAsk", "{}");
        let told = Told::new();
        let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
        cx.simulate_resize(gpui::size(px(1200.), px(1600.)));
        match place {
            "page" => to_page(&view, "bead-s", cx),
            _ => to_card(&view, "bead-s", cx),
        }
        frames(cx);
        let (prompt, closed) = unlock_stands_until(&view, cx);
        click_on(cx, APPROVES);
        assert!(view.read_with(cx, |v, _| v.approving.is_some()), "{place}");
        if place == "another yard" {
            view.update(cx, |v, cx| v.show("second home", true, cx));
            cx.run_until_parked();
        }

        let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
        let mut row = queued_run_about("May the builder crew send updates?", "", false);
        row["run"]["command"] = json!("yardr yard burn --all --now");
        row["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
        queue["result"]["open"]
            .as_array_mut()
            .unwrap()
            .insert(0, row);
        near.answer("UserAsks", &queue.to_string());
        near.answer("UserOpenAsks", &queue.to_string());
        noted(&near, 21, "bead-s");
        wait(cx, "the prompt gone", |cx| {
            cx.update(|window, _| window.refresh());
            closed.get()
        });
        passes(&prompt, cx);
        assert!(near.asked("ApproveAsk").is_empty(), "{place}");
        if place == "another yard" {
            view.update(cx, |v, cx| v.show(settings::HERE, true, cx));
            to_card(&view, "bead-s", cx);
        }
        view.read_with(cx, |v, _| {
            assert!(v.approving.is_none(), "{place}");
            let why = v.refused.get(&("bead-s".to_string(), 7));
            assert!(
                why.is_some_and(|why| why.starts_with("Not sent")),
                "{place}"
            );
        });
        frames(cx);
        let stands = unlock_stands(&view, cx);
        click_on(cx, APPROVES);
        passes(&stands, cx);
        wait(cx, "the approval", |_| !near.asked("ApproveAsk").is_empty());
    }
}

/// Passed in the very moment in which the yard told of the other command,
/// before the window drew it, the prompt runs nothing either.
#[gpui::test]
fn an_unlock_passed_before_the_change_is_drawn_runs_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_run_ask(&yard, &file, cx);
    cx.simulate_resize(gpui::size(px(1200.), px(1600.)));
    frames(cx);
    let prompt = unlock_stands(&view, cx);
    click_on(cx, APPROVES);
    view.update(cx, |v, _| {
        let model = v.model.as_mut().unwrap();
        model.reword_run("bead-s", 7, "yardr yard burn --all --now");
        prompt.try_send(true).unwrap();
    });
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
    view.read_with(cx, |v, _| assert!(v.approving.is_none()));
}

/// Nor is a pick made for the option that has its number by now, or with a
/// command after it that was not there.
#[gpui::test]
fn a_pick_unlocked_for_other_options_is_not_made(cx: &mut TestAppContext) {
    for what in ["options", "follow-ons"] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        let (prompt, closed) = unlock_stands_until(&view, cx);
        cx.simulate_keystrokes("1 enter");
        cx.run_until_parked();
        let mut bead: Value = serde_json::from_str(&bead_mapping()).unwrap();
        let mut rows = [queued_mapping(7), queued_mapping(8), queued_mapping(9)];
        match what {
            "options" => bead["result"]["asks"][0]["options"][0]["label"] = json!("bob"),
            _ => {
                let follows = json!([{"option": 1, "argv": ["yardr", "doctor"],
                    "command": "yardr doctor"}]);
                rows[0]["follows"] = follows.clone();
                bead["result"]["asks"][0]["follows"] = follows;
            }
        }
        yard.answer("UserAsks", &queue(&rows));
        yard.answer("Bead", &bead.to_string());
        noted(&yard, 21, "bead-s");
        wait(cx, "the prompt gone", |cx| {
            cx.update(|window, _| window.refresh());
            closed.get()
        });
        passes(&prompt, cx);
        assert!(yard.asked("AnswerAsk").is_empty(), "{what}");
        let why = view.read_with(cx, |v, _| {
            v.refused.get(&("bead-s".to_string(), 7)).cloned()
        });
        assert!(why.is_some_and(|why| why.starts_with("Not sent")), "{what}");
    }
}

/// An ask has one prompt at a time, for the last press: a pick made anew takes
/// the one before it away, and passing that sends nothing.
#[gpui::test]
fn a_pick_made_anew_has_the_one_prompt(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let (first, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("1 enter");
    cx.run_until_parked();
    assert!(!closed.get());
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let (second, stands) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("3 enter");
    cx.run_until_parked();
    assert!(closed.get() && !stands.get());
    passes(&first, cx);
    assert!(yard.asked("AnswerAsk").is_empty());
    passes(&second, cx);
    wait(cx, "the pick", |_| !yard.asked("AnswerAsk").is_empty());
    cx.run_until_parked();
    let sent = yard.asked("AnswerAsk");
    assert_eq!((sent.len(), &sent[0]["option"]), (1, &json!(3)));
}

/// So has a secret that is typed anew: the value that was wrong is given by no
/// prompt.
#[gpui::test]
fn a_value_typed_anew_has_the_one_prompt(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    let mut prompts = Vec::new();
    for value in ["the-wrong-one", "the-right-one"] {
        prompts.push(unlock_stands_until(&view, cx));
        cx.simulate_keystrokes("escape i");
        cx.simulate_input(value);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }
    assert!(prompts[0].1.get() && !prompts[1].1.get());
    passes(&prompts[0].0, cx);
    assert!(yard.asked("GiveSecret").is_empty());
    passes(&prompts[1].0, cx);
    wait(cx, "the value", |_| !yard.asked("GiveSecret").is_empty());
    cx.run_until_parked();
    let sent = yard.asked("GiveSecret");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["values"]["BOOKS_TOKEN"], "the-right-one");
}

/// The editor of a group's prompt with the yardmaster's conversation beside
/// it, where a card stands.
fn beside_a_prompt<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = an_edit_panel(yard, &routes_answer(), cx);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    mails(yard, &["ask 3 waits for you"]);
    noted(yard, 21, "bead-a");
    yard.emit(
        &json!({"seq": 22, "kind": "mailed", "actor": "yardmaster",
            "data": {"to": "jo"}, "at": "2026-10-10T12:00:01Z"})
        .to_string(),
    );
    view.update(cx, |v, cx| v.edit_group_prompt("builders", cx));
    wait(cx, "the card beside the editor", |cx| {
        drawn(cx, "agents prompt editor") && drawn(cx, "inline card bead-a 3")
    });
    frames(cx);
    (view, cx)
}

/// The jump to the newest mail gives its line the keys, so with the keys in
/// the prompt's editor it does nothing: what is typed for the prompt is never
/// mailed to the yardmaster.
#[gpui::test]
fn the_jump_leaves_the_keys_in_the_prompt_s_editor(cx: &mut TestAppContext) {
    use crate::window::commands::Id;
    let yard = Yard::start();
    let (view, cx) = beside_a_prompt(&yard, cx);
    let editor = view.read_with(cx, |v, _| v.stage_edit.as_ref().unwrap().field.clone());
    let jumps = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.can(Id::JumpNewest, window, cx))
    };
    cx.update(|window, cx| window.focus(&editor.focus_handle(cx), cx));
    frames(cx);
    assert!(!jumps(cx));
    cx.simulate_keystrokes("secondary-end");
    view.update_in(cx, |v, window, cx| v.perform(Id::JumpNewest, window, cx));
    frames(cx);
    cx.simulate_input("Write the test first.");
    frames(cx);
    let text = view.read_with(cx, |_, cx| editor.read(cx).value().to_string());
    assert!(text.contains("Write the test first."), "{text}");
    assert_eq!(typed(&view, cx), "");
    // From the conversation's own line it goes to the newest, as ever.
    focus_the_line(&view, cx);
    assert!(jumps(cx));
    assert!(yard.asked("Mail").is_empty());
}

/// Esc leaves a card beside a group's prompt for the line of its conversation,
/// with nothing typed in the prompt and with text there, and the prompt stands.
#[gpui::test]
fn esc_leaves_a_card_beside_a_prompt_for_its_line(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = beside_a_prompt(&yard, cx);
    let at = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.inline_focused_at(window, cx))
    };
    for text in [None, Some("Build the thing well.\n")] {
        if let Some(text) = text {
            stage_type(&view, cx, text);
        }
        focus_the_line(&view, cx);
        cx.simulate_keystrokes("f6 i");
        cx.simulate_input("half a sentence");
        frames(cx);
        // The field, then the card, then the line.
        for _ in 0..2 {
            assert_eq!(at(cx), Some(("bead-a".to_string(), 3)), "{text:?}");
            cx.simulate_keystrokes("escape");
            frames(cx);
            assert!(drawn(cx, "agents prompt editor"), "{text:?}");
        }
        assert_eq!(at(cx), None, "{text:?}");
        let line = view.update_in(cx, |v, window, cx| {
            v.line.focus_handle(cx).is_focused(window)
        });
        assert!(line, "{text:?}");
    }
}

/// A secret's card with its value typed and its prompt up, whose ask the yard
/// words anew by `change`, as it stands on the bead and in the queue: the
/// prompt goes and nothing is sent. Answers what the field holds then and what
/// the card says.
fn a_secret_changed_under_its_prompt(
    change: impl Fn(&mut Value),
    cx: &mut TestAppContext,
) -> (String, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("the-value");
    cx.simulate_keystrokes("enter");
    frames(cx);
    let mut bead: Value = serde_json::from_str(&bead_secret(&["BOOKS_TOKEN"], &[7])).unwrap();
    change(&mut bead["result"]["asks"][0]);
    yard.answer("Bead", &bead.to_string());
    let mut row = queued_secret(&["BOOKS_TOKEN"], 7, "", &[]);
    row["weight"] = weighed("credential", "gives a credential to the yard");
    change(&mut row);
    yard.answer("UserAsks", &queue(&[row]));
    noted(&yard, 22, "bead-s");
    wait(cx, "the prompt to go", |_| closed.get());
    passes(&prompt, cx);
    frames(cx);
    assert!(yard.asked("GiveSecret").is_empty());
    (
        secret_field(&view, cx).0,
        refused_of(&view, cx, "bead-s", 7),
    )
}

/// The value typed for a secret is back in its field where its ask was only
/// worded anew under the prompt.
#[gpui::test]
fn a_value_is_kept_where_its_ask_was_worded_anew(cx: &mut TestAppContext) {
    let change = |ask: &mut Value| ask["question"] = json!("The token for the books, please");
    let (field, says) = a_secret_changed_under_its_prompt(change, cx);
    assert_eq!(field, "the-value");
    assert_eq!(says, asks::UNLOCK_CHANGED);
}

/// One typed for a name the ask no longer wants is not put under another, and
/// the card says to type it anew.
#[gpui::test]
fn a_value_for_another_name_is_asked_for_anew(cx: &mut TestAppContext) {
    let change = |ask: &mut Value| ask["secret"]["env"] = json!(["MAIL_TOKEN"]);
    let (field, says) = a_secret_changed_under_its_prompt(change, cx);
    assert_eq!(field, "");
    assert!(says.ends_with("Then type the value anew."), "{says}");
}

/// A pick goes as it stands on the card or not at all: another option, or
/// words typed on, end the prompt it was pressed with, and what was typed
/// stays. The next press sends all of it.
#[gpui::test]
fn a_pick_changed_under_its_prompt_takes_a_press_of_its_own(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
    yard.answer("AnswerAsk", "{}");
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("1 enter");
    frames(cx);
    assert!(!closed.get());
    cx.simulate_keystrokes("i");
    cx.simulate_input("she is new here");
    frames(cx);
    assert!(closed.get());
    passes(&prompt, cx);
    frames(cx);
    assert!(yard.asked("AnswerAsk").is_empty());
    assert_eq!(typed(&view, cx), "she is new here");
    let (prompt, closed) = unlock_stands_until(&view, cx);
    cx.simulate_keystrokes("enter");
    frames(cx);
    assert!(!closed.get());
    passes(&prompt, cx);
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
    let sent = &yard.asked("AnswerAsk")[0];
    assert_eq!(
        (&sent["option"], &sent["words"]),
        (&json!(1), &json!("she is new here"))
    );
}

/// A yard that is opened anew asks for its unlock again: the prompt of before
/// goes, since passing it would do nothing.
#[gpui::test]
fn a_yard_opened_anew_has_one_prompt_for_an_ask(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    near.answer("ApproveAsk", "{}");
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    cx.simulate_resize(gpui::size(px(1200.), px(1600.)));
    to_card(&view, "bead-s", cx);
    frames(cx);
    let (_first, closed) = unlock_stands_until(&view, cx);
    click_on(cx, APPROVES);
    assert!(!closed.get());
    view.update(cx, |v, cx| v.reopen_anew(Some(settings::HERE), cx));
    wait(cx, "the bead read again", |cx| {
        view.read_with(cx, |v, _| v.model.is_some()) && has_bead(&view, cx, "bead-s")
    });
    frames(cx);
    assert!(closed.get());
    let next = unlock_stands(&view, cx);
    click_on(cx, APPROVES);
    frames(cx);
    assert_eq!(view.read_with(cx, |v, _| v.unlocks.len()), 1);
    passes(&next, cx);
    wait(cx, "the approval", |_| !near.asked("ApproveAsk").is_empty());
}

/// A long fault that is lifted over a card's command goes over the way into
/// Decide as well, where there is room over that.
#[gpui::test]
fn a_toast_over_a_command_covers_no_link_with_room_over_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(20), &["It asks."; 3]);
    let said = ["one", "two", "three", "four", "ask 7 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
    cx.simulate_resize(gpui::size(px(960.), px(860.)));
    view.update(cx, |v, cx| {
        v.mail.scroll_to_end();
        v.notice("The flows could not be read. ".repeat(9), cx)
    });
    frames(cx);
    let link = bounds_of(cx, "inline open bead-s 7");
    let (toast, run) = (bounds_of(cx, "notice"), bounds_of(cx, "run bead-s 7"));
    // Over the command alone it would stand on the link.
    assert!(
        run.top() - toast.size.height < link.bottom(),
        "{link:?} {run:?}"
    );
    assert!(toast.bottom() < link.top(), "{link:?} {toast:?}");
}

/// A weighty card in the smallest window with a text of `size`, where no
/// unlock is offered and the ask's number is typed back. What stands pinned at
/// the foot of that pane may leave the card no room.
pub(super) fn in_a_low_pane<'a>(
    yard: &Yard,
    file: &std::path::Path,
    size: u8,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened_on_a_weighty_run_ask(yard, file, cx);
    unlock_as(&view, cx, false, false);
    let low = (super::super::WINDOW_MIN, super::super::WINDOW_MIN_H);
    cx.simulate_resize(gpui::size(px(low.0), px(low.1)));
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
    nothing_read_yet(&view, cx);
    frames(cx);
    assert!(!approves(cx));
    (view, cx)
}

/// Whether a row of the open card approves: its own or the pinned one.
pub(super) fn approves(cx: &mut VisualTestContext) -> bool {
    drawn(cx, "pinned approve bead-s 7") || drawn(cx, APPROVES)
}

/// Scrolled through, a command is read in the lowest pane as in any.
fn read_by_the_wheel_in_a_low_pane(size: u8, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = in_a_low_pane(&yard, &dir.path().join("footplate/settings.json"), size, cx);
    let max = view.read_with(cx, |v, _| f32::from(v.decision.max_offset().y));
    let mut at = 0.;
    while at < max + 24. {
        view.update(cx, |v, cx| {
            let to = gpui::point(px(0.), px(-f32::min(at, max)));
            v.decision.set_offset(to);
            cx.notify();
        });
        frames(cx);
        at += 24.;
    }
    assert!(approves(cx), "{size}");
}

/// By the keys alone it is read, its number typed where it is seen, approved,
/// and why the yard refused it is in view.
fn approved_by_keys_in_a_low_pane(size: u8, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = in_a_low_pane(&yard, &dir.path().join("footplate/settings.json"), size, cx);
    yard.answer("ApproveAsk", r#"{"error": "airy is no peer of this yard"}"#);
    let mut presses = 0;
    while !approves(cx) {
        assert!(presses < 8, "{size}");
        cx.simulate_keystrokes("secondary-enter");
        frames(cx);
        presses += 1;
    }
    let pane = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.decision.bounds());
    let in_view = |selector, cx: &mut VisualTestContext| {
        let (at, pane) = (bounds_of(cx, selector), pane(cx));
        assert!(
            at.top() >= pane.top() && at.bottom() <= pane.bottom(),
            "{size}: {selector} at {at:?} in {pane:?}"
        );
    };
    cx.simulate_keystrokes("i");
    frames(cx);
    in_view("typeback bead-s 7", cx);
    cx.simulate_input("7");
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
    wait(cx, "the refusal", |cx| {
        !refused_of(&view, cx, "bead-s", 7).is_empty()
    });
    frames(cx);
    let refused = match drawn(cx, "pinned refused bead-s 7") {
        true => "pinned refused bead-s 7",
        false => "refused bead-s 7",
    };
    in_view(refused, cx);
    // The field above it keeps the keys, for the number typed anew.
    in_view("typeback bead-s 7", cx);
}

/// Each size of the text in a window of its own: two at once draw each other
/// anew for ever.
#[gpui::test]
fn a_command_is_read_in_the_lowest_pane_at_the_largest_text(cx: &mut TestAppContext) {
    read_by_the_wheel_in_a_low_pane(settings::TEXT_MAX, cx);
}

#[gpui::test]
fn a_command_is_read_in_the_lowest_pane_at_a_large_text(cx: &mut TestAppContext) {
    read_by_the_wheel_in_a_low_pane(18, cx);
}

#[gpui::test]
fn a_command_is_approved_in_the_lowest_pane_at_the_largest_text(cx: &mut TestAppContext) {
    approved_by_keys_in_a_low_pane(settings::TEXT_MAX, cx);
}

#[gpui::test]
fn a_command_is_approved_in_the_lowest_pane_at_a_large_text(cx: &mut TestAppContext) {
    approved_by_keys_in_a_low_pane(18, cx);
}

#[gpui::test]
fn a_command_is_approved_in_the_lowest_pane_at_the_usual_text(cx: &mut TestAppContext) {
    approved_by_keys_in_a_low_pane(16, cx);
}

/// Show Command takes a toast away only from the command's own column: a fault
/// that stands beside it waits for Esc or Close, as ever.
#[gpui::test]
fn show_command_leaves_a_toast_that_stands_beside_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = at_the_end_of_a_long_command(false, &yard, |_| (), cx);
    let fault = "The routes were not saved.";
    for (wide, stays) in [(1900., true), (960., false)] {
        cx.simulate_resize(gpui::size(px(wide), px(700.)));
        to_end(false, &view, cx);
        nothing_read_yet(&view, cx);
        view.update(cx, |v, cx| {
            v.model.as_mut().unwrap().notice = model::Notice::fault(fault.into());
            cx.notify();
        });
        frames(cx);
        let (toast, run) = (bounds_of(cx, "notice"), bounds_of(cx, "run bead-s 7"));
        assert_eq!(toast.left() > run.right(), stays, "{toast:?} {run:?}");
        click_on(cx, SHOWS);
        frames(cx);
        assert_eq!(notice(&view, cx), if stays { fault } else { "" });
    }
}

/// Show Command goes on through a long command however fast it is pressed, by
/// its key and by its button, and the page with the command's end takes no
/// press that came for the one before it.
#[gpui::test]
fn show_command_pages_as_fast_as_it_is_pressed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_long_command(&yard, "open");
    yard.answer("ApproveAsk", "{}");
    let (view, cx) = opened_on_the_ask(env_on(&yard, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    let shows = "pinned show command bead-s 7";
    wait(cx, "the pinned row", |cx| drawn(cx, shows));
    let clock = hold_cards(&view, cx);
    for button in [true, false] {
        view.update(cx, |v, cx| {
            v.decision.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        });
        nothing_read_yet(&view, cx);
        frames(cx);
        later(&clock, 1_000);
        let mut pages = 0;
        while drawn(cx, shows) {
            match button {
                true => click_on(cx, shows),
                false => cx.simulate_keystrokes("secondary-enter"),
            }
            super::decide_cards::let_go(cx, "enter");
            frames(cx);
            later(&clock, 200);
            pages += 1;
            assert!(pages < 40, "{button}: it stands where it stood");
        }
        assert!(pages > 2, "{button}: {pages}");
        cx.simulate_keystrokes("secondary-enter");
        super::decide_cards::let_go(cx, "enter");
        frames(cx);
        assert!(yard.asked("ApproveAsk").is_empty(), "{button}");
    }
    later(&clock, 600);
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}

/// What a card says over its command is no command: the end of a card whose
/// heading alone was in view leads to the command's start.
#[gpui::test]
fn a_heading_in_view_is_no_command(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(300), &["airy asks for it."; 4]);
    let (view, cx) = opened_on_the_ask(env_on(&yard, &file), &file, cx);
    let mut met = 0;
    for high in (420..640).step_by(6) {
        cx.simulate_resize(gpui::size(px(960.), px(high as f32)));
        view.update(cx, |v, cx| {
            v.decision.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        });
        frames(cx);
        nothing_read_yet(&view, cx);
        frames(cx);
        let floor = floor(&view, cx);
        let (block, command) = (
            bounds_of(cx, "run bead-s 7"),
            bounds_of(cx, "run command bead-s 7"),
        );
        if block.top() > floor || command.top() < floor {
            continue;
        }
        met += 1;
        cx.simulate_keystrokes("secondary-end");
        frames(cx);
        assert!(!approves(cx), "{high}");
    }
    assert!(met > 1, "{met}");
}

/// Two commands in view that one read of the queue words anew: neither is
/// approved by a press that was on its way.
#[gpui::test]
fn two_commands_worded_anew_at_once_wait_each_for_itself(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let ask_for = |word: &str| {
        let command = |n: u64| json!(format!("yardr source {word} crm-{n}"));
        let mut one = queued_run("", false);
        one["run"]["command"] = command(7);
        let mut two = queued_run_about("And take mail from north?", "", false);
        two["ask"] = json!(8);
        two["run"]["command"] = command(8);
        yard.answer("UserAsks", &queue(&[one, two]));
        let bead = bead_run_about("Take more mail from airy?", &["It asks."]);
        let mut bead: Value = serde_json::from_str(&bead).unwrap();
        bead["result"]["asks"][0]["run"]["command"] = command(7);
        let mut second = bead["result"]["asks"][0].clone();
        second["ask"] = json!(8);
        second["question"] = json!("And take mail from north?");
        second["run"]["command"] = command(8);
        bead["result"]["asks"].as_array_mut().unwrap().push(second);
        yard.answer("Bead", &bead.to_string());
    };
    ask_for("grant");
    let refusal = r#"{"error": {"code": "error", "message": "not now"}}"#;
    yard.answer("ApproveAsk", refusal);
    let said = ["ask 7 waits for you", "ask 8 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(1200.), px(1400.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
    frames(cx);
    let clock = hold_cards(&view, cx);
    later(&clock, 5_000);
    assert!(drawn(cx, APPROVES) && drawn(cx, "approve bead-s 8"));
    ask_for("purge");
    noted(&yard, 21, "bead-s");
    wait(cx, "the other commands", |cx| {
        view.read_with(cx, |v, _| {
            let run = v.model.as_ref().unwrap().run("bead-s", 7);
            run.is_some_and(|run| run.line().contains("purge"))
        })
    });
    frames(cx);
    later(&clock, 100);
    for approve in [APPROVES, "approve bead-s 8"] {
        click_on(cx, approve);
        cx.run_until_parked();
        frames(cx);
    }
    assert!(yard.asked("ApproveAsk").is_empty());
    later(&clock, 600);
    click_on(cx, "approve bead-s 8");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}
