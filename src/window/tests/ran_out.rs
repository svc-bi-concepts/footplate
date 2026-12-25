//! Window tests of a general card, which the yard runs for one hour from its
//! asking: how long it is still good for, that it approves nothing and calls
//! for nobody once that hour is over, and that it is asked for again.

use super::*;

use super::answer_in_place::{queue, to_page};
use super::decide_cards::{hold_cards, later, let_go};
use super::declines::{begins, passes, to_card, unlock_stands_until};
use crate::window::ask::{ASK_AGAIN_WORDS, RAN_OUT_LINE};
use crate::window::commands::Id;

/// The weighty run ask 7 of bead-s as a general card asked for `minutes` ago,
/// in `state`, as the queue lists it and as its bead has it.
fn general(minutes: i64, state: &str) -> (Value, Value) {
    let since = (chrono::Utc::now() - chrono::TimeDelta::minutes(minutes)).to_rfc3339();
    let mut run = weighty_run_of();
    run["general"] = run["argv"].clone();
    let mut row = queued_run_about("May the builder crew send updates from crm?", state, false);
    row["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
    let whole = if state.is_empty() { "open" } else { state };
    let mut bead: Value = serde_json::from_str(&weighty_run_bead(None, whole)).unwrap();
    for ask in [&mut row, &mut bead["result"]["asks"][0]] {
        (ask["since"], ask["run"]) = (json!(since), run.clone());
    }
    (row, bead)
}

/// A yard whose one open ask is that card.
fn yard_with(minutes: i64) -> Yard {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (row, bead) = general(minutes, "");
    yard.answer("UserAsks", &queue(&[row]));
    yard.answer("Bead", &bead.to_string());
    for call in ["DeferAsk", "DeclineAsk"] {
        yard.answer(call, "{}");
    }
    yard
}

/// Its card, open in Decide with the keys in the window.
fn on_the_card<'a>(
    yard: &Yard,
    file: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened_on_the_ask(env_on(yard, file), file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    (view, cx)
}

/// What the dock counts.
fn counted(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().decisions_count())
}

/// `minutes` go by.
fn go_by(view: &Entity<Footplate>, minutes: i64, cx: &mut VisualTestContext) {
    let then = chrono::Utc::now() + chrono::TimeDelta::minutes(minutes);
    view.update(cx, |v, cx| v.run_outs_at(then, cx));
}

/// Whether the card of the ask offers what can be done with it once it ran
/// out, and nothing that would come to nothing.
fn over(cx: &mut VisualTestContext) -> bool {
    drawn(cx, "ran out bead-s 7")
        && drawn(cx, "ask again bead-s 7")
        && drawn(cx, "decline bead-s 7")
        && !drawn(cx, "approve bead-s 7")
        && !drawn(cx, "later bead-s 7")
}

/// While its hour lasts the card is approved as ever. Once it is over the
/// prompt that stood goes, its answer runs nothing, the card counts no more and
/// asks for a new one where it approved; the press that was on its way to
/// approve it does nothing.
#[gpui::test]
fn a_card_that_runs_out_under_a_prompt_approves_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = yard_with(19);
    let (view, cx) = on_the_card(&yard, &file, cx);
    let clock = hold_cards(&view, cx);
    let (prompt, closed) = unlock_stands_until(&view, cx);
    assert!(drawn(cx, "approve bead-s 7") && drawn(cx, "later bead-s 7"));
    assert!(!drawn(cx, "ran out bead-s 7") && !drawn(cx, "decide ran out"));
    assert_eq!(counted(&view, cx), 1);
    view.update(cx, |v, cx| v.approve(cx));
    cx.run_until_parked();
    go_by(&view, 30, cx);
    assert!(!closed.get() && counted(&view, cx) == 1);

    go_by(&view, 42, cx);
    assert!(closed.get());
    passes(&prompt, cx);
    assert!(over(cx) && drawn(cx, "decide ran out"));
    assert_eq!(counted(&view, cx), 0);
    cx.simulate_keystrokes("secondary-enter");
    let_go(cx, "enter");
    cx.run_until_parked();
    assert!(yard.asked("DeclineAsk").is_empty());

    later(&clock, 600);
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the decline", |_| !yard.asked("DeclineAsk").is_empty());
    assert_eq!(yard.asked("DeclineAsk")[0]["words"], json!(ASK_AGAIN_WORDS));
    assert!(yard.asked("ApproveAsk").is_empty());
    wait(cx, "its notice", |cx| notice(&view, cx) == "Asked again");
}

/// One that ran out before the window opened stands apart and is not put
/// aside, by its button, its key or the menu. Asked for again and refused, it
/// stays, with the words of a decline that was left.
#[gpui::test]
fn a_card_that_ran_out_is_asked_for_again_or_declined(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = yard_with(300);
    yard.answer(
        "DeclineAsk",
        r#"{"error": {"code": "away", "message": "the yard is away"}}"#,
    );
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the column", |cx| {
        to_decisions(&view, cx);
        drawn(cx, "decide ran out")
    });
    // Nothing waits, so Decide opens none by itself.
    assert_ne!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-s".into()))
    );
    click_on(cx, "decide row bead-s 7");
    to_card(&view, "bead-s", cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    assert!(over(cx));
    assert_eq!(counted(&view, cx), 0);
    let can = |id: Id, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.can(id, window, cx))
    };
    assert!(can(Id::CardApprove, cx) && can(Id::CardDecline, cx));
    assert!(!can(Id::CardPutAside, cx));
    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    assert!(yard.asked("DeferAsk").is_empty());

    // A decline that was begun is no press to ask again, and keeps its words.
    begins(&view, "not mine to take", cx);
    assert!(!drawn(cx, "ask again bead-s 7"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let kept = typed(&view, cx);
    click_on(cx, "ask again bead-s 7");
    wait(cx, "the refusal", |cx| {
        refused_of(&view, cx, "bead-s", 7).starts_with("not asked again")
    });
    assert_eq!(yard.asked("DeclineAsk").len(), 1);
    assert!(over(cx) && typed(&view, cx) == kept);
    view.read_with(cx, |v, _| assert!(v.declining().is_none()));

    yard.answer("DeclineAsk", "{}");
    click_on(cx, "ask again bead-s 7");
    wait(cx, "the second", |_| yard.asked("DeclineAsk").len() == 2);
    assert_eq!(yard.asked("DeclineAsk")[1]["words"], json!(ASK_AGAIN_WORDS));
    assert!(yard.asked("ApproveAsk").is_empty());
}

/// A prompt whose card is out of view says over the window why it went.
#[gpui::test]
fn a_prompt_that_runs_out_of_view_says_so(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = yard_with(19);
    let (view, cx) = on_the_card(&yard, &file, cx);
    let (_prompt, closed) = unlock_stands_until(&view, cx);
    view.update(cx, |v, cx| v.approve(cx));
    view.update_in(cx, |v, window, cx| v.select(Selected::Yard, window, cx));
    cx.run_until_parked();
    assert!(!closed.get());
    go_by(&view, 42, cx);
    assert!(closed.get());
    let said = notice(&view, cx);
    assert!(said.ends_with(RAN_OUT_LINE), "{said}");
}

/// One that was put aside runs out as well: brought back it would be as dead,
/// so its card in the history asks again too.
#[gpui::test]
fn a_card_put_aside_runs_out_as_well(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (mut row, bead) = general(19, "put aside");
    row["until"] = json!((chrono::Utc::now() + chrono::TimeDelta::hours(5)).to_rfc3339());
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [], "decided": [row]}}).to_string(),
    );
    yard.answer("Bead", &bead.to_string());
    yard.answer("DeclineAsk", "{}");
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().decided_count() == 1)
    });
    open_decided(&view, cx, "bead-s", 7);
    unlock_as(&view, cx, true, true);
    assert!(drawn(cx, "approve bead-s 7") && !drawn(cx, "ran out bead-s 7"));
    go_by(&view, 42, cx);
    assert!(drawn(cx, "ran out bead-s 7") && drawn(cx, "decline bead-s 7"));
    assert!(!drawn(cx, "approve bead-s 7"));
    click_on(cx, "ask again bead-s 7");
    wait(cx, "the decline", |_| !yard.asked("DeclineAsk").is_empty());
    assert_eq!(yard.asked("DeclineAsk")[0]["words"], json!(ASK_AGAIN_WORDS));
}

/// So does the card on its bead's page.
#[gpui::test]
fn a_card_on_its_bead_s_page_asks_again(cx: &mut TestAppContext) {
    let yard = yard_with(300);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    // Tall enough for the long command and the button under it.
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    to_page(&view, "bead-s", cx);
    wait(cx, "the card", |cx| drawn(cx, "ask again bead-s 7"));
    assert!(drawn(cx, "ran out bead-s 7") && !drawn(cx, "approve bead-s 7"));
    click_on(cx, "ask again bead-s 7");
    wait(cx, "the decline", |_| !yard.asked("DeclineAsk").is_empty());
    assert_eq!(yard.asked("DeclineAsk")[0]["words"], json!(ASK_AGAIN_WORDS));
    assert!(yard.asked("ApproveAsk").is_empty());
}

/// The hour ends with no event from the yard: the window takes note itself.
#[gpui::test]
fn the_window_takes_note_as_the_hour_ends(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    // Two seconds short of its hour.
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let since = chrono::Utc::now() - chrono::TimeDelta::seconds(3598);
    let (mut row, mut bead) = general(0, "");
    row["since"] = json!(since.to_rfc3339());
    bead["result"]["asks"][0]["since"] = row["since"].clone();
    yard.answer("UserAsks", &queue(&[row]));
    yard.answer("Bead", &bead.to_string());
    let (view, cx) = on_the_card(&yard, &file, cx);
    wait_reread(cx, "its end", |cx| counted(&view, cx) == 0);
    assert!(over(cx));
}
