//! Window tests of a decline that was begun: it stays one, whichever card or
//! yard is open meanwhile, and nothing of its ask runs or is answered until it
//! is left.

use super::*;

/// Declines the open card in the words `said`, without sending them.
fn begins(view: &Entity<Footplate>, said: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("d");
    cx.simulate_input(said);
    cx.run_until_parked();
    assert_eq!(typed(view, cx), said);
}

/// Whether the open card asks for the words of its decline, with `said` in the
/// line.
fn asks_why(view: &Entity<Footplate>, said: &str, cx: &mut VisualTestContext) -> bool {
    placeholder(view, cx).starts_with("Why decline?") && typed(view, cx) == said
}

/// The weighty command of bead-s beside the three questions of bead-a, in this
/// machine's yard and a second one's.
fn a_command_and_questions(near: &Yard, second: &Yard) {
    a_second_yard_of_jo(second);
    a_yard_of_jo(near);
    let mut command = queued_run_about("May the builder crew send updates from crm?", "", false);
    command["run"] = weighty_run_of();
    command["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    let open = queue["result"]["open"].as_array_mut().unwrap();
    open.insert(0, command);
    near.answer("UserAsks", &queue.to_string());
    near.answer("Bead", &bead_three());
    near.answer_for("Bead", "bead", "bead-s", &weighty_run_bead(None, "open"));
    for call in ["AnswerAsk", "DeferAsk", "DeclineAsk"] {
        near.answer(call, "{}");
    }
}

/// Opens the card of `bead` in Decide, once it is read.
fn to_card(view: &Entity<Footplate>, bead: &str, cx: &mut VisualTestContext) {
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

fn focus_the_line(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        window.focus(&v.line.focus_handle(cx), cx)
    });
}
