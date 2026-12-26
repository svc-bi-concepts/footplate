//! Window tests of what happens between places: a yard lost and found under
//! what the person was doing, and the window gone to another yard.

use super::*;

#[cfg(unix)]
use super::decide_cards::{hold_cards, later, waiting_without};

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

/// The yard goes away while a decline waits for its words, and is found
/// again: it is a decline still, and Return sends the words as one, never with
/// the answer the card recommends.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn a_decline_begun_before_the_yard_went_away_is_one_after(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &asks_three());
        yard.answer("Bead", &bead_three());
        yard.answer("DeclineAsk", "{}");
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    wait(cx, "the card", |cx| {
        to_decisions(&view, cx);
        has_bead(&view, cx, "bead-a")
    });
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("d");
    cx.simulate_input("not mine to take");
    let yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the bead read again", |cx| {
        has_bead(&view, cx, "bead-a")
    });
    assert!(placeholder(&view, cx).starts_with("Why decline?"));
    assert_eq!(typed(&view, cx), "not mine to take");
    view.update_in(cx, |v, window, cx| {
        window.focus(&v.line.focus_handle(cx), cx)
    });
    cx.simulate_keystrokes("enter");
    wait(cx, "the decline", |_| !yard.asked("DeclineAsk").is_empty());
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// The yard goes away while words are typed on Decide's card: found again,
/// the line has the keys as soon as the card is read, and the rest of the
/// words goes on in it. No letter of theirs is one of the card's keys.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn words_typed_on_a_card_go_on_when_the_yard_is_found_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &asks_three());
        yard.answer("Bead", &bead_three());
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    wait(cx, "the card", |cx| {
        to_decisions(&view, cx);
        has_bead(&view, cx, "bead-a")
    });
    assert!(window_has_keys(&view, cx));
    cx.simulate_keystrokes("i");
    cx.simulate_input("Wait");
    let _yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the bead read again", |cx| {
        has_bead(&view, cx, "bead-a")
    });
    cx.run_until_parked();
    cx.simulate_input(" 2 days");
    assert_eq!(typed(&view, cx), "Wait 2 days");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 0);
    // Esc leaves the line, and the card has its keys.
    cx.simulate_keystrokes("escape 2");
    assert_eq!(typed(&view, cx), "Wait 2 days");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
}

/// The question an answer is being typed on is dealt with elsewhere while the
/// yard is away: found again, the bead's next question stands in its place
/// with an empty line. Its Return sends none of the words, which stay with
/// the question they were typed on.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn words_typed_before_the_yard_went_away_answer_no_other_question(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = |gone: &[u64]| {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        waiting_without(&yard, gone);
        yard.answer("Bead", &bead_three());
        yard.answer("AnswerAsk", "{}");
        yard
    };
    let yard = start(&[]);
    let (view, cx) = watched(&dir, cx);
    wait(cx, "the card", |cx| {
        to_decisions(&view, cx);
        has_bead(&view, cx, "bead-a")
    });
    let clock = hold_cards(&view, cx);
    assert_eq!(current_ask_of(&view, cx), 3);
    cx.simulate_keystrokes("i");
    cx.simulate_input("not before");
    let yard = lost_and_found(yard, || start(&[3]), &view, cx);
    wait(cx, "the bead read again", |cx| {
        has_bead(&view, cx, "bead-a")
    });
    assert_eq!(current_ask_of(&view, cx), 4);
    assert_eq!(typed(&view, cx), "");
    view.read_with(cx, |v, _| {
        assert_eq!(v.ask_words[&("bead-a".to_string(), 3)], "not before")
    });
    assert!(notice(&view, cx).contains("kept with it"));
    later(&clock, 600);
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
    assert_eq!(
        yard.asked("AnswerAsk"),
        [json!({"bead": "bead-a", "ask": 4, "option": 1, "actor": "jo"})]
    );
}

/// The yard offers bead-q, which it does not park, these moves, one to a
/// place each, and takes the one to `shape`.
fn offers_moves(yard: &Yard, places: &[&str]) {
    let actions: Vec<_> = (places.iter())
        .map(|to| {
            json!({"kind": "done", "label": format!("move to {to}"), "outcome": to,
                   "to": to, "note_required": *to == "shape"})
        })
        .collect();
    yard.answer("Waiting", r#"{"result": []}"#);
    yard.answer(
        "Bead",
        r#"{"result": {"id": "bead-q", "title": "Bead q", "body": "b", "stage": "triage",
            "labels": [], "notes": [], "asks": []}}"#,
    );
    yard.answer(
        "BeadMoves",
        &json!({"result": {
            "bead": "bead-q", "title": "Bead q", "depot": "yardr", "stage": "triage",
            "group": "triage", "since": "2026-10-08T09:00:00Z", "revision": "rev-q",
            "actions": actions
        }})
        .to_string(),
    );
    yard.answer(
        "MoveBead",
        r#"{"result": {"bead": "bead-q", "stage": "shape"}}"#,
    );
}

/// Opens bead-q's own page, picks its second move there and types half of the
/// note it wants.
fn pick_on_the_page(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    to_timetable(view, cx);
    view.update_in(cx, |v, window, cx| {
        v.change_in_window(Some(window), cx, |m| {
            m.select(Selected::Bead("bead-q".into()))
        })
    });
    wait(cx, "the moves", |cx| drawn(cx, "waiting move bead-q 2"));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("2 i");
    cx.simulate_input("Too big");
    assert_eq!(move_picked(view, cx), Some(2));
}

fn move_picked(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<usize> {
    view.read_with(cx, |v, _| v.model.as_ref()?.picked_move("bead-q"))
}

/// The yard goes away over an open bead's own page, with a move picked there
/// and its note half typed: found again, both stand as they do on a parked
/// bead's card, the rest of the note goes on in the line, and Return makes the
/// move that was picked, though the yard counts it otherwise now.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn a_move_picked_on_a_bead_s_page_stands_when_the_yard_is_found_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = |places: &[&str]| {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        offers_moves(&yard, places);
        yard
    };
    let yard = start(&["backlog", "shape"]);
    let (view, cx) = watched(&dir, cx);
    pick_on_the_page(&view, cx);

    let yard = lost_and_found(yard, || start(&["shape", "backlog"]), &view, cx);
    wait(cx, "the moves again", |cx| {
        !yard.asked("BeadMoves").is_empty() && drawn(cx, "waiting move bead-q 2")
    });
    wait(cx, "the pick on its move", |cx| {
        move_picked(&view, cx) == Some(1)
    });
    cx.simulate_input(" for one");
    assert_eq!(typed(&view, cx), "Too big for one");
    cx.simulate_keystrokes("escape enter");
    wait(cx, "the move", |_| !yard.asked("MoveBead").is_empty());
    assert_eq!(
        yard.asked("MoveBead"),
        [
            json!({"bead": "bead-q", "outcome": "shape", "note": "Too big for one",
                "revision": "rev-q", "actor": "jo"})
        ]
    );
}

/// Another yard opened over a bead's own page, with a move picked there and
/// its note half typed: back on the page both stand, though the yard's queue
/// was read again meanwhile, which says nothing of that page's moves.
#[gpui::test]
fn a_move_picked_on_a_bead_s_page_stands_after_another_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    offers_moves(&near, &["backlog", "shape"]);
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    let decides = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        state_of(view, cx, "this machine").contains("decision")
    };
    pick_on_the_page(&view, cx);
    to_second(&view, cx);
    assert!(!decides(&view, cx));
    let moves = near.asked("BeadMoves").len();
    offers_moves(&near, &["shape", "backlog"]);
    near.answer("UserAsks", &asks_three());
    near.emit(
        r#"{"seq": 41, "kind": "noted", "actor": "yardmaster", "bead": "bead-a", "data": {"note": 3}, "at": "2026-10-08T09:40:00Z"}"#,
    );
    wait(cx, "the queue read again", |cx| decides(&view, cx));

    cx.simulate_keystrokes("secondary-1");
    wait(cx, "the moves again", |cx| {
        near.asked("BeadMoves").len() > moves && drawn(cx, "waiting move bead-q 2")
    });
    assert_eq!(move_picked(&view, cx), Some(1));
    assert_eq!(typed(&view, cx), "Too big");
}

/// Words typed on a card in a conversation stay there, and the keys with
/// them: the card scrolled out of view and back, and the yard lost and found.
/// Nothing of them goes into the mail under it.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn words_typed_on_a_card_in_a_conversation_go_on(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut said: Vec<String> = (1..=40).map(|n| format!("Line {n} of the talk.")).collect();
    said.push("bead-a ask 4 waits for you".to_string());
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &asks_three());
        yard.answer("Bead", &bead_three());
        let said: Vec<&str> = said.iter().map(String::as_str).collect();
        mails(&yard, &said);
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    cx.simulate_resize(gpui::size(px(1000.), px(700.)));
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    cx.run_until_parked();
    let at = Some(("bead-a".to_string(), 4));
    let card = "inline card bead-a 4";
    let stands = |cx: &mut VisualTestContext, words: &str| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let v = view.read(cx);
            assert_eq!(v.inline_focused_at(window, cx), at);
            assert_eq!(v.inline_cards[at.as_ref().unwrap()].typed(cx), words);
        });
        assert_eq!(typed(&view, cx), "");
    };
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("Wait");
    stands(cx, "Wait");
    let wheel = |cx: &mut VisualTestContext, y: f32| {
        let position = view.read_with(cx, |v, _| v.mail.viewport_bounds().center());
        cx.simulate_event(gpui::ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(y))),
            ..Default::default()
        });
        frames(cx);
    };
    wheel(cx, 900.);
    assert!(!drawn(cx, card));
    stands(cx, "Wait");
    wheel(cx, -900.);
    assert!(drawn(cx, card));
    cx.simulate_input(" for");
    stands(cx, "Wait for");
    // The keys that walk the cards go on from it there, and bring it back.
    wheel(cx, 900.);
    assert!(!drawn(cx, card));
    cx.simulate_keystrokes("f6 shift-f6");
    frames(cx);
    assert!(drawn(cx, card));
    stands(cx, "Wait for");
    cx.simulate_keystrokes("i");

    let _yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the card again", |cx| drawn(cx, card));
    cx.simulate_input(" me");
    stands(cx, "Wait for me");
}

/// A group's prompt half edited over the Yard view has the keys still when a
/// yard that went away is found again.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn a_group_s_prompt_is_typed_on_when_the_yard_is_found_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("Flows", &stage_file_flows());
        let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
        yard.answer_for("Line", "depot", "yardr", &line);
        yard.answer("Providers", &providers_answer(""));
        yard.answer("Groups", &groups_answer());
        yard.answer("Routes", &routes_answer());
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    wait(cx, "the reads", |cx| {
        groups_of(&view, cx).is_some() && routes_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry groups");
    view.update(cx, |v, cx| v.edit_group_prompt("builders", cx));
    wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
    cx.simulate_input("First. ");
    let _yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the editor again", |cx| {
        drawn(cx, "agents prompt editor")
    });
    cx.run_until_parked();
    cx.simulate_input("Then. ");
    let text = stage_typed(&view, cx).unwrap();
    assert!(text.contains("First. Then. "), "{text}");
}

/// The yard goes away under Build, with a new stage half named and words for
/// the yardmaster beside it: found again, Build stands as it was, and the
/// form and the words with it.
// Names the socket: a yard stopped and started again at its path. The "+" is
// the local operator's, whose yardr is a stand-in script.
#[cfg(unix)]
#[gpui::test]
fn build_stands_as_it_was_when_the_yard_is_found_again(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("Flows", &panel_flows());
        yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    to_build(&view, cx);
    with_yardr(&view, &program, cx);
    wait(cx, "the plus", |cx| drawn(cx, "build plus 1"));
    click_on(cx, "build chat");
    view.update_in(cx, |v, window, cx| {
        assert!(v.model.as_ref().unwrap().beside());
        window.focus(&v.line.focus_handle(cx), cx);
    });
    cx.simulate_input("Make it two");
    click_on(cx, "build plus 1");
    cx.simulate_input("check");
    let stands = |cx: &mut VisualTestContext| {
        assert!(drawn(cx, "build naming field"));
        assert_eq!(typed(&view, cx), "Make it two");
        view.read_with(cx, |v, cx| {
            assert!(v.model.as_ref().unwrap().beside());
            let form = v.build_plus.as_ref().unwrap();
            assert_eq!(form.field.read(cx).value().as_ref(), "check");
        });
    };
    stands(cx);
    let yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the line read again", |cx| {
        drawn(cx, "build stage review")
    });
    stands(cx);
    // Once: what the row reads as it opens is all that is asked.
    assert_eq!(yard.asked("Line").len(), 1);
    // The field has the keys still, though it was not drawn until the line
    // was read.
    cx.simulate_input("ed");
    let name = view.read_with(cx, |v, cx| {
        let form = v.build_plus.as_ref().unwrap();
        form.field.read(cx).value().to_string()
    });
    assert_eq!(name, "checked");
}

/// The yard goes away under a crew member's Context, with its role being
/// edited there: found again, the drawer stands with what was typed in it,
/// and the first press that shuts it shuts it.
// Names the socket: a yard stopped and started again at its path.
#[cfg(unix)]
#[gpui::test]
fn the_context_drawer_stands_when_the_yard_is_found_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("Flows", &panel_flows());
        yard.answer(
            "Line",
            &prompt_line("Build the thing.\n", "Mind the yard.\n"),
        );
        yard
    };
    let yard = start();
    let (view, cx) = watched(&dir, cx);
    wait(cx, "the yardmaster", |cx| {
        drawn(cx, "talk context yardmaster")
    });
    click_on(cx, "talk context yardmaster");
    wait(cx, "the role", |cx| drawn(cx, "context role file"));
    click_on(cx, "context edit");
    wait(cx, "the editor", |cx| drawn(cx, "context role editor"));
    stage_type(&view, cx, "Mind the yard well.\n");
    let yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the role read again", |cx| {
        drawn(cx, "context role editor")
    });
    assert_eq!(
        stage_typed(&view, cx).as_deref(),
        Some("Mind the yard well.\n")
    );
    assert_eq!(yard.asked("Line").len(), 1);
    // What is typed goes on in it, with no click first.
    cx.simulate_input("Often.");
    let longer = stage_typed(&view, cx).unwrap();
    assert!(longer.contains("Often.") && longer.contains("Mind the yard well."));
    // The button that shows it stands for it, and shuts it at one press.
    click_on(cx, "talk context yardmaster");
    assert!(!drawn(cx, "context drawer"));
    assert!(view.read_with(cx, |v, _| v.context.is_none()));
    click_on(cx, "talk context yardmaster");
    wait(cx, "the drawer", |cx| drawn(cx, "context drawer"));

    // A yard found again without that member has no conversation for it.
    let start = || {
        let yard = start();
        yard.answer(
            "Crew",
            r#"{"result": [{"name": "assembly", "enabled": true, "state": "stopped"}]}"#,
        );
        yard
    };
    let _yard = lost_and_found(yard, start, &view, cx);
    assert!(!drawn(cx, "context drawer"));
    assert!(view.read_with(cx, |v, _| v.context.is_none()));
}

/// The keys do something again as soon as what had them is gone: Esc leaves a
/// group's prompt with nothing typed, and the next one the panel it was
/// opened from, and the one after that the Yard view.
#[gpui::test]
fn esc_goes_on_after_a_prompt_s_editor_is_shut(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &stage_file_flows());
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    yard.answer_for("Line", "depot", "yardr", &line);
    yard.answer("Providers", &providers_answer(""));
    yard.answer("Groups", &groups_answer());
    yard.answer("Routes", &routes_answer());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    wait(cx, "the reads", |cx| {
        groups_of(&view, cx).is_some()
            && routes_of(&view, cx).is_some()
            && view.read_with(cx, |v, _| !v.model.as_ref().unwrap().depots().is_empty())
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry groups");
    wait(cx, "the groups", |cx| {
        drawn(cx, "agents group builders menu")
    });
    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    wait(cx, "the panel", |cx| drawn(cx, "agents edit save"));
    click_on(cx, "agents edit prompt text");
    wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
    cx.simulate_keystrokes("escape");
    wait(cx, "the panel again", |cx| drawn(cx, "agents edit save"));
    assert!(window_has_keys(&view, cx));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "agents edit save"));
    assert!(view.read_with(cx, |v, _| v.agents_shown()));
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.agents_shown()));
}

/// Esc in the review of an edit goes back to the text, as Back to Edit does,
/// with what was typed and the keys in it; a second leaves the field alone,
/// and nothing typed is dropped.
#[gpui::test]
fn esc_goes_back_from_the_review_to_the_text(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer(
        "Line",
        &prompt_line("Build the thing.\n", "Mind the yard.\n"),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    wait(cx, "the yardmaster", |cx| {
        drawn(cx, "talk context yardmaster")
    });
    click_on(cx, "talk context yardmaster");
    wait(cx, "the role", |cx| drawn(cx, "context role file"));
    click_on(cx, "context edit");
    wait(cx, "the editor", |cx| drawn(cx, "context role editor"));
    cx.simulate_input("Mind the gap. ");
    let step = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let edit = v.stage_edit.as_ref().unwrap();
            (edit.step, edit.field.read(cx).value().to_string())
        })
    };
    let (_, typed) = step(&view, cx);
    assert!(typed.contains("Mind the gap. "));
    for unlock in [true, false] {
        view.update_in(cx, |v, window, cx| {
            v.test_unlock = Some((unlock, false));
            v.review_stage_edit(window, cx);
        });
        cx.run_until_parked();
        assert_eq!(step(&view, cx).0, stagefile::StageStep::Review);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(step(&view, cx), (stagefile::StageStep::Edit, typed.clone()));
        cx.update(|window, cx| assert!(view.read(cx).stage_field_focused(window, cx)));
    }
    cx.simulate_keystrokes("escape");
    assert_eq!(step(&view, cx), (stagefile::StageStep::Edit, typed.clone()));
    assert!(window_has_keys(&view, cx));
    // In the conversation's line beside the review Esc is that line's.
    view.update_in(cx, |v, window, cx| v.review_stage_edit(window, cx));
    super::declines::focus_the_line(&view, cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(step(&view, cx).0, stagefile::StageStep::Review);
}

/// A drawer closed with its button while its editor has the keys leaves them
/// to the window: Go to… opens at its key, with no click first.
#[gpui::test]
fn go_to_opens_after_the_drawer_is_closed_on_its_editor(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer(
        "Line",
        &prompt_line("Build the thing.\n", "Mind the yard.\n"),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    wait(cx, "the yardmaster", |cx| {
        drawn(cx, "talk context yardmaster")
    });
    click_on(cx, "talk context yardmaster");
    wait(cx, "the role", |cx| drawn(cx, "context role file"));
    click_on(cx, "context edit");
    wait(cx, "the editor", |cx| drawn(cx, "context role editor"));
    cx.update(|window, cx| assert!(view.read(cx).stage_field_focused(window, cx)));
    click_on(cx, "context close");
    assert!(!drawn(cx, "context drawer"));
    cx.simulate_keystrokes("secondary-k");
    assert!(drawn(cx, "go to"));
}

/// The View menu's List, chosen with a stage half named in Build, takes the
/// form's field from under the keys: Go to… opens at its key all the same.
// The "+" is the local operator's, whose yardr is a stand-in script.
#[cfg(unix)]
#[gpui::test]
fn go_to_opens_after_list_is_chosen_from_build_s_form(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let program = crate::setup::standin::make(dir.path());
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_build(&view, cx);
    with_yardr(&view, &program, cx);
    wait(cx, "the plus", |cx| drawn(cx, "build plus 1"));
    click_on(cx, "build plus 1");
    cx.simulate_input("check");
    assert!(drawn(cx, "build naming field"));
    view.update(cx, |v, cx| v.set_flow_view(FlowView::List, cx));
    assert!(!drawn(cx, "build naming field"));
    cx.simulate_keystrokes("secondary-k");
    assert!(drawn(cx, "go to"));
}

/// Esc is the mode's in view: in Decide it leaves the pick on the card, and
/// the stage half named in Build is there when the person goes back.
// The "+" is the local operator's, whose yardr is a stand-in script.
#[cfg(unix)]
#[gpui::test]
fn esc_in_decide_keeps_the_stage_half_named_in_build(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let program = crate::setup::standin::make(dir.path());
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    yard.answer("UserAsks", &asks_three());
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_build(&view, cx);
    with_yardr(&view, &program, cx);
    wait(cx, "the plus", |cx| drawn(cx, "build plus 1"));
    click_on(cx, "build plus 1");
    cx.simulate_input("check");
    let named = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            (v.build_plus.as_ref()).map(|form| form.field.read(cx).value().to_string())
        })
    };
    assert_eq!(named(cx).as_deref(), Some("check"));

    to_decisions(&view, cx);
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    assert_eq!(current_ask_of(&view, cx), 3);
    cx.simulate_keystrokes("2");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    cx.simulate_keystrokes("escape");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 0);
    assert_eq!(named(cx).as_deref(), Some("check"));
    to_timetable(&view, cx);
    wait(cx, "the form", |cx| drawn(cx, "build naming field"));
    // In Build it is Esc's again.
    cx.simulate_keystrokes("escape");
    assert_eq!(named(cx), None);
}

/// The question before a stage is deleted waits under the settings: the first
/// Esc there is the settings'.
// The delete is the local operator's, whose yardr is a stand-in script.
#[cfg(unix)]
#[gpui::test]
fn esc_shuts_the_settings_before_the_delete_question_under_them(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let program = crate::setup::standin::make(dir.path());
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    // No bead stands in review, so that it can be deleted.
    let mut flows: Value = serde_json::from_str(&panel_flows()).unwrap();
    let stages = &mut flows["result"]["depots"][0]["flows"][0]["stages"];
    stages[0]["beads"] = stages[1]["beads"].take();
    yard.answer("Flows", &flows.to_string());
    yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_build(&view, cx);
    with_yardr(&view, &program, cx);
    click_on(cx, "build stage review");
    wait(cx, "the delete", |cx| drawn(cx, "build delete review"));
    click_on(cx, "build delete review");
    wait(cx, "the question", |cx| drawn(cx, "build confirm delete"));
    cx.simulate_keystrokes("secondary-,");
    assert!(settings_open(&view, cx));
    cx.simulate_keystrokes("escape");
    assert!(!settings_open(&view, cx));
    assert!(view.read_with(cx, |v, _| v.build_delete.is_some()));
}

/// Another yard's key over a session's screen or a picture: each is the
/// yard's that is left, and goes with it. The yard shown has its line, with
/// the keys.
#[gpui::test]
fn a_session_s_screen_goes_with_its_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    near.answer(
        "SessionScreen",
        &json!({"result": {"screen": "yardmaster"}}).to_string(),
    );
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    wait(cx, "the screen's button", |cx| {
        drawn(cx, "talk screen yardmaster")
    });
    click_on(cx, "talk screen yardmaster");
    wait(cx, "the screen", |cx| drawn(cx, "screen pane yardmaster"));
    to_second(&view, cx);
    assert!(!drawn(cx, "screen pane yardmaster"));
    assert!(line_focused(&view, cx));
    assert!(second.asked("SessionScreen").is_empty());
    // It does not come back over the first yard either.
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "this machine's yard again", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    assert!(!drawn(cx, "screen pane yardmaster"));
    // Nor does a picture stay open over the next yard, or the menu on it.
    view.update(cx, |v, cx| {
        v.image_open = Some(ImageOpen {
            hash: "aa11".into(),
            bytes: 7,
            name: "shed.png".into(),
            said: String::new(),
            back: None,
        });
        let at = gpui::point(px(400.), px(300.));
        v.open_picture_menu("aa11".into(), "shed.png".into(), at, cx);
    });
    cx.run_until_parked();
    to_second(&view, cx);
    view.read_with(cx, |v, _| {
        assert!(v.image_open.is_none() && v.picture_menu.is_none());
    });
    assert!(line_focused(&view, cx));
}

/// Words half written to the yardmaster beside Build are there again when
/// the person comes back from another yard.
#[gpui::test]
fn the_words_beside_build_are_there_after_another_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    near.answer("Flows", &panel_flows());
    near.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    to_build(&view, cx);
    click_on(cx, "build chat");
    view.update_in(cx, |v, window, cx| {
        assert!(v.model.as_ref().unwrap().beside());
        window.focus(&v.line.focus_handle(cx), cx);
    });
    cx.simulate_input("Make it two");
    to_second(&view, cx);
    assert_eq!(typed(&view, cx), "");
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "Build again", |cx| drawn(cx, "build stage new"));
    assert_eq!(typed(&view, cx), "Make it two");
}

/// Another yard's Decide opens on what waits there, whatever list the last
/// yard's was left on, and its keys are its card's: neither that list nor an
/// Invite form left open holds them. The form opens empty the next time.
#[gpui::test]
fn another_yard_s_decide_opens_on_what_waits_with_its_keys(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    near.answer("Teammates", r#"{"result": []}"#);
    near.answer("InviteTeammate", r#"{"result": {"does": []}}"#);
    near.answer(
        "UserAsks",
        &json!({"result": {"open": [], "decided": [
            {"bead": "bead-d", "bead_title": "Old business", "ask": 2,
             "question": "Done?", "asker": "yardmaster", "state": "answered",
             "option": 1, "option_label": "Yes", "since": chrono::Utc::now().to_rfc3339()}
        ]}})
        .to_string(),
    );
    a_second_yard_of_jo(&second);
    second.answer("UserAsks", &asks_three());
    second.answer("Bead", &bead_three());
    let file = dir.path().join("footplate/settings.json");
    Settings::default()
        .with_yard(None, listed("second home", &second, &file), Some(&file))
        .unwrap()
        .write(&file)
        .unwrap();
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    let picks = |cx: &mut VisualTestContext, pick: &str, n: u64| {
        cx.run_until_parked();
        cx.simulate_keystrokes(pick);
        assert_eq!(chosen_of(&view, cx, "bead-a", 3), n);
        assert_eq!(typed(&view, cx), "");
    };
    // The second yard is left in its Decide.
    to_second(&view, cx);
    to_decisions(&view, cx);
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    assert_eq!(current_ask_of(&view, cx), 3);
    picks(cx, "1", 1);

    // From the first yard's Answered Today.
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "this machine's yard", |cx| {
        view.read_with(cx, |v, _| v.which_yard_short()) == "this machine"
    });
    to_decisions(&view, cx);
    wait(cx, "the answer", |cx| drawn(cx, "decide answered"));
    click_on(cx, "decide answered");
    assert!(view.read_with(cx, |v, _| v.decide_history_list()));
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the second yard's card", |cx| {
        has_bead(&view, cx, "bead-a")
    });
    assert!(view.read_with(cx, |v, _| !v.decide_history_list()));
    picks(cx, "2", 2);

    // From an invite half written there.
    cx.simulate_keystrokes("secondary-1");
    to_people(&view, cx);
    click_on(cx, "row teammates");
    cx.run_until_parked();
    cx.simulate_keystrokes("n");
    wait(cx, "the form", |cx| drawn(cx, "teammates invite panel"));
    cx.simulate_input("eve");
    let name = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| v.invite_name.read(cx).value().to_string())
    };
    assert_eq!(name(cx), "eve");
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the second yard's teammates", |cx| {
        view.read_with(cx, |v, _| v.agents_shown() && v.invite.is_none())
    });
    click_on(cx, "rail decisions");
    wait(cx, "the second yard's card", |cx| {
        has_bead(&view, cx, "bead-a")
    });
    picks(cx, "1", 1);
    cx.simulate_keystrokes("secondary-1");
    to_people(&view, cx);
    click_on(cx, "row teammates");
    cx.run_until_parked();
    cx.simulate_keystrokes("n");
    wait(cx, "the form", |cx| drawn(cx, "teammates invite panel"));
    assert_eq!(name(cx), "");
}

/// A window that opens on Decide has its card's keys, as one that comes to it
/// from another place: a number picks, and is no word of a note.
#[gpui::test]
fn a_window_that_opens_on_decide_has_its_card_s_keys(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &asks_three());
    yard.answer("Bead", &bead_three());
    let file = dir.path().join("footplate/settings.json");
    Settings::default()
        .with_mode(Mode::Decisions)
        .write(&file)
        .unwrap();
    let (view, cx) = opened_at(env_on(&yard, &file), &file, cx);
    wait(cx, "the card", |cx| {
        open_row(&view, cx).is_some() && has_bead(&view, cx, "bead-a")
    });
    assert_eq!(current_ask_of(&view, cx), 3);
    assert!(window_has_keys(&view, cx));
    cx.simulate_keystrokes("2");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    assert_eq!(typed(&view, cx), "");
}

/// A yard that is away when it is chosen is typed to as soon as it answers:
/// the line has the keys then, though it was not drawn while the yard was
/// away.
// Names the socket: a yard started at its path once the window waits for it.
#[cfg(unix)]
#[gpui::test]
fn a_yard_chosen_while_it_is_away_is_typed_to_when_it_answers(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let near = Yard::start_at(&dir.path().join("yard.sock"));
    a_yard_of_jo(&near);
    let away = dir.path().join("second.sock");
    let file = dir.path().join("footplate/settings.json");
    Settings::default()
        .with_yard(
            None,
            settings::Yard::near("second home", away.to_str().unwrap()),
            Some(&file),
        )
        .unwrap()
        .write(&file)
        .unwrap();
    let env = Env {
        socket: dir.path().join("yard.sock"),
        ..Env::default()
    };
    let (view, cx) = watching_at(env, &file, cx);
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "that the yard is away", |cx| {
        view.read_with(cx, |v, _| v.model.is_none() && v.down.is_some())
    });
    assert!(!drawn(cx, "talk context yardmaster"));
    assert!(line_focused(&view, cx));
    let second = Yard::start_at(&away);
    a_second_yard_of_jo(&second);
    wait(cx, "the second home's yard", |cx| {
        texts(&view, cx) == ["From the second home."]
    });
    assert!(line_focused(&view, cx));
    cx.simulate_input("Hello");
    assert_eq!(typed(&view, cx), "Hello");
}

/// "Stop the yard?" hangs from the Yard view and goes with it: the settings,
/// the Pages and another mode show at their keys, and the yard runs on.
#[cfg(unix)]
#[gpui::test]
fn the_question_before_stopping_goes_with_the_yard_view(cx: &mut TestAppContext) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let (means, program, _) = stand_in_means(dir.path(), true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(true, false));
    standin::answers(&program, "down", 1, &standin::down_confirm());
    view.update(cx, |v, _| v.means = means);
    view.update(cx, |v, cx| v.refresh_switch(cx));
    wait(cx, "the running yard read", |cx| {
        settled(&view, cx) && view.read_with(cx, |v, _| v.switch_status.is_some())
    });
    let asked = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| v.stop_yard(cx));
        wait(cx, "the question", |cx| {
            settled(&view, cx) && drawn(cx, "stop question")
        });
    };
    let gone = |cx: &mut VisualTestContext| {
        assert!(!drawn(cx, "stop question"));
        view.read_with(cx, |v, _| {
            assert!(v.switch_question.is_none());
            assert!(!v.agents_shown());
        });
    };
    asked(cx);
    cx.simulate_keystrokes("secondary-,");
    gone(cx);
    assert!(drawn(cx, "settings pane"));
    asked(cx);
    cx.simulate_keystrokes("secondary-shift-p");
    gone(cx);
    assert!(view.read_with(cx, |v, _| v.pages_shown()));
    asked(cx);
    cx.simulate_keystrokes("secondary-]");
    gone(cx);
    assert_eq!(rail_mode(&view, cx), Mode::Decisions);
    let downs = (standin::calls(&program).iter())
        .filter(|call| call.starts_with("[down]"))
        .count();
    assert_eq!(downs, 3);
}

/// What the stand-in yardr says to Stop: a yard that runs, with agents to be
/// agreed to first.
#[cfg(unix)]
fn stop_asks(
    view: &Entity<Footplate>,
    dir: &std::path::Path,
    cx: &mut VisualTestContext,
) -> PathBuf {
    use crate::setup::standin;

    let (means, program, _) = stand_in_means(dir, true);
    standin::answers(&program, "doctor", 0, &standin::doctor_ready());
    standin::answers(&program, "status", 0, &standin::status(true, false));
    standin::answers(&program, "down", 1, &standin::down_confirm());
    view.update(cx, |v, _| v.means = means);
    view.update(cx, |v, cx| v.refresh_switch(cx));
    wait(cx, "the running yard read", |cx| {
        settled(view, cx) && view.read_with(cx, |v, _| v.switch_status.is_some())
    });
    program
}

/// A person who has gone on while yardr is asked about Stop is left where they
/// are, with the keys and the words they are typing: in another mode, in the
/// settings, in a field of the Yard view itself. The stop is let go of, and a
/// line under Stop says so the next time the view shows, and that time alone.
#[cfg(unix)]
#[gpui::test]
fn a_stop_that_is_left_before_its_question_leaves_the_person_where_they_are(
    cx: &mut TestAppContext,
) {
    use crate::setup::standin;

    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let program = stop_asks(&view, dir.path(), cx);
    let let_go = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        wait(cx, "yardr's answer", |cx| settled(view, cx));
        assert!(!drawn(cx, "stop question"));
        view.read_with(cx, |v, _| {
            assert!(v.switch_question.is_none() && v.stop_let_go.is_some());
        });
    };

    // To Crew, with words half typed in the line.
    view.update(cx, |v, cx| v.stop_yard(cx));
    view.update_in(cx, |v, window, cx| {
        v.set_mode(Mode::Chat, window, cx);
        window.focus(&v.line.focus_handle(cx), cx);
    });
    cx.simulate_input("Half a");
    let_go(&view, cx);
    assert!(!view.read_with(cx, |v, _| v.agents_shown()));
    assert!(line_focused(&view, cx));
    cx.simulate_input(" thought");
    assert_eq!(typed(&view, cx), "Half a thought");
    // The Yard view says it, and asks nothing: Stop is there to press.
    cx.simulate_keystrokes("secondary-shift-y");
    assert!(drawn(cx, "stop let go") && drawn(cx, "switch stop"));
    assert!(!drawn(cx, "stop question"));
    cx.simulate_keystrokes("secondary-shift-y");
    cx.simulate_keystrokes("secondary-shift-y");
    assert!(drawn(cx, "switch stop") && !drawn(cx, "stop let go"));

    // The settings over it, and the cheatsheet over the view, are elsewhere.
    view.update(cx, |v, cx| v.stop_yard(cx));
    view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
    let_go(&view, cx);
    assert!(settings_open(&view, cx));
    cx.simulate_keystrokes("secondary-shift-y");
    assert!(drawn(cx, "stop let go"));
    view.update(cx, |v, cx| v.stop_yard(cx));
    view.update(cx, |v, cx| v.toggle_keys(cx));
    let_go(&view, cx);
    assert!(drawn(cx, "stop let go"));
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.agents_shown() && !v.show_keys));

    // So is a field of the view that is being typed in.
    view.update(cx, |v, cx| {
        v.agents_entry = YardEntry::Connection;
        v.stop_yard(cx);
    });
    let field = view.read_with(cx, |v, cx| v.view.focus_handle(cx));
    view.update_in(cx, |_, window, cx| window.focus(&field, cx));
    let_go(&view, cx);
    assert!(cx.update(|window, _| field.is_focused(window)));

    // Pressed again with the person there, it asks at once, and the line has
    // gone.
    click_on(cx, "switch stop");
    wait(cx, "the question", |cx| {
        settled(&view, cx) && drawn(cx, "stop question")
    });
    assert!(window_has_keys(&view, cx) && !drawn(cx, "stop let go"));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "stop question"));
    let calls = standin::calls(&program);
    assert!(
        calls.iter().all(|call| !call.contains("--yes")),
        "{calls:?}"
    );
}

/// Stop asked for from the menu over a route's panel in the Yard view, or over
/// the shortcuts: the person is at Stop and went nowhere, so the question
/// comes. The panel waits under it, and the sheet, which would hide it, goes.
/// Who goes on typing in the panel is left at it.
#[cfg(unix)]
#[gpui::test]
fn a_stop_asks_over_what_was_open_when_it_was_asked_for(cx: &mut TestAppContext) {
    use super::menus_at::{a_yard_of_bands, on_the_page};

    let dir = tempfile::tempdir().unwrap();
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "routing", "agents new route", cx);
    stop_asks(&view, dir.path(), cx);
    click_on(cx, "agents new route");
    let condition = view.read_with(cx, |v, cx| {
        let draft = v.agents_route_editing.as_ref().unwrap();
        draft.links[0].when.focus_handle(cx)
    });
    view.update_in(cx, |_, window, cx| window.focus(&condition, cx));
    cx.simulate_input("Weekly");
    let stop = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            v.perform(commands::Id::StopYard, window, cx)
        });
    };
    let asked = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        wait(cx, "the question", |cx| {
            settled(view, cx) && drawn(cx, "stop question")
        });
        assert!(window_has_keys(view, cx) && !drawn(cx, "stop let go"));
        cx.simulate_keystrokes("escape");
        assert!(!drawn(cx, "stop question"));
    };
    stop(&view, cx);
    asked(&view, cx);
    assert!(drawn(cx, "agents edit save"));

    stop(&view, cx);
    view.update_in(cx, |_, window, cx| window.focus(&condition, cx));
    wait(cx, "yardr's answer", |cx| settled(&view, cx));
    assert!(!drawn(cx, "stop question") && drawn(cx, "stop let go"));
    cx.simulate_input("<target");
    view.read_with(cx, |v, cx| {
        let draft = v.agents_route_editing.as_ref().unwrap();
        assert!(draft.links[0].when.read(cx).value().contains("<target"));
    });
    assert!(cx.update(|window, _| condition.is_focused(window)));

    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "agents edit save"));
    view.update(cx, |v, cx| v.toggle_keys(cx));
    stop(&view, cx);
    asked(&view, cx);
    assert!(view.read_with(cx, |v, _| !v.show_keys && v.agents_shown()));
    view.update_in(cx, |v, window, cx| v.show_about(window, cx));
    stop(&view, cx);
    asked(&view, cx);
    assert!(view.read_with(cx, |v, _| v.about.is_none() && v.agents_shown()));
}

/// Another yard opened while yardr is asked about Stop: that yard is asked
/// nothing and told nothing, and the one that was to be stopped says it was
/// not when it shows again.
#[cfg(unix)]
#[gpui::test]
fn a_stop_that_is_left_for_another_yard_is_said_at_its_own(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    stop_asks(&view, dir.path(), cx);
    view.update(cx, |v, cx| v.stop_yard(cx));
    to_second(&view, cx);
    wait(cx, "yardr's answer", |cx| {
        view.read_with(cx, |v, _| v.stop_let_go.is_some())
    });
    // The Yard view stands on, at this yard's own Stop.
    assert!(window_has_keys(&view, cx));
    wait(cx, "the second yard's Stop", |cx| drawn(cx, "switch stop"));
    assert!(!drawn(cx, "stop question") && !drawn(cx, "stop let go"));
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "this machine's yard again", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    if !view.read_with(cx, |v, _| v.agents_shown()) {
        cx.simulate_keystrokes("secondary-shift-y");
    }
    wait(cx, "its Stop", |cx| drawn(cx, "switch stop"));
    assert!(drawn(cx, "stop let go") && !drawn(cx, "stop question"));
}

/// A comment half written on a page is there again after another yard, and
/// never on that yard's page of the same name. One the yard took meanwhile
/// does not come back as one not sent; one it refused does.
#[gpui::test]
fn a_comment_half_written_is_there_after_another_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    let image = fetch::sha256(&png());
    let page = page_bead(&"ab".repeat(32), &image, &"12".repeat(32), &[]);
    for yard in [&near, &second] {
        yard.blob(&image, &png());
        yard.answer("Pages", &page_rows());
        yard.answer_for("Bead", "bead", "pg-new", &page);
        yard.answer("AddNote", "{}");
    }
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    view.update(cx, |v, _| v.means.web = Rc::new(|| pages::Engine::None));
    let to_near = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("secondary-1");
        wait(cx, "this machine's yard", |cx| {
            texts(&view, cx) == ["Shall I land it?"]
        });
    };
    // The note box as the place opens on the page.
    let in_the_box = |cx: &mut VisualTestContext| {
        if !view.read_with(cx, |v, _| v.pages_shown()) {
            cx.simulate_keystrokes("secondary-shift-p");
        }
        wait(cx, "the page", |cx| drawn(cx, "page version 2"));
        view.read_with(cx, |v, cx| {
            let field = v.pages.comment.as_ref().expect("the note box stands");
            field.read(cx).value().to_string()
        })
    };
    let unsent = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.ask_remove_yard(settings::HERE, cx);
            let asked = v.yard_removing.take().expect("the question");
            asked.goes.contains("have not sent")
        })
    };
    // Of two yards on the list neither stays when it is removed.
    assert!(!unsent(cx));
    assert_eq!(in_the_box(cx), "");
    click_on(cx, "page comment box");
    cx.simulate_input("For the summary");
    assert!(unsent(cx));
    to_second(&view, cx);
    assert!(unsent(cx));
    assert_eq!(in_the_box(cx), "");
    to_near(cx);
    // Kept while another yard comes and goes.
    to_second(&view, cx);
    to_near(cx);
    assert_eq!(in_the_box(cx), "For the summary");

    // Sent, and the yard left before it answers.
    let away = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.send_comment(cx);
            v.show("second home", true, cx);
        });
    };
    away(cx);
    wait(cx, "the comment taken", |cx| {
        view.read_with(cx, |v, _| v.kept_page_drafts.is_empty())
    });
    assert_eq!(near.asked("AddNote").len(), 1);
    to_near(cx);
    assert!(!unsent(cx));
    assert_eq!(in_the_box(cx), "");

    // Refused, and told of where the yard is shown again.
    near.answer(
        "AddNote",
        r#"{"error": {"code": "error", "message": "the page is retired"}}"#,
    );
    click_on(cx, "page comment box");
    cx.simulate_input("For the notes");
    away(cx);
    wait(cx, "the refusal", |cx| {
        view.read_with(cx, |v, _| {
            let model = v.held[settings::HERE].model.as_ref().unwrap();
            model.notice.text.contains("the page is retired")
        })
    });
    to_near(cx);
    assert_eq!(in_the_box(cx), "For the notes");
    assert!(second.asked("AddNote").is_empty());
}

/// The slide a comment points at stays with its words over another yard, so
/// that it is not sent to the whole page.
#[gpui::test]
fn a_comment_s_slide_is_there_after_another_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    let image = fetch::sha256(&png());
    let page = page_bead(&"ab".repeat(32), &image, &"12".repeat(32), &[]);
    let mut page: Value = serde_json::from_str(&page).unwrap();
    page["result"]["notes"][1]["files"][0]["anchors"] =
        json!([{"id": "signup-a", "heading": "A"}, {"id": "signup-b", "heading": "B"}]);
    for yard in [&near, &second] {
        yard.blob(&image, &png());
        yard.answer("Pages", &page_rows());
        yard.answer_for("Bead", "bead", "pg-new", &page.to_string());
    }
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    view.update(cx, |v, _| v.means.web = Rc::new(|| pages::Engine::None));
    let slide = |cx: &mut VisualTestContext| {
        if !view.read_with(cx, |v, _| v.pages_shown()) {
            cx.simulate_keystrokes("secondary-shift-p");
        }
        wait(cx, "the slides", |cx| drawn(cx, "page comment on"));
        cx.run_until_parked();
        view.read_with(cx, |v, cx| v.comment_on_shown(cx))
    };
    assert_eq!(slide(cx).as_deref(), Some(""));
    click_on(cx, "page comment on");
    wait(cx, "the list", |cx| drawn(cx, "page on signup-b"));
    click_on(cx, "page on signup-b");
    cx.simulate_input("Ask for the name.");
    to_second(&view, cx);
    assert_eq!(slide(cx).as_deref(), Some(""));
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    assert_eq!(slide(cx).as_deref(), Some("signup-b"));
}

/// A stage file half edited in Build is there again after another yard,
/// whose Build of the same flow stands with no editor. What is saved goes to
/// the yard it was typed in, and one that moved meanwhile holds the save.
#[gpui::test]
fn a_stage_file_half_edited_is_there_after_another_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    for yard in [&near, &second] {
        yard.answer("Flows", &panel_flows());
        let line = panel_line(&numbered("the check", 12)).to_string();
        yard.answer_for("Line", "depot", "yardr", &line);
    }
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    unlock_as(&view, cx, true, true);
    to_build(&view, cx);
    let edit = |cx: &mut VisualTestContext, text: &str| {
        // The panel stands where the stage is still picked.
        if !drawn(cx, "build read stagefile edit") {
            click_on(cx, "build stage review");
        }
        wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
        click_on(cx, "build read stagefile edit");
        wait(cx, "the sheet", |cx| drawn(cx, "build sheet"));
        stage_type(&view, cx, text);
    };
    let near_again = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("secondary-1");
        wait(cx, "Build again", |cx| drawn(cx, "build stage new"));
    };
    let editor = "build stagefile review editor";
    edit(cx, "Check it well.\n");
    to_second(&view, cx);
    to_build(&view, cx);
    assert!(!drawn(cx, "build sheet"));
    assert_eq!(stage_typed(&view, cx), None);
    near_again(cx);
    wait(cx, "the sheet again", |cx| drawn(cx, "build sheet"));
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Check it well.\n"));
    // Another yard's editor stands beside it, each with its own.
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the second Build", |cx| drawn(cx, "build stage review"));
    edit(cx, "The second yard's.\n");
    near_again(cx);
    wait(cx, "the sheet again", |cx| drawn(cx, "build sheet"));
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Check it well.\n"));

    click_on(cx, &format!("{editor} save"));
    click_on(cx, &format!("{editor} confirm"));
    wait(cx, "the save", |cx| stage_typed(&view, cx).is_none());
    assert_eq!(near.asked("PutStageFile")[0]["text"], "Check it well.\n");
    assert!(second.asked("PutStageFile").is_empty());

    // The file is another when the person is back: the save is held.
    edit(cx, "Check it twice.\n");
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the second sheet", |cx| drawn(cx, "build sheet"));
    assert_eq!(
        stage_typed(&view, cx).as_deref(),
        Some("The second yard's.\n")
    );
    let line = panel_line("Written by another.\n").to_string();
    near.answer_for("Line", "depot", "yardr", &line);
    near_again(cx);
    wait(cx, "that it moved", |cx| {
        drawn(cx, &format!("{editor} moved"))
    });
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Check it twice.\n"));
    click_on(cx, &format!("{editor} save"));
    assert!(!drawn(cx, &format!("{editor} confirm")));
    assert_eq!(near.asked("PutStageFile").len(), 1);
}

/// A save that its yard answers once another is shown: one it took leaves no
/// editor to come back to, and one it refused leaves the text with the yard's
/// words.
#[gpui::test]
fn a_stage_file_saved_as_its_yard_is_left_does_not_come_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    near.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12)).to_string();
    near.answer_for("Line", "depot", "yardr", &line);
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    unlock_as(&view, cx, true, true);
    to_build(&view, cx);
    // What the yard answers a repository's save, once.
    let before = std::cell::Cell::new(None::<&str>);
    let save_and_leave = |flow: &str, stage: &str, cx: &mut VisualTestContext| {
        let at = Selected::Flow("yardr".into(), flow.into(), String::new());
        view.update_in(cx, |v, window, cx| v.select(at, window, cx));
        // A press on the stage that is picked would shut its panel.
        let picked = view.read_with(cx, |v, _| {
            let pick = v.build_pick.as_ref();
            pick.is_some_and(|pick| pick.flow == flow && pick.stage == stage)
        });
        if !picked {
            click_on(cx, &format!("build stage {stage}"));
        }
        wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
        click_on(cx, "build read stagefile edit");
        wait(cx, "the sheet", |cx| drawn(cx, "build sheet"));
        stage_type(&view, cx, "Check it well.\n");
        click_on(cx, &format!("build stagefile {stage} editor save"));
        if let Some(answer) = before.take() {
            near.answer_once_status("DepotFile", 200, answer);
        }
        view.update(cx, |v, cx| {
            v.confirm_stage_edit(cx);
            v.show("second home", true, cx);
            assert!(v.stage_edit.is_none());
        });
    };
    let near_again = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("secondary-1");
        wait(cx, "Build again", |cx| drawn(cx, "flow build"));
        cx.run_until_parked();
    };
    save_and_leave("default", "review", cx);
    wait(cx, "the save", |cx| {
        view.read_with(cx, |v, _| v.kept_edits.is_empty())
    });
    assert_eq!(near.asked("PutStageFile").len(), 1);
    near_again(cx);
    assert!(!drawn(cx, "build sheet"));
    let toast = |cx: &mut VisualTestContext| {
        let model = view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.clone());
        (model.fault, model.text)
    };
    let told = toast(cx);
    // No way back is named, since Build has no button for it here.
    let saved = "The stage file of review: Saved.";
    assert_eq!((told.0, told.1.as_str()), (false, saved));

    near.answer(
        "PutStageFile",
        r#"{"error": {"code": "error", "message": "the store is locked"}}"#,
    );
    save_and_leave("default", "new", cx);
    let said = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let kept = v.kept_edits.get(settings::HERE).or(v.stage_edit.as_ref());
            kept.and_then(|edit| edit.said.clone())
        })
    };
    wait(cx, "the refusal", |cx| said(cx).is_some());
    near_again(cx);
    wait(cx, "the sheet again", |cx| {
        drawn(cx, "build stagefile new editor said")
    });
    assert!(said(cx).unwrap().contains("the store is locked"));
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Check it well.\n"));
    let told = toast(cx);
    let refused = "The stage file of new was not saved: the store is locked";
    assert_eq!((told.0, told.1.as_str()), (true, refused));
    click_on(cx, "build stagefile new editor cancel");

    // A repository's file goes the same way: refused, the text is there with
    // why, and a bead beside another try.
    let path = ".yardr/flows/repo/new.md";
    near.repository("yardr", &"abcdef01".repeat(5), &[(path, "Build it.\n")]);
    before.replace(Some(
        r#"{"error": {"code": "error", "message": "origin took no push"}}"#,
    ));
    save_and_leave("repo", "new", cx);
    wait(cx, "the refusal of the repository", |cx| said(cx).is_some());
    near_again(cx);
    wait(cx, "the sheet once more", |cx| {
        drawn(cx, "build stagefile new editor bead")
    });
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Check it well.\n"));
    let refused = "The stage file of new was not saved: origin took no push";
    assert_eq!(toast(cx), (true, refused.to_string()));
    click_on(cx, "build stagefile new editor cancel");

    // One that got no answer is settled by the file, the yard away or not.
    before.replace(Some(
        r#"{"error": {"code": "no_answer", "message": "the yard did not answer"}}"#,
    ));
    save_and_leave("repo", "new", cx);
    wait(cx, "the lost answer", |cx| {
        view.read_with(cx, |v, _| {
            let kept = v.kept_edits.get(settings::HERE);
            kept.is_some_and(|edit| !edit.sending)
        })
    });
    assert!(said(cx).unwrap().starts_with("This may have been saved"));
    near_again(cx);
    click_on(cx, "build stagefile new editor cancel");

    // One that went leaves no editor, and the toast names its commit.
    save_and_leave("repo", "new", cx);
    wait(cx, "the commit", |cx| {
        view.read_with(cx, |v, _| v.kept_edits.is_empty())
    });
    near_again(cx);
    assert!(!drawn(cx, "build sheet"));
    let (fault, told) = toast(cx);
    assert!(
        !fault && told.starts_with("The stage file of new: Saved: commit "),
        "{told}"
    );
    assert!(second.asked("DepotFile").is_empty());
}

/// What became of a save is said where the person looks: in the editor or
/// under it where that is in view, and in the toast where it is not, since
/// they were at another yard or place before the answer came.
#[gpui::test]
fn a_save_answered_out_of_view_is_said_by_the_toast(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    near.answer("Flows", &stage_file_flows());
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    near.answer_for("Line", "depot", "yardr", &line);
    near.answer("Providers", &providers_answer(""));
    near.answer("Groups", &groups_answer());
    near.answer("Routes", &routes_answer());
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    unlock_as(&view, cx, true, true);
    let toast = |cx: &mut VisualTestContext| {
        let model = view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.clone());
        (model.fault, model.text)
    };
    // Types in the builders' prompt, saves it and goes as `leaves` does, back
    // or not, before the yard answers.
    let save = |text: &str,
                leaves: &dyn Fn(&mut Footplate, &mut Window, &mut Context<Footplate>),
                cx: &mut VisualTestContext| {
        wait(cx, "the reads", |cx| {
            groups_of(&view, cx).is_some() && routes_of(&view, cx).is_some()
        });
        if !view.read_with(cx, |v, _| v.agents_shown()) {
            click_on(cx, "agents tile");
        }
        // One that was left on its page is there again as that is.
        if view.read_with(cx, |v, _| v.agents_prompt.is_none()) {
            click_on(cx, "agents entry groups");
            view.update(cx, |v, cx| v.edit_group_prompt("builders", cx));
        }
        wait(cx, "the editor", |cx| {
            view.read_with(cx, |v, _| {
                (v.agents_prompt.as_ref()).is_some_and(|open| open.opened)
            })
        });
        stage_type(&view, cx, text);
        view.update_in(cx, |v, window, cx| {
            v.review_stage_edit(window, cx);
            v.confirm_stage_edit(cx);
            assert!(v.stage_edit.as_ref().unwrap().sending);
            leaves(v, window, cx);
        });
        wait(cx, "the answer", |cx| {
            view.read_with(cx, |v, _| !v.stage_edit.as_ref().is_some_and(|e| e.sending))
        });
        cx.run_until_parked();
    };
    let there_and_back = |v: &mut Footplate, _: &mut Window, cx: &mut Context<Footplate>| {
        v.show("second home", true, cx);
        v.show(settings::HERE, true, cx);
        assert!(v.stage_edit.as_ref().unwrap().sending && v.agents_prompt.is_none());
    };
    save("Build it well.\n", &there_and_back, cx);
    let told = toast(cx);
    assert!(
        !told.0 && told.1.starts_with("The prompt of group builders: Saved."),
        "{told:?}"
    );
    assert_eq!(stage_typed(&view, cx), None);
    // On its page the page says it, once and in its own words.
    save("Build it better.\n", &|_, _, _| {}, cx);
    let told = toast(cx);
    assert!(
        !told.0 && told.1.starts_with("builders: Saved."),
        "{told:?}"
    );

    near.answer(
        "PutPrompt",
        r#"{"error": {"code": "error", "message": "the store is locked"}}"#,
    );
    let refused = "The prompt of group builders was not saved: the store is locked";
    save("Build it best.\n", &there_and_back, cx);
    assert_eq!(toast(cx), (true, refused.to_string()));
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Build it best.\n"));
    // The page left alone hides the editor as well.
    save(
        "Build it so.\n",
        &|v, window, cx| v.toggle_agents(window, cx),
        cx,
    );
    assert_eq!(toast(cx), (true, refused.to_string()));
    // In view the editor says it, and no toast does: that of the last try has
    // gone with this one.
    save("Build it thus.\n", &|_, _, _| {}, cx);
    assert_eq!(toast(cx).1, "");
    let said = view.read_with(cx, |v, _| v.stage_edit.as_ref().unwrap().said.clone());
    assert!(said.unwrap().contains("the store is locked"));

    // A depot's own role file, whose save files a bead.
    let role = role_prompt_line("Build the thing.\n", "Mind the yard.\n", ROLE_COMMIT);
    near.answer_for("Line", "depot", "yardr", &role);
    near.answer("FileBead", &role_bead_filed());
    view.update_in(cx, |v, window, cx| {
        v.cancel_stage_edit(window, cx);
        v.show("second home", true, cx);
        v.show(settings::HERE, true, cx);
    });
    save("Build it well.\n", &there_and_back, cx);
    let filed =
        "The prompt of group builders: Filed yd-role in yardr: the new text applies once it lands.";
    assert_eq!(toast(cx), (false, filed.to_string()));
}

/// So is a stage file's, the yard's own or a repository's, where the
/// Yard view was opened over Build before the answer.
#[gpui::test]
fn a_stage_file_s_save_answered_out_of_view_is_said_by_the_toast(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12)).to_string();
    yard.answer_for("Line", "depot", "yardr", &line);
    let refused = r#"{"error": {"code": "error", "message": "the store is locked"}}"#;
    let commit = "abcdef01".repeat(5);
    let files = [(".yardr/flows/repo/new.md", "Build it.\n")];
    yard.repository("yardr", &commit, &files);
    yard.answer_for("DepotFile", "read_at", &commit, refused);
    let (view, cx) = opened_in_build(&yard, "default", 1280., 860., cx);
    unlock_as(&view, cx, true, true);
    let mut save = |flow: &str, stage: &str| {
        let flow = Selected::Flow("yardr".into(), flow.into(), String::new());
        view.update_in(cx, |v, window, cx| v.select(flow, window, cx));
        click_on(cx, &format!("build stage {stage}"));
        wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
        click_on(cx, "build read stagefile edit");
        wait(cx, "the sheet", |cx| drawn(cx, "build sheet"));
        stage_type(&view, cx, "Check it well.\n");
        click_on(cx, &format!("build stagefile {stage} editor save"));
        view.update_in(cx, |v, window, cx| {
            v.confirm_stage_edit(cx);
            v.toggle_agents(window, cx);
        });
        wait(cx, "the answer", |cx| {
            view.read_with(cx, |v, _| !v.stage_edit.as_ref().is_some_and(|e| e.sending))
        });
        cx.run_until_parked();
        let told = view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.clone());
        view.update_in(cx, |v, window, cx| v.toggle_agents(window, cx));
        (told.fault, told.text)
    };
    let saved = "The stage file of review: Saved.".to_string();
    assert_eq!(save("default", "review"), (false, saved));
    let (fault, said) = save("repo", "new");
    assert!(fault && said.starts_with("The stage file of new"), "{said}");
    assert!(said.contains("the store is locked"), "{said}");
    assert_eq!(yard.asked("PutStageFile").len(), 1);
}

/// The context drawer says what became of a save that was made in it while it
/// shows what was saved: on another tab or stage, or under a sheet, the toast
/// does.
#[gpui::test]
fn a_save_the_drawer_shows_no_more_is_said_by_the_toast(cx: &mut TestAppContext) {
    use super::super::context::ContextTab;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &stage_file_flows());
    let line = role_prompt_line("Build the thing.\n", "Mind the yard.\n", ROLE_COMMIT);
    yard.answer_for("Line", "depot", "yardr", &line);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    to_timetable(&view, cx);
    view.update_in(cx, |v, window, cx| v.select(Selected::Arrivals, window, cx));
    fn stand(v: &mut Footplate, stage: &str, tab: ContextTab, cx: &mut Context<Footplate>) {
        let [depot, flow] = ["yardr", "default"].map(String::from);
        v.open_context(depot, flow, String::new(), stage.into(), cx);
        v.context_tab(tab, cx);
    }
    let toast = |text: &str,
                 leaves: &dyn Fn(&mut Footplate, &mut Window, &mut Context<Footplate>),
                 cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.shut_sheets();
            stand(v, "new", ContextTab::Prompt, cx);
        });
        wait(cx, "the prompt", |cx| drawn(cx, "context prompt file"));
        if stage_typed(&view, cx).is_none() {
            click_on(cx, "context edit");
        }
        stage_type(&view, cx, text);
        view.update_in(cx, |v, window, cx| {
            v.review_stage_edit(window, cx);
            v.confirm_stage_edit(cx);
            assert!(v.stage_edit.as_ref().unwrap().sending);
            leaves(v, window, cx);
        });
        wait(cx, "the answer", |cx| {
            view.read_with(cx, |v, _| !v.stage_edit.as_ref().is_some_and(|e| e.sending))
        });
        cx.run_until_parked();
        let told = view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.clone());
        (told.fault, told.text)
    };
    let refused = r#"{"error": {"code": "error", "message": "the store is locked"}}"#;
    yard.answer("FileBead", refused);
    let said = "The prompt of group builders was not filed: the store is locked";
    let said = (true, said.to_string());
    let group = |v: &mut Footplate, _: &mut Window, cx: &mut Context<Footplate>| {
        v.context_tab(ContextTab::Group, cx)
    };
    assert_eq!(toast("One.\n", &group, cx), said);
    // In view the drawer says it, and what the last try came to is gone.
    let none = (false, String::new());
    assert_eq!(toast("Two.\n", &|_, _, _| {}, cx), none);
    let edit = view.read_with(cx, |v, _| v.stage_edit.as_ref().unwrap().said.clone());
    assert_eq!(edit.as_deref(), Some("not filed: the store is locked"));
    let review = |v: &mut Footplate, _: &mut Window, cx: &mut Context<Footplate>| {
        stand(v, "review", ContextTab::Prompt, cx)
    };
    assert_eq!(toast("Three.\n", &review, cx), said);
    let yard_view = |v: &mut Footplate, window: &mut Window, cx: &mut Context<Footplate>| {
        v.toggle_agents(window, cx)
    };
    assert_eq!(toast("Four.\n", &yard_view, cx), said);

    yard.answer("FileBead", &role_bead_filed());
    let filed =
        "The prompt of group builders: Filed yd-role in yardr: the new text applies once it lands.";
    assert_eq!(toast("Five.\n", &group, cx), (false, filed.to_string()));
}

/// `answer`'s flows, those of its first depot or of its line, given to `change`.
fn with_flows(mut answer: Value, change: impl FnOnce(&mut Vec<Value>)) -> String {
    let result = &mut answer["result"];
    let of = match result["depots"].is_array() {
        true => &mut result["depots"][0],
        false => result,
    };
    change(of["flows"].as_array_mut().unwrap());
    answer.to_string()
}

/// A half edited stage file whose flow is gone from the depot is still there:
/// over the flow that governs the same beads now, where it is saved if the file
/// is the one that was read, or over any flow of the depot where none does,
/// held as one that changed. So is a prompt no stage of the depot's reads any
/// more. Cancel leaves it, and the next Edit… opens.
#[gpui::test]
fn an_editor_whose_flow_is_gone_can_still_be_left(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    let board: Value = serde_json::from_str(&panel_flows()).unwrap();
    let line = |new: &str| {
        let mut line = panel_line(&numbered("the check", 12));
        let file = &mut line["result"]["flows"][0]["stages"][0]["stage_file"];
        file["text"] = new.into();
        file["digest"] = crate::fake::digest(new).into();
        line
    };
    // The depot with the second flow as `name` of `kind`, whose stage is
    // worked by a group of its own, or without it.
    let serve = |flow: Option<(&str, &str)>, new: &str| {
        let change = |flows: &mut Vec<Value>| match flow {
            Some((name, kind)) => {
                flows[1]["name"] = name.into();
                flows[1]["type"] = kind.into();
                flows[1]["source"] = "store".into();
                if flows[1]["stages"][0]["route"].is_object() {
                    flows[1]["stages"][0]["route"]["chain"][0]["name"] = "painters".into();
                }
            }
            None => flows.truncate(1),
        };
        near.answer("Flows", &with_flows(board.clone(), change));
        near.answer_for("Line", "depot", "yardr", &with_flows(line(new), change));
    };
    let read = "Build it.\n";
    serve(Some(("yardr.repo", "")), read);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    unlock_as(&view, cx, true, true);
    to_build(&view, cx);
    let open = |flow: &str, kind: &str, cx: &mut VisualTestContext| {
        let flow = Selected::Flow("yardr".into(), flow.into(), kind.into());
        view.update_in(cx, |v, window, cx| v.select(flow, window, cx));
        cx.run_until_parked();
        // In Build as another flow of the depot is opened, it is there still.
        if drawn(cx, "edit line") {
            click_on(cx, "edit line");
        }
    };
    let mut seq = 20;
    let mut lose = |was: (&str, &str), part: &str, new: &str, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| v.change(cx, |_| vec![model::Effect::Flows]));
        wait(cx, "the flow", |cx| {
            view.read_with(cx, |v, _| {
                let model = v.model.as_ref().unwrap();
                model.depot("yardr").is_some_and(|d| d.flows.len() == 2)
            })
        });
        open(was.0, was.1, cx);
        view.update(cx, |v, cx| v.build_read_again("yardr", cx));
        wait(cx, "the flow's line", |cx| {
            view.read_with(cx, |v, _| {
                let line = v.model.as_ref().unwrap().line_now("yardr");
                line.is_some_and(|line| line.flows.iter().any(|flow| flow.name == was.0))
            })
        });
        view.update(cx, |v, _| v.build_pick = None);
        click_on(cx, "build stage new");
        let edit = format!("build read {part} edit");
        wait(cx, "the panel", |cx| drawn(cx, &edit));
        click_on(cx, &edit);
        wait(cx, "the editor", |cx| stage_typed(&view, cx).is_some());
        stage_type(&view, cx, "Build it well.\n");
        serve(None, new);
        seq += 1;
        near.emit(
            &json!({"seq": seq, "kind": "flow_pointer_cleared", "actor": "yardmaster",
                "at": "2026-12-22T09:31:00Z", "data": {"depot": "yardr"}})
            .to_string(),
        );
        wait_reread(cx, "the flow gone", |cx| {
            view.read_with(cx, |v, _| {
                let model = v.model.as_ref().unwrap();
                model.depot("yardr").is_some_and(|d| d.flows.len() == 1)
            })
        });
        to_second(&view, cx);
        cx.simulate_keystrokes("secondary-1");
        wait(cx, "this machine's yard again", |cx| {
            view.read_with(cx, |v, _| v.model.is_some() && v.yard == settings::HERE)
        });
        open("default", "", cx);
        wait(cx, "the editor again", |cx| {
            view.read_with(cx, |v, _| v.stands(&[layer::Layer::BuildEditor]))
        });
        assert_eq!(stage_typed(&view, cx).as_deref(), Some("Build it well.\n"));
    };
    let next_opens = |cx: &mut VisualTestContext| {
        click_on(cx, "build stage review");
        wait(cx, "the other stage", |cx| {
            view.read_with(cx, |v, _| {
                let picked = v.build_pick.as_ref();
                picked.is_some_and(|pick| pick.stage == "review")
            })
        });
        click_on(cx, "build read stagefile edit");
        view.read_with(cx, |v, _| {
            let at = v.stage_edit.as_ref().unwrap().at.stage().unwrap();
            assert_eq!((at.flow.as_str(), at.stage.as_str()), ("default", "review"));
        });
        click_on(cx, "build stagefile review editor cancel");
        wait(cx, "no editor", |cx| stage_typed(&view, cx).is_none());
    };
    let editor = "build stagefile new editor";
    let moved = format!("{editor} moved");

    // The depot's own flow is another one now, whose file reads the same.
    lose(("yardr.repo", ""), "stagefile", read, cx);
    assert!(drawn(cx, "build sheet") && !drawn(cx, &moved));
    click_on(cx, &format!("{editor} save"));
    click_on(cx, &format!("{editor} confirm"));
    wait(cx, "the save", |cx| stage_typed(&view, cx).is_none());
    let put = near.asked("PutStageFile").pop().unwrap();
    assert_eq!(
        (put["flow"].as_str(), put["stage"].as_str()),
        (Some("default"), Some("new"))
    );
    // The panel that was picked is the lost flow's: the toast says it.
    cx.run_until_parked();
    assert_eq!(notice(&view, cx), "The stage file of new: Saved.");

    // And one whose file reads otherwise.
    serve(Some(("yardr.repo", "")), read);
    lose(("yardr.repo", ""), "stagefile", "Another's.\n", cx);
    wait(cx, "that it moved", |cx| drawn(cx, &moved));
    click_on(cx, &format!("{editor} cancel"));
    wait(cx, "no editor", |cx| stage_typed(&view, cx).is_none());
    next_opens(cx);

    // No flow of the depot governs its beads any more, or has its prompt.
    for (part, editor) in [
        ("stagefile", "build stagefile new editor"),
        ("prompt", "build prompt editor"),
    ] {
        serve(Some(("yardr.chore", "chore")), read);
        lose(("yardr.chore", "chore"), part, read, cx);
        wait(cx, "that it moved", |cx| {
            drawn(cx, &format!("{editor} moved"))
        });
        view.read_with(cx, |v, _| {
            let at = &v.stage_edit.as_ref().unwrap().at;
            assert!(at.stage().is_none_or(|at| at.flow == "yardr.chore"));
        });
        click_on(cx, &format!("{editor} save"));
        assert_eq!(stage_step(&view, cx), Some(stagefile::StageStep::Edit));
        click_on(cx, &format!("{editor} cancel"));
        wait(cx, "no editor", |cx| stage_typed(&view, cx).is_none());
        next_opens(cx);
    }
    assert_eq!(near.asked("PutStageFile").len(), 1);
}

/// So can one over the prompt of a crew member who is gone, and one over a
/// file of a depot that is: no conversation and no line of its own is left to
/// draw it in, and Build does. A member who is there has it in their drawer,
/// whichever depot is the first by then.
#[gpui::test]
fn an_editor_whose_member_or_depot_is_gone_can_still_be_left(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let serve = |names: &[&str]| {
        let mut board: Value = serde_json::from_str(&stage_file_flows()).unwrap();
        let depot = board["result"]["depots"][0].clone();
        let named = |name: &&str| {
            let mut depot = depot.clone();
            depot["name"] = (*name).into();
            depot
        };
        board["result"]["depots"] = names.iter().map(named).collect();
        yard.answer("Flows", &board.to_string());
    };
    let line = |depot: &str, crew: bool| {
        let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
        let mut line: Value = serde_json::from_str(&line).unwrap();
        line["result"]["depot"] = depot.into();
        if !crew {
            line["result"]["crew"] = json!([]);
        }
        yard.answer_for("Line", "depot", depot, &line.to_string());
    };
    for depot in ["api", "web", "yardr"] {
        line(depot, true);
    }
    serve(&["web", "yardr"]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    let read_board = |depots: usize, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| v.change(cx, |_| vec![model::Effect::Flows]));
        wait(cx, "the depots", |cx| {
            view.read_with(cx, |v, _| {
                v.model.as_ref().unwrap().depots().len() == depots
            })
        });
    };
    let held = |editor: &str, cx: &mut VisualTestContext| {
        wait(cx, "the editor, held", |cx| {
            drawn(cx, &format!("{editor} moved"))
        });
        click_on(cx, &format!("{editor} save"));
        assert_eq!(stage_step(&view, cx), Some(stagefile::StageStep::Edit));
        click_on(cx, &format!("{editor} cancel"));
        wait(cx, "no editor", |cx| stage_typed(&view, cx).is_none());
    };

    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Conversation("yardmaster".into()), window, cx)
    });
    wait(cx, "the conversation", |cx| {
        drawn(cx, "talk context yardmaster")
    });
    click_on(cx, "talk context yardmaster");
    wait(cx, "the role", |cx| drawn(cx, "context role file"));
    click_on(cx, "context edit");
    stage_type(&view, cx, "Mind the yard, well.\n");
    click_on(cx, "context close");
    serve(&["api", "web", "yardr"]);
    read_board(3, cx);
    click_on(cx, "talk context yardmaster");
    wait(cx, "the same editor", |cx| drawn(cx, "context role editor"));

    line("web", false);
    to_build(&view, cx);
    let build = |depot: &str, cx: &mut VisualTestContext| {
        let flow = Selected::Flow(depot.into(), "default".into(), String::new());
        view.update_in(cx, |v, window, cx| v.select(flow, window, cx));
    };
    build("web", cx);
    held("build prompt editor", cx);

    click_on(cx, "build stage new");
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
    click_on(cx, "build read stagefile edit");
    stage_type(&view, cx, "Build it well.\n");
    serve(&["yardr"]);
    read_board(1, cx);
    build("yardr", cx);
    held("build stagefile new editor", cx);
    click_on(cx, "build stage new");
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
    click_on(cx, "build read stagefile edit");
    view.read_with(cx, |v, _| {
        assert_eq!(v.stage_edit.as_ref().unwrap().at.depot(), "yardr");
    });
}

/// What is with its yard when that is left is with it still when the person is
/// back before it answered: neither a save nor a comment goes a second time.
#[gpui::test]
fn nothing_on_its_way_goes_twice_as_its_yard_is_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    near.answer("Flows", &panel_flows());
    let line = panel_line(&numbered("the check", 12)).to_string();
    near.answer_for("Line", "depot", "yardr", &line);
    let image = fetch::sha256(&png());
    let page = page_bead(&"ab".repeat(32), &image, &"12".repeat(32), &[]);
    near.blob(&image, &png());
    near.answer("Pages", &page_rows());
    near.answer_for("Bead", "bead", "pg-new", &page);
    near.answer("AddNote", "{}");
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    view.update(cx, |v, _| v.means.web = Rc::new(|| pages::Engine::None));
    unlock_as(&view, cx, true, true);
    let there_and_back = |v: &mut Footplate, cx: &mut Context<Footplate>| {
        v.show("second home", true, cx);
        assert!(!v.pages.sending);
        v.show(settings::HERE, true, cx);
    };

    to_build(&view, cx);
    click_on(cx, "build stage review");
    wait(cx, "the panel", |cx| drawn(cx, "build read stagefile edit"));
    click_on(cx, "build read stagefile edit");
    wait(cx, "the sheet", |cx| drawn(cx, "build sheet"));
    stage_type(&view, cx, "Check it well.\n");
    click_on(cx, "build stagefile review editor save");
    view.update(cx, |v, cx| {
        v.confirm_stage_edit(cx);
        there_and_back(v, cx);
        assert!(v.stage_edit.as_ref().unwrap().sending);
        v.confirm_stage_edit(cx);
    });
    wait(cx, "the save", |cx| stage_typed(&view, cx).is_none());
    cx.run_until_parked();
    assert_eq!(near.asked("PutStageFile").len(), 1);
    // Build is in view again, and says it under the file.
    assert!(drawn(cx, "build stagefile review saved"));
    assert_eq!(notice(&view, cx), "");

    cx.simulate_keystrokes("secondary-shift-p");
    wait(cx, "the page", |cx| drawn(cx, "page version 2"));
    click_on(cx, "page comment box");
    cx.simulate_input("For the summary");
    view.update(cx, |v, cx| {
        v.send_comment(cx);
        there_and_back(v, cx);
        assert!(v.pages.sending);
    });
    wait(cx, "the answer", |cx| {
        view.read_with(cx, |v, _| !v.pages.sending)
    });
    assert_eq!(near.asked("AddNote").len(), 1);
    assert!(view.read_with(cx, |v, cx| v.page_drafts(cx).is_empty()));
}

/// A group's prompt half edited in the Yard view is there again at its Edit
/// Prompt… after another yard, with all it had asked of where the prompt is
/// used; it keeps its place under the yard's new name, and goes with a yard
/// that is taken off the list.
#[gpui::test]
fn a_prompt_half_edited_is_there_after_another_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    let mut flows: Value = serde_json::from_str(&stage_file_flows()).unwrap();
    let depots = flows["result"]["depots"].as_array_mut().unwrap();
    let mut tools = depots[0].clone();
    tools["name"] = json!("tools");
    depots.push(tools);
    near.answer("Flows", &flows.to_string());
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    near.answer_for("Line", "depot", "yardr", &line);
    near.answer_for("Line", "depot", "tools", &line);
    near.answer("Providers", &providers_answer(""));
    near.answer("Groups", &groups_answer());
    near.answer("Routes", &routes_answer());
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    let to_editor = |cx: &mut VisualTestContext| {
        wait(cx, "the reads", |cx| {
            groups_of(&view, cx).is_some() && routes_of(&view, cx).is_some()
        });
        click_on(cx, "agents tile");
        click_on(cx, "agents entry groups");
        view.update(cx, |v, cx| v.edit_group_prompt("builders", cx));
        wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
    };
    // Left before the other depot's line was read for it.
    wait(cx, "the depots", |cx| {
        view.read_with(cx, |v, _| !v.model.as_ref().unwrap().depots().is_empty())
    });
    view.update(cx, |v, cx| v.change(cx, |model| model.open_assist("yardr")));
    wait(cx, "the line", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().line_now("yardr").is_some()
        })
    });
    let owner = model::PromptOwner::Group("builders".into());
    view.update_in(cx, |v, window, cx| {
        let line = v.model.as_ref().unwrap().line_now("yardr").unwrap();
        let prompt = model::line_prompt_of(line, &owner).cloned().unwrap();
        v.edit_prompt("yardr", &owner, &prompt, window, cx);
        let field = v.stage_edit.as_ref().unwrap().field.clone();
        field.update(cx, |field, cx| {
            field.set_value("Build it well.\n", window, cx)
        });
        v.show("second home", true, cx);
        assert!(v.stage_edit.is_none());
    });
    wait(cx, "where the prompt is used", |cx| {
        view.read_with(cx, |v, _| {
            let reach = v.kept_edits[settings::HERE].reach.as_ref().unwrap();
            let read = |at: &(String, stagefile::DepotRead)| {
                at.0 == "tools" && matches!(at.1, stagefile::DepotRead::Read(_))
            };
            reach.reads.iter().all(read) && reach.reads.len() == 1
        })
    });

    // Its yard has another name when it is back.
    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    click_on(cx, "yard menu this machine");
    click_on(cx, "yard rename this machine");
    view.update_in(cx, |v, window, cx| {
        v.yard_name
            .update(cx, |input, cx| input.set_value("shop", window, cx))
    });
    click_on(cx, "yard rename save");
    cx.simulate_keystrokes("escape secondary-1");
    wait(cx, "the yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    to_editor(cx);
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Build it well.\n"));

    // The question before it goes says so, wherever the yard is.
    let asked = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.ask_remove_yard("shop", cx);
            let asked = v.yard_removing.take().expect("the question");
            assert!(asked.goes.contains("have not sent"), "{}", asked.goes);
        });
    };
    asked(cx);
    to_second(&view, cx);
    asked(cx);
    view.update(cx, |v, cx| {
        assert!(v.kept_edits.contains_key("shop"));
        v.remove_yard("shop", cx);
        assert!(v.kept_edits.is_empty());
    });
}

/// Edit Prompt… on a half edited role file that was kept is that same editor,
/// though its depot has had a landing since: nothing asks for it to be
/// finished first, and its bead names the commit its text was typed over.
#[gpui::test]
fn a_role_file_half_edited_is_the_same_after_a_landing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    near.answer("Flows", &stage_file_flows());
    let line = |commit: &str| role_prompt_line("Build the thing.\n", "Mind the yard.\n", commit);
    near.answer_for("Line", "depot", "yardr", &line(ROLE_COMMIT));
    near.answer("Providers", &providers_answer(""));
    near.answer("Groups", &groups_answer());
    near.answer("Routes", &routes_answer());
    near.answer("FileBead", &role_bead_filed());
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    let edit = |cx: &mut VisualTestContext| {
        wait(cx, "the reads", |cx| {
            groups_of(&view, cx).is_some() && routes_of(&view, cx).is_some()
        });
        // The view stands on over a switch of yards.
        if !drawn(cx, "agents entry groups") {
            click_on(cx, "agents tile");
        }
        click_on(cx, "agents entry groups");
        view.update(cx, |v, cx| v.edit_group_prompt("builders", cx));
        wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
    };
    edit(cx);
    stage_type(&view, cx, "Build it well.\n");
    to_second(&view, cx);
    let landed = "0".repeat(40);
    near.answer_for("Line", "depot", "yardr", &line(&landed));
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "this machine's yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    edit(cx);
    assert_eq!(notice(&view, cx), "");
    assert_eq!(stage_typed(&view, cx).as_deref(), Some("Build it well.\n"));
    cx.update(|window, cx| {
        let edit = view.read(cx).stage_edit.as_ref().unwrap();
        assert!(edit.field.focus_handle(cx).is_focused(window));
    });
    click_on(cx, "agents prompt editor save");
    click_on(cx, "agents prompt editor confirm");
    wait(cx, "the bead", |_| near.asked("FileBead").len() == 1);
    let body = near.asked("FileBead")[0]["body"].to_string();
    assert!(
        body.contains(&ROLE_COMMIT[..7]) && !body.contains(&landed[..7]),
        "{body}"
    );
}

/// Whether the window itself has the keys, and no field or line of it.
pub(super) fn window_has_keys(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|window, cx| view.read(cx).focus.is_focused(window))
}

/// Shows the second yard at its key, once it is read, in the place that is
/// open.
fn to_second(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the second home's yard", |cx| {
        view.read_with(cx, |v, _| v.yard == "second home" && v.model.is_some())
    });
    cx.run_until_parked();
}

/// Has the window reach the local operator's yardr at `program`.
#[cfg(unix)]
fn with_yardr(view: &Entity<Footplate>, program: &std::path::Path, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.to_path_buf());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
}

/// Opens Build on yardr's default flow, once its line is drawn.
fn to_build(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    to_timetable(view, cx);
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), String::new());
        v.select(flow, window, cx)
    });
    wait(cx, "the flow", |cx| drawn(cx, "flow strip default"));
    click_on(cx, "edit line");
    wait(cx, "the line", |cx| drawn(cx, "build stage new"));
}

/// The window on the yard at `yard.sock` in `dir`, which is tried again after
/// a breath where it went away.
#[cfg(unix)]
pub(super) fn watched<'a>(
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
pub(super) fn lost_and_found(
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
