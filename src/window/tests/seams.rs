//! Window tests of what happens between places: a yard lost and found under
//! what the person was doing, and the window gone to another yard.

use super::*;

/// The yard goes away with Decide's card open and option 2 picked on it, and
/// is found again: the pick stands, and Return sends it, where the card
/// recommends option 1.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn return_sends_the_option_picked_before_the_yard_went_away(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &asks_three());
        yard.answer("Bead", &bead_three());
        yard.answer("AnswerAsk", "{}");
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    wait(cx, "the card", |cx| {
        to_decisions(&view, cx);
        has_bead(&view, cx, "bead-a")
    });
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    assert_eq!(current_ask_of(&view, cx), 3);
    cx.simulate_keystrokes("2");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    let yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the bead read again", |cx| {
        has_bead(&view, cx, "bead-a")
    });
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
    assert_eq!(
        yard.asked("AnswerAsk"),
        [json!({"bead": "bead-a", "ask": 3, "option": 2, "actor": "jo"})]
    );
}

/// The window on the yard at `yard.sock` in `dir`, which is tried again after
/// a breath where it went away.
#[cfg(unix)]
fn watched<'a>(
    dir: &tempfile::TempDir,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let file = dir.path().join("footplate/settings.json");
    Settings::default().write(&file).unwrap();
    let env = Env {
        socket: dir.path().join("yard.sock"),
        ..Env::default()
    };
    let (view, cx) = watching_at(env, &file, cx);
    wait(cx, "the yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some() && v.down.is_none())
    });
    (view, cx)
}

/// Stops `yard`, waits until the window says that it reconnects, and starts
/// it again at its socket: the yard as the window found it again.
#[cfg(unix)]
fn lost_and_found(
    yard: Yard,
    start: impl FnOnce() -> Yard,
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> Yard {
    yard.stop();
    drop(yard);
    wait(cx, "that the yard reconnects", |cx| {
        view.read_with(cx, |v, _| v.reconnecting())
    });
    cx.run_until_parked();
    let yard = start();
    wait(cx, "the yard again", |cx| {
        view.read_with(cx, |v, _| v.down.is_none())
    });
    cx.run_until_parked();
    yard
}
