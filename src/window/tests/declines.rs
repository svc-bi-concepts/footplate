//! Window tests of a decline that was begun: it stays one, whichever card or
//! yard is open meanwhile, and nothing of its ask runs or is answered until it
//! is left.

use super::*;

use crate::model::{Effect, Width};
use std::cell::Cell;

/// What the edge says where the yard could not be reached: none of it is the
/// yard's word.
const AWAY: &str = r#"{"error": {"code": "away", "message": "the yard is away"}}"#;

/// Holds the next prompt of the system's unlock, which stands until it is
/// answered with what this returns.
pub(super) fn unlock_stands(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> async_channel::Sender<bool> {
    let (answer, prompt) = async_channel::bounded(1);
    view.update(cx, |v, cx| {
        v.test_unlock = Some((true, false));
        v.test_prompt = Some(crate::unlock::Prompt::new(prompt, || ()));
        cx.notify();
    });
    cx.run_until_parked();
    answer
}

/// The same prompt, with whether the window took it away.
pub(super) fn unlock_stands_until(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> (async_channel::Sender<bool>, std::rc::Rc<Cell<bool>>) {
    let answer = unlock_stands(view, cx);
    let closed = std::rc::Rc::new(Cell::new(false));
    let tell = closed.clone();
    view.update(cx, |v, _| {
        let stands = v.test_prompt.take().unwrap();
        v.test_prompt = Some(crate::unlock::Prompt::new(stands.answer, move || {
            tell.set(true)
        }));
    });
    (answer, closed)
}

/// The person passes the prompt that stands.
pub(super) fn passes(prompt: &async_channel::Sender<bool>, cx: &mut VisualTestContext) {
    prompt.try_send(true).unwrap();
    cx.run_until_parked();
}

/// Declines the open card in the words `said`, without sending them.
pub(super) fn begins(view: &Entity<Footplate>, said: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("d");
    cx.simulate_input(said);
    cx.run_until_parked();
    assert_eq!(typed(view, cx), said);
}

/// Whether the open card asks for the words of its decline, with `said` in the
/// line.
pub(super) fn asks_why(view: &Entity<Footplate>, said: &str, cx: &mut VisualTestContext) -> bool {
    placeholder(view, cx).starts_with("Why decline?") && typed(view, cx) == said
}

/// The weighty command of bead-s beside the three questions of bead-a, in this
/// machine's yard and a second one's. One more was answered before.
pub(super) fn a_command_and_questions(near: &Yard, second: &Yard) {
    a_second_yard_of_jo(second);
    a_yard_of_jo(near);
    let mut command = queued_run_about("May the builder crew send updates from crm?", "", false);
    command["run"] = weighty_run_of();
    command["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    let open = queue["result"]["open"].as_array_mut().unwrap();
    open.insert(0, command);
    queue["result"]["decided"] = json!([{"bead": "bead-d", "bead_title": "Move the docs",
        "ask": 11, "question": "Move them?", "asker": "yardmaster",
        "since": "2026-10-09T10:00:00Z", "state": "answered", "option": 1,
        "option_label": "Yes"}]);
    near.answer("UserAsks", &queue.to_string());
    near.answer("Bead", &bead_three());
    near.answer_for("Bead", "bead", "bead-s", &weighty_run_bead(None, "open"));
    for call in ["AnswerAsk", "DeferAsk", "DeclineAsk"] {
        near.answer(call, "{}");
    }
}

/// Opens the card of `bead` in Decide, once it is read.
pub(super) fn to_card(view: &Entity<Footplate>, bead: &str, cx: &mut VisualTestContext) {
    to_decisions(view, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Decision(bead.into()), window, cx)
    });
    wait(cx, "the card", |cx| has_bead(view, cx, bead));
    cx.run_until_parked();
}

/// Goes from the open card and back to it: to another card, or to another
/// yard. `there` is done where it went.
fn there_and_back(
    yard: bool,
    view: &Entity<Footplate>,
    bead: &str,
    cx: &mut VisualTestContext,
    there: impl FnOnce(&mut VisualTestContext),
) {
    match yard {
        true => {
            view.update(cx, |v, cx| v.show("second home", true, cx));
            cx.run_until_parked();
            there(cx);
            view.update(cx, |v, cx| v.show(settings::HERE, true, cx));
        }
        false => {
            let other = ["bead-a", "bead-s"][usize::from(bead == "bead-a")];
            to_card(view, other, cx);
            there(cx);
        }
    }
    to_card(view, bead, cx);
}

/// A decline begun and not sent is one still after another card was open, or
/// another yard, with its words and with none: the card asks for them again,
/// and Return sends them as the decline. They never go with the answer the
/// card recommends.
#[gpui::test]
fn a_decline_begun_is_one_still_on_the_way_back(cx: &mut TestAppContext) {
    for yard in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        a_command_and_questions(&near, &second);
        let told = Told::new();
        let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
        to_card(&view, "bead-a", cx);
        begins(&view, "", cx);
        there_and_back(yard, &view, "bead-a", cx, |cx| {
            assert!(!placeholder(&view, cx).starts_with("Why decline?"));
        });
        assert!(asks_why(&view, "", cx), "to another yard: {yard}");
        begins_on(&view, "not mine to take", cx);
        there_and_back(yard, &view, "bead-a", cx, |cx| {
            assert_eq!(typed(&view, cx), "");
        });
        assert!(
            asks_why(&view, "not mine to take", cx),
            "to another yard: {yard}"
        );
        focus_the_line(&view, cx);
        cx.simulate_keystrokes("enter");
        wait(cx, "the decline", |_| !near.asked("DeclineAsk").is_empty());
        assert_eq!(
            near.asked("DeclineAsk")[0]["words"],
            json!("not mine to take")
        );
        assert!(near.asked("AnswerAsk").is_empty());
    }
}

/// A command's card says that Return alone approves nothing, but not while it
/// is being declined: Return sends the words then.
#[gpui::test]
fn a_command_being_declined_says_nothing_of_return(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    cx.simulate_resize(gpui::size(px(1200.), px(1600.)));
    to_card(&view, "bead-s", cx);
    assert!(drawn(cx, "promise card"));
    begins(&view, "not mine to take", cx);
    assert!(!drawn(cx, "promise card") && !drawn(cx, "promise pinned"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(drawn(cx, "promise card"));
}

/// It goes with its yard under another name, given to it while the window shows
/// another.
#[gpui::test]
fn a_decline_begun_goes_with_a_yard_that_is_renamed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    to_card(&view, "bead-a", cx);
    begins(&view, "not mine to take", cx);
    view.update_in(cx, |v, window, cx| {
        v.show("second home", true, cx);
        v.adding = Some(Adding::Rename(settings::HERE.into()));
        (v.yard_name).update(cx, |field, cx| field.set_value("workshop", window, cx));
        v.rename_yard(cx);
        assert_eq!(v.yard_said, None);
        v.show("workshop", true, cx);
    });
    to_card(&view, "bead-a", cx);
    assert!(asks_why(&view, "not mine to take", cx));
}

/// Types on in the line of a card that asks why it is declined.
fn begins_on(view: &Entity<Footplate>, said: &str, cx: &mut VisualTestContext) {
    focus_the_line(view, cx);
    cx.simulate_input(said);
    cx.run_until_parked();
    assert_eq!(typed(view, cx), said);
}

pub(super) fn focus_the_line(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        window.focus(&v.line.focus_handle(cx), cx)
    });
}

/// The system's unlock for a command stands while the person declines it and
/// goes on to another card, or another yard: passed there it runs nothing, and
/// the command's card has the decline and its words when it is open again.
#[gpui::test]
fn an_unlock_passed_elsewhere_runs_nothing_that_is_being_declined(cx: &mut TestAppContext) {
    for yard in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        a_command_and_questions(&near, &second);
        let told = Told::new();
        let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
        to_card(&view, "bead-s", cx);
        let prompt = unlock_stands(&view, cx);
        view.update(cx, |v, cx| v.approve(cx));
        assert!(view.read_with(cx, |v, _| v.approving.is_some()));
        begins(&view, "not this week", cx);
        there_and_back(yard, &view, "bead-s", cx, |cx| passes(&prompt, cx));
        assert!(near.asked("ApproveAsk").is_empty(), "another yard: {yard}");
        assert!(asks_why(&view, "not this week", cx), "another yard: {yard}");
        assert!(drawn(cx, "send decline bead-s 7") && !drawn(cx, "approve bead-s 7"));
        view.read_with(cx, |v, _| assert!(v.approving.is_none()));

        // Left with Esc and approved anew, it runs.
        focus_the_line(&view, cx);
        cx.simulate_keystrokes("escape");
        let prompt = unlock_stands(&view, cx);
        view.update(cx, |v, cx| v.approve(cx));
        passes(&prompt, cx);
        wait(cx, "the approval", |_| !near.asked("ApproveAsk").is_empty());
        assert!(near.asked("DeclineAsk").is_empty());
    }
}

/// A decline that was begun while the unlock's prompt stood ends that unlock,
/// also where it is left again with Esc: the prompt is taken away, and passed
/// all the same it runs nothing. The card approves at once by a press of its
/// own, whose prompt the late answer of the first leaves standing.
#[gpui::test]
fn a_decline_that_was_left_takes_a_new_press_to_approve(cx: &mut TestAppContext) {
    for anew in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        a_command_and_questions(&near, &second);
        let told = Told::new();
        let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
        cx.simulate_resize(gpui::size(px(1200.), px(1600.)));
        to_card(&view, "bead-s", cx);
        let (first, closed) = unlock_stands_until(&view, cx);
        click_on(cx, "approve bead-s 7");
        assert!(view.read_with(cx, |v, _| v.approving.is_some()));
        assert!(!closed.get());
        begins(&view, "", cx);
        assert!(closed.get(), "its prompt is taken away");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        view.read_with(cx, |v, _| assert!(v.approving.is_none()));
        assert!(drawn(cx, "approve bead-s 7"));

        if !anew {
            passes(&first, cx);
            assert!(near.asked("ApproveAsk").is_empty());
            view.read_with(cx, |v, _| assert!(v.approving.is_none()));
        }
        let (second_prompt, closed) = unlock_stands_until(&view, cx);
        click_on(cx, "approve bead-s 7");
        assert!(view.read_with(cx, |v, _| v.approving.is_some()));
        if anew {
            passes(&first, cx);
            assert!(near.asked("ApproveAsk").is_empty());
            assert!(view.read_with(cx, |v, _| v.approving.is_some()));
        }
        passes(&second_prompt, cx);
        wait(cx, "the approval", |_| !near.asked("ApproveAsk").is_empty());
        cx.run_until_parked();
        assert_eq!(near.asked("ApproveAsk").len(), 1);
        assert!(near.asked("DeclineAsk").is_empty() && !closed.get());
    }
}

/// It is over in its yard under another name too, given to it while the window
/// shows another, and once the yard was lost and found.
#[gpui::test]
fn an_unlock_that_a_decline_ended_is_over_wherever_its_yard_went(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    to_card(&view, "bead-s", cx);
    let (prompt, closed) = unlock_stands_until(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    begins(&view, "", cx);
    view.update_in(cx, |v, window, cx| v.leave_decline(window, cx));
    view.update_in(cx, |v, window, cx| {
        v.show("second home", true, cx);
        v.adding = Some(Adding::Rename(settings::HERE.into()));
        (v.yard_name).update(cx, |field, cx| field.set_value("workshop", window, cx));
        v.rename_yard(cx);
        assert_eq!(v.yard_said, None);
        v.show("workshop", true, cx);
    });
    to_card(&view, "bead-s", cx);
    assert!(closed.get());
    passes(&prompt, cx);
    assert!(near.asked("ApproveAsk").is_empty());
    let (stands, _) = unlock_stands_until(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    passes(&stands, cx);
    wait(cx, "the approval", |_| !near.asked("ApproveAsk").is_empty());
    assert_eq!(near.asked("ApproveAsk").len(), 1);
}

/// A secret whose giving waited for the unlock as its ask was put aside is back
/// in its field, as after a cancelled prompt: the yard did not take the putting
/// aside. Where the yard took it, or the ask was declined, it is forgotten, and
/// the prompt gives it to nobody.
#[gpui::test]
fn a_secret_that_waited_for_its_unlock_is_kept_where_its_card_stays(cx: &mut TestAppContext) {
    for (call, refused) in [
        ("DeferAsk", true),
        ("DeferAsk", false),
        ("DeclineAsk", false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
        yard.answer(call, if refused { AWAY } else { "{}" });
        let (prompt, closed) = unlock_stands_until(&view, cx);
        cx.simulate_keystrokes("escape i");
        cx.simulate_input(VALUE);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(secret_field(&view, cx).0, "");
        view.update_in(cx, |v, window, cx| match call {
            "DeferAsk" => v.later_now(cx),
            _ => v.decline_now(window, cx),
        });
        assert!(closed.get(), "{call}");
        wait(cx, call, |_| !yard.asked(call).is_empty());
        if refused {
            wait(cx, "why it was not put aside", |cx| {
                notice(&view, cx).starts_with("not put aside")
            });
        }
        cx.run_until_parked();
        let kept = if refused { VALUE } else { "" };
        assert_eq!(secret_field(&view, cx).0, kept, "{call} refused: {refused}");
        passes(&prompt, cx);
        assert!(yard.asked("GiveSecret").is_empty());
        assert_eq!(secret_field(&view, cx).0, kept);
    }
}

/// Nor does a person who passes the prompt at the very moment in which it is
/// taken away.
#[gpui::test]
fn an_unlock_passed_as_a_decline_begins_runs_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    to_card(&view, "bead-s", cx);
    let prompt = unlock_stands(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    view.update_in(cx, |v, window, cx| {
        prompt.try_send(true).unwrap();
        v.decline_now(window, cx);
        v.leave_decline(window, cx);
    });
    cx.run_until_parked();
    assert!(near.asked("ApproveAsk").is_empty());
    view.read_with(cx, |v, _| assert!(v.approving.is_none()));
}

/// The unlock of a command goes on while another card is declined: it is that
/// ask's alone that is turned from.
#[gpui::test]
fn a_decline_ends_no_unlock_of_another_ask(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    to_card(&view, "bead-s", cx);
    let (prompt, closed) = unlock_stands_until(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    to_card(&view, "bead-a", cx);
    begins(&view, "not mine to take", cx);
    focus_the_line(&view, cx);
    cx.simulate_keystrokes("enter");
    wait(cx, "the decline", |_| !near.asked("DeclineAsk").is_empty());
    assert!(!closed.get());
    passes(&prompt, cx);
    wait(cx, "the approval", |_| !near.asked("ApproveAsk").is_empty());
}

/// A command that was to be put aside while its unlock stood, which the yard
/// did not take, waits for a press of its own as well.
#[gpui::test]
fn putting_a_command_aside_ends_its_unlock(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    near.answer("DeferAsk", AWAY);
    to_card(&view, "bead-s", cx);
    let (prompt, closed) = unlock_stands_until(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    view.update(cx, |v, cx| v.later_now(cx));
    wait(cx, "why it was not put aside", |cx| {
        notice(&view, cx).starts_with("not put aside")
    });
    assert!(closed.get());
    passes(&prompt, cx);
    assert!(near.asked("ApproveAsk").is_empty());
    view.read_with(cx, |v, _| assert!(v.approving.is_none()));
}

/// Nor is a pick made that waited for the unlock while its ask was being
/// declined: not once the decline is left, and not in the place of the pick
/// that left it.
#[gpui::test]
fn a_pick_made_before_a_decline_is_not_made_after_it(cx: &mut TestAppContext) {
    for back in ["escape", "2"] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
        let (prompt, closed) = unlock_stands_until(&view, cx);
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        cx.simulate_keystrokes("1 enter");
        cx.run_until_parked();
        begins(&view, "", cx);
        assert!(closed.get());
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        cx.simulate_keystrokes(back);
        cx.run_until_parked();
        assert!(!placeholder(&view, cx).starts_with("Why decline?"));
        passes(&prompt, cx);
        assert!(yard.asked("AnswerAsk").is_empty(), "back by {back}");
    }
}

/// Nor where the decline was sent and could not reach the yard while another
/// card was open: the command is being declined still.
#[gpui::test]
fn an_unlock_runs_nothing_whose_decline_did_not_go(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    near.answer("DeclineAsk", AWAY);
    to_card(&view, "bead-s", cx);
    let prompt = unlock_stands(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    begins(&view, "not this week", cx);
    // Its answer is heard with another card open: no turn is between the keys.
    cx.simulate_keystrokes("enter up");
    assert_ne!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-s".into()))
    );
    wait(cx, "why it did not go", |cx| {
        notice(&view, cx).starts_with("not declined")
    });
    passes(&prompt, cx);
    assert!(near.asked("ApproveAsk").is_empty());
    assert_eq!(near.asked("DeclineAsk").len(), 1);
    to_card(&view, "bead-s", cx);
    assert!(asks_why(&view, "not this week", cx));
}

/// A pick that waits for the unlock is no answer once its ask is being
/// declined, with another of its bead's cards open too: its words are the
/// decline's.
#[gpui::test]
fn an_unlock_passed_late_picks_nothing_that_is_being_declined(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
    let prompt = unlock_stands(&view, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("1 enter");
    cx.run_until_parked();
    begins(&view, "I do not know them", cx);
    view.update(cx, |v, cx| v.select_ask("bead-s".into(), 8, cx));
    passes(&prompt, cx);
    assert!(yard.asked("AnswerAsk").is_empty());
    view.update(cx, |v, cx| v.select_ask("bead-s".into(), 7, cx));
    cx.run_until_parked();
    assert!(asks_why(&view, "I do not know them", cx));
    // A pick leaves the decline, as it does on any question, and goes.
    let prompt = unlock_stands(&view, cx);
    view.update(cx, |v, cx| v.pick(1, cx));
    assert!(!placeholder(&view, cx).starts_with("Why decline?"));
    focus_the_line(&view, cx);
    cx.simulate_keystrokes("enter");
    passes(&prompt, cx);
    wait(cx, "the pick", |_| !yard.asked("AnswerAsk").is_empty());
}

/// A secret asks for no words: a decline of it that did not go leaves its
/// field, and the unlock that stood gives nothing by being passed late. Given
/// anew, it is given.
#[gpui::test]
fn an_unlock_passed_late_gives_nothing_that_was_declined(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
    yard.answer("DeclineAsk", AWAY);
    yard.answer("GiveSecret", r#"{"result": {"given": ["BOOKS_TOKEN"]}}"#);
    let prompt = unlock_stands(&view, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input(VALUE);
    click_on(cx, "give bead-s 7");
    click_on(cx, "decline bead-s 7");
    wait(cx, "why it did not go", |cx| {
        notice(&view, cx).starts_with("not declined")
    });
    passes(&prompt, cx);
    assert!(yard.asked("GiveSecret").is_empty());
    assert!(drawn(cx, "give bead-s 7") && !drawn(cx, "send decline bead-s 7"));

    let prompt = unlock_stands(&view, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input(VALUE);
    click_on(cx, "give bead-s 7");
    passes(&prompt, cx);
    wait(cx, "the value", |_| !yard.asked("GiveSecret").is_empty());
}

/// A command put aside while its unlock stood, on the phone or from its row,
/// waits: the unlock passed late runs nothing. One that was put aside before
/// is approved early from its card.
#[gpui::test]
fn an_unlock_passed_late_runs_nothing_that_was_put_aside(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_run_ask(&yard, &file, cx);
    let prompt = unlock_stands(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    let mut aside = queued_run_about("May the builder crew send?", "put aside", false);
    aside["run"] = weighty_run_of();
    aside["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
    let queue = json!({"result": {"open": [], "decided": [aside]}});
    yard.answer("UserAsks", &queue.to_string());
    yard.answer("Bead", &weighty_run_bead(None, "put aside"));
    view.update(cx, |v, cx| v.run(vec![Effect::Asks(Width::Whole)], cx));
    wait(cx, "it put aside", |cx| {
        decided_in_queue(&view, cx, "bead-s", 7)
    });
    passes(&prompt, cx);
    assert!(yard.asked("ApproveAsk").is_empty());
    view.read_with(cx, |v, _| assert!(v.approving.is_none()));

    open_decided(&view, cx, "bead-s", 7);
    wait(cx, "its card", |cx| drawn(cx, "approve bead-s 7"));
    let prompt = unlock_stands(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    passes(&prompt, cx);
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}

/// The words of a pick that its yard refuses are in the line of their card
/// where that yard was left and is open again by then, and go nowhere from it
/// by opening another card and coming back.
#[gpui::test]
fn words_that_come_back_are_in_the_line_of_their_card_after_another_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    near.answer("AnswerAsk", AWAY);
    to_card(&view, "bead-a", cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("2 i");
    cx.simulate_input("because");
    // The refusal is heard once the yard is open again: no turn is between the
    // keys.
    cx.simulate_keystrokes("enter secondary-2 secondary-1");
    wait(cx, "why it did not go", |cx| {
        refused_of(&view, cx, "bead-a", 3) == "not answered: the yard is away"
    });
    assert_eq!(near.asked("AnswerAsk").len(), 1);
    assert_eq!(typed(&view, cx), "because");
    there_and_back(false, &view, "bead-a", cx, |_| {});
    assert_eq!(typed(&view, cx), "because");
}

/// Esc is for what is in view: over a list of Done, under the away screen and
/// in the history's filter it leaves no decline of the card behind them, whose
/// words would then go with the answer the card recommends.
#[gpui::test]
fn esc_leaves_no_decline_that_is_out_of_view(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_command_and_questions(&near, &second);
    let told = Told::new();
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
    to_card(&view, "bead-a", cx);
    begins(&view, "not mine to take", cx);

    view.update_in(cx, |v, window, cx| {
        v.show_decide(crate::window::decide::DecideSection::Aside, cx);
        window.focus(&v.focus.clone(), cx);
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.decide_history_list()));
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.decide_history_list()));
    assert!(asks_why(&view, "not mine to take", cx), "a list of Done");

    wait(cx, "the history", |cx| {
        decided_in_queue(&view, cx, "bead-d", 11)
    });
    let filtering = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            v.filter.focus_handle(cx).is_focused(window)
        })
    };
    cx.simulate_keystrokes("/");
    assert!(filtering(cx));
    cx.simulate_keystrokes("escape");
    assert!(!filtering(cx));
    assert!(asks_why(&view, "not mine to take", cx), "the filter");

    view.update_in(cx, |v, window, cx| {
        v.down = Some("signed out".into());
        v.away = Away::SignedOut;
        window.focus(&v.focus.clone(), cx);
        v.leave(&Leave, window, cx);
        v.down = None;
        v.away = Away::Trying;
        v.shown(cx);
    });
    cx.run_until_parked();
    assert!(asks_why(&view, "not mine to take", cx), "the away screen");

    // On its card the press leaves it.
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.declining().is_none()));
}

/// A yard is given another name while a decline is on its way, and the decline
/// does not go: its card, in the yard of the new name, has the words again and
/// sends them. The same with the words of an answer.
#[gpui::test]
fn words_that_come_back_find_a_yard_that_was_renamed(cx: &mut TestAppContext) {
    for decline in [true, false] {
        for shown in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let (near, second) = (Yard::start(), Yard::start());
            a_command_and_questions(&near, &second);
            let told = Told::new();
            let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &told, false, cx);
            let call = ["AnswerAsk", "DeclineAsk"][usize::from(decline)];
            near.answer(call, AWAY);
            to_card(&view, "bead-a", cx);
            match decline {
                true => begins(&view, "not mine to take", cx),
                false => {
                    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
                    cx.simulate_keystrokes("2 i");
                    cx.simulate_input("not mine to take");
                }
            }
            // The refusal is heard once the yard has its new name: no turn is
            // between the send and that.
            view.update_in(cx, |v, window, cx| v.decide(window, cx));
            view.update_in(cx, |v, window, cx| {
                if !shown {
                    v.show("second home", true, cx);
                }
                v.adding = Some(Adding::Rename(settings::HERE.into()));
                (v.yard_name).update(cx, |field, cx| field.set_value("workshop", window, cx));
                v.rename_yard(cx);
                assert_eq!(v.yard_said, None);
            });
            wait(cx, "why it did not go", |_| near.asked(call).len() == 1);
            wait(cx, "the card let go of", |cx| {
                view.update(cx, |v, _| {
                    let session = v.held.get("workshop").map_or(v.session, |h| h.session);
                    v.model_in(session)
                        .is_some_and(|m| m.sending("bead-a", 3).is_none())
                })
            });
            if !shown {
                view.update(cx, |v, cx| v.show("workshop", true, cx));
            }
            to_card(&view, "bead-a", cx);
            assert_eq!(typed(&view, cx), "not mine to take", "{call}, {shown}");
            assert_eq!(
                asks_why(&view, "not mine to take", cx),
                decline,
                "{call}, {shown}"
            );
        }
    }
}
