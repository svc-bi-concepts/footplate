//! Window tests of a yard that is opened anew, since its session ran out or its
//! device was paired again: what was begun on its cards stands with the words
//! that were typed for it, and no Return sends another answer with them.

use super::*;

use super::declines::{
    a_command_and_questions, asks_why, begins, focus_the_line, passes, to_card, unlock_stands,
};
use crate::fake::{KRATOS_EMAIL, KRATOS_PASSWORD, Router, SESSION};

/// What was typed on the card before its yard was opened anew.
const SAID: &str = "not mine to take";

/// The window on the first question of bead-a in the hosted yard `south`, with
/// the edge it is reached by, beside this machine's yard.
fn on_a_hosted_card<'a>(
    dir: &std::path::Path,
    (near, far): (&Yard, &Yard),
    cx: &'a mut TestAppContext,
) -> (Router, Entity<Footplate>, &'a mut VisualTestContext) {
    a_command_and_questions(far, near);
    let edge = Router::start(far, SESSION);
    let file = dir.join("footplate/settings.json");
    let (token, session) = ("yard-south.token", "yard-south.session");
    let mut south = settings::Yard::hosted("south", edge.address(), token, session);
    south.account = KRATOS_EMAIL.to_string();
    (Settings::default()
        .with_yard(None, south, Some(&file))
        .unwrap())
    .opening("south")
    .write(&file)
    .unwrap();
    yard::keep_token(&file.with_file_name(token), crate::fake::TOKEN).unwrap();
    yard::keep_session_token(&file.with_file_name(session), SESSION).unwrap();
    let env = env_on(near, &file);
    let (view, cx) = opened_at(env, &file, cx);
    wait(cx, "the hosted yard", |cx| is_read(&view, "south", cx));
    to_card(&view, "bead-a", cx);
    (edge, view, cx)
}

/// Whether the window shows the yard called `name`, and has read it.
fn is_read(view: &Entity<Footplate>, name: &str, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |v, _| {
        v.yard == name && v.down.is_none() && v.model.is_some()
    })
}

/// The edge lets the session in no more, which the window says.
fn signed_out(edge: &Router, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    edge.revoke(SESSION);
    wait(cx, "that the session is not signed in", |cx| {
        view.read_with(cx, |v, _| v.away == Away::SignedOut)
    });
    cx.run_until_parked();
}

/// The person signs in to the hosted yard again, and its card is read again.
fn signs_in_again(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.sign_in_again("south", window, cx));
    cx.run_until_parked();
    view.update_in(cx, |v, window, cx| {
        (v.password).update(cx, |field, cx| field.set_value(KRATOS_PASSWORD, window, cx));
        v.sign_in(window, cx);
    });
    wait(cx, "the yard again", |cx| is_read(view, "south", cx));
    wait(cx, "the card that was open", |cx| {
        view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            matches!(model.selected(), Some(Selected::Decision(bead)) if model.has_bead(bead))
        })
    });
    cx.run_until_parked();
}

/// Return declines the open card in the words that were typed for it, and
/// answers nothing.
fn return_declines(yard: &Yard, sent: usize, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    wait(cx, "the decline", |_| yard.asked("DeclineAsk").len() > sent);
    assert_eq!(yard.asked("DeclineAsk")[sent]["words"], json!(SAID));
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// The session runs out while a decline waits for its words: signed in to
/// again, the card asks for them still, and Return sends them as the decline
/// and never with the answer that the card recommends.
#[gpui::test]
fn a_decline_begun_is_one_still_once_the_yard_is_signed_in_to_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, far) = (Yard::start(), Yard::start_tcp());
    let (edge, view, cx) = on_a_hosted_card(dir.path(), (&near, &far), cx);
    begins(&view, SAID, cx);
    signed_out(&edge, &view, cx);
    signs_in_again(&view, cx);
    assert!(asks_why(&view, SAID, cx));
    return_declines(&far, 0, cx);
}

/// The same for a decline that was sent as the session had run out, which the
/// edge refused: its words are back in the line, and go as a decline.
#[gpui::test]
fn a_decline_the_edge_refused_is_one_still_once_signed_in_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, far) = (Yard::start(), Yard::start_tcp());
    let (edge, view, cx) = on_a_hosted_card(dir.path(), (&near, &far), cx);
    begins(&view, SAID, cx);
    edge.revoke(SESSION);
    focus_the_line(&view, cx);
    cx.simulate_keystrokes("enter");
    wait(cx, "the words back", |cx| typed(&view, cx) == SAID);
    signed_out(&edge, &view, cx);
    assert!(far.asked("DeclineAsk").is_empty());
    signs_in_again(&view, cx);
    assert!(asks_why(&view, SAID, cx));
    return_declines(&far, 0, cx);
}

/// The same where the window shows another yard as the person signs in, which
/// opens the hosted one.
#[gpui::test]
fn a_decline_begun_is_one_still_where_another_yard_showed_at_the_sign_in(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, far) = (Yard::start(), Yard::start_tcp());
    let (edge, view, cx) = on_a_hosted_card(dir.path(), (&near, &far), cx);
    begins(&view, SAID, cx);
    signed_out(&edge, &view, cx);
    view.update(cx, |v, cx| v.show(settings::HERE, true, cx));
    wait(cx, "this machine's yard", |cx| {
        is_read(&view, settings::HERE, cx)
    });
    signs_in_again(&view, cx);
    assert!(asks_why(&view, SAID, cx));
    return_declines(&far, 0, cx);
}

/// A pick made with words before the session ran out stands: Return sends that
/// option with them, and not the recommended one.
#[gpui::test]
fn a_pick_stands_once_the_yard_is_signed_in_to_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, far) = (Yard::start(), Yard::start_tcp());
    let (edge, view, cx) = on_a_hosted_card(dir.path(), (&near, &far), cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("2 i");
    cx.simulate_input(SAID);
    signed_out(&edge, &view, cx);
    signs_in_again(&view, cx);
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    assert_eq!(typed(&view, cx), SAID);
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !far.asked("AnswerAsk").is_empty());
    assert_eq!(
        far.asked("AnswerAsk"),
        [json!({"bead": "bead-a", "ask": 3, "option": 2, "words": SAID, "actor": "jo"})]
    );
}

/// A command whose decline was begun offers no approval once its yard is
/// opened anew, and the system's unlock that stood before runs nothing. Left
/// with Esc and approved anew, it runs.
#[gpui::test]
fn a_command_being_declined_is_not_approved_once_its_yard_is_opened_anew(cx: &mut TestAppContext) {
    for declines in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (near, far) = (Yard::start(), Yard::start_tcp());
        let (edge, view, cx) = on_a_hosted_card(dir.path(), (&near, &far), cx);
        to_card(&view, "bead-s", cx);
        let stood = unlock_stands(&view, cx);
        view.update(cx, |v, cx| v.approve(cx));
        assert!(view.read_with(cx, |v, _| v.approving.is_some()));
        if declines {
            begins(&view, SAID, cx);
        }
        signed_out(&edge, &view, cx);
        signs_in_again(&view, cx);
        passes(&stood, cx);
        assert!(far.asked("ApproveAsk").is_empty(), "declines: {declines}");
        assert_eq!(asks_why(&view, SAID, cx), declines);
        assert_eq!(view.read_with(cx, |v, _| v.declines("bead-s", 7)), declines);
        if declines {
            assert!(drawn(cx, "send decline bead-s 7"));
            view.update(cx, |v, cx| v.approve(cx));
            assert!(view.read_with(cx, |v, _| v.approving.is_none()));
            focus_the_line(&view, cx);
            cx.simulate_keystrokes("escape");
        }
        let stands = unlock_stands(&view, cx);
        view.update(cx, |v, cx| v.approve(cx));
        passes(&stands, cx);
        wait(cx, "the approval", |_| !far.asked("ApproveAsk").is_empty());
        assert!(far.asked("DeclineAsk").is_empty());
    }
}

/// The window on the first question of bead-a in this machine's yard, which is
/// followed with a second one.
fn on_a_near_card<'a>(
    dir: &std::path::Path,
    (near, second): (&Yard, &Yard),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_command_and_questions(near, second);
    let (view, cx) = opened_on_two_yards(dir, (near, second), &Told::new(), false, cx);
    to_card(&view, "bead-a", cx);
    (view, cx)
}

/// Opens this machine's yard anew, as pairing it again does.
fn opens_anew(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| v.reopen_anew(Some(settings::HERE), cx));
}

/// The yard is left for another before it was read anew, and opened anew once
/// more meanwhile: what was begun waits with its words for the read that comes.
#[gpui::test]
fn a_decline_begun_waits_for_a_yard_that_is_opened_anew_twice(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = on_a_near_card(dir.path(), (&near, &second), cx);
    begins(&view, SAID, cx);
    opens_anew(&view, cx);
    view.update(cx, |v, cx| {
        assert!(v.model.is_none(), "not read yet");
        v.set(v.settings.clone().opening("second home"), cx);
        v.reopen(cx);
        assert_eq!(v.yard, "second home");
        v.reopen_anew(Some(settings::HERE), cx);
    });
    wait(cx, "it read, and not shown", |cx| {
        view.read_with(cx, |v, _| {
            v.held
                .get(settings::HERE)
                .is_some_and(|h| h.model.is_some())
        })
    });
    view.update(cx, |v, cx| {
        assert!(v.kept_picks.is_empty());
        v.show(settings::HERE, true, cx);
    });
    to_card(&view, "bead-a", cx);
    assert!(asks_why(&view, SAID, cx));
    return_declines(&near, 0, cx);
}

/// What was begun last is what stands: a decline that was left for a pick since
/// the yard was opened anew comes back with no later opening.
#[gpui::test]
fn what_was_begun_last_stands_in_a_yard_that_is_opened_anew_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = on_a_near_card(dir.path(), (&near, &second), cx);
    begins(&view, SAID, cx);
    for picked in [2, 3] {
        opens_anew(&view, cx);
        wait(cx, "the yard again", |cx| {
            is_read(&view, settings::HERE, cx)
        });
        to_card(&view, "bead-a", cx);
        view.update(cx, |v, cx| v.pick(picked, cx));
        cx.run_until_parked();
    }
    opens_anew(&view, cx);
    wait(cx, "the yard again", |cx| {
        is_read(&view, settings::HERE, cx)
    });
    to_card(&view, "bead-a", cx);
    assert_eq!(typed(&view, cx), SAID);
    assert!(view.read_with(cx, |v, _| v.declining().is_none()));
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 3);
}

/// It goes with the yard under another name that is given to it before it was
/// read anew.
#[gpui::test]
fn a_decline_begun_goes_with_a_yard_renamed_before_it_was_read_anew(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = on_a_near_card(dir.path(), (&near, &second), cx);
    begins(&view, SAID, cx);
    opens_anew(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.adding = Some(Adding::Rename(settings::HERE.into()));
        (v.yard_name).update(cx, |field, cx| field.set_value("workshop", window, cx));
        v.rename_yard(cx);
        assert_eq!(v.yard_said, None);
    });
    wait(cx, "the yard again", |cx| is_read(&view, "workshop", cx));
    to_card(&view, "bead-a", cx);
    assert!(asks_why(&view, SAID, cx));
}

/// A yard that is removed takes what was begun in it along: one that is added
/// under its name later has neither the words nor the decline, whether the
/// removed one was shown, was held, or was not read since it was opened anew.
#[gpui::test]
fn a_yard_added_under_the_name_of_a_removed_one_has_nothing_begun(cx: &mut TestAppContext) {
    for (shown, read) in [(true, true), (false, true), (true, false)] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        let (view, cx) = on_a_near_card(dir.path(), (&near, &second), cx);
        begins(&view, SAID, cx);
        if !read {
            opens_anew(&view, cx);
        }
        view.update(cx, |v, cx| {
            if !shown {
                v.show("second home", true, cx);
            }
            let listed = v.settings.yard(settings::HERE).cloned().unwrap();
            v.remove_yard(settings::HERE, cx);
            assert_eq!(v.yard, "second home");
            assert!(v.kept_picks.is_empty() && v.kept_words.is_empty());
            let settings = v
                .settings
                .clone()
                .with_yard(None, listed, v.kept.as_deref());
            v.set(settings.unwrap().opening(settings::HERE), cx);
            v.reopen(cx);
        });
        wait(cx, "the yard of that name", |cx| {
            is_read(&view, settings::HERE, cx)
        });
        to_card(&view, "bead-a", cx);
        assert_eq!(typed(&view, cx), "", "shown: {shown}, read: {read}");
        assert!(view.read_with(cx, |v, _| v.declining().is_none()));
    }
}

/// A question that was put aside is picked on with words, and its yard is
/// opened anew: the history that says so is read after the open questions, and
/// the pick is on the card by the time that is opened.
#[gpui::test]
fn a_pick_on_a_question_put_aside_stands_in_a_yard_opened_anew(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = on_a_near_card(dir.path(), (&near, &second), cx);
    let aside = json!({"state": "put aside", "return_at": "2099-10-10T18:00:00Z"});
    serves_open_asks(&near, &links_queue_after(3, aside.clone()));
    let mut bead: Value = serde_json::from_str(&bead_three()).unwrap();
    bead["result"]["asks"][0]["state"] = json!("put aside");
    near.answer("Bead", &bead.to_string());
    let on_its_card = |cx: &mut VisualTestContext| {
        wait(cx, "the history", |cx| {
            view.read_with(cx, |v, _| v.model.is_some()) && decided_in_queue(&view, cx, "bead-a", 3)
        });
        open_decided(&view, cx, "bead-a", 3);
        wait(cx, "its card", |cx| {
            decided_detail_of(&view, cx, "bead-a", 3).answerable
        });
    };
    view.update(cx, |v, cx| {
        v.run(
            vec![crate::model::Effect::Asks(crate::model::Width::Whole)],
            cx,
        )
    });
    on_its_card(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("2 i");
    cx.simulate_input(SAID);
    opens_anew(&view, cx);
    on_its_card(cx);
    assert_eq!(typed(&view, cx), SAID);
    assert_eq!(decided_detail_of(&view, cx, "bead-a", 3).chosen, 2);
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !near.asked("AnswerAsk").is_empty());
    assert_eq!(near.asked("AnswerAsk")[0]["option"], json!(2));
}

/// The question that words are typed on is answered on the phone while the
/// session is out. Signed in to again, the yard says who is signed in, and then
/// where the words are.
#[gpui::test]
fn words_on_a_question_answered_before_the_yard_was_opened_anew_are_told_of(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let (near, far) = (Yard::start(), Yard::start_tcp());
    let (edge, view, cx) = on_a_hosted_card(dir.path(), (&near, &far), cx);
    begins(&view, SAID, cx);
    signed_out(&edge, &view, cx);
    let answered = json!({"state": "answered", "option": 2, "option_label": "After Friday"});
    far.answer("UserAsks", &links_queue_after(3, answered));
    signs_in_again(&view, cx);
    let first = notice(&view, cx);
    assert!(first.starts_with("Signed in"), "{first}");
    view.update(cx, |v, cx| v.notice(String::new(), cx));
    cx.run_until_parked();
    assert_eq!(notice(&view, cx), super::super::asks::WORDS_KEPT);
    click_on(cx, "toast show");
    wait(cx, "its card", |cx| {
        open_row(&view, cx) == Some(Selected::Decided("bead-a".into(), 3))
    });
    assert_eq!(typed(&view, cx), SAID);
}

/// The yard is opened anew as Put Aside goes: the words that were on the card
/// are with the question when the yard has put it aside, and that is no news.
#[gpui::test]
fn put_aside_keeps_the_words_as_its_yard_is_opened_anew(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = on_a_near_card(dir.path(), (&near, &second), cx);
    view.update_in(cx, |v, window, cx| {
        v.set_line_in_window(SAID.to_string(), Some(window), cx)
    });
    let aside = json!({"state": "put aside", "return_at": "2099-10-10T18:00:00Z"});
    near.answer("UserAsks", &links_queue_after(3, aside));
    view.update(cx, |v, cx| {
        v.later_now(cx);
        v.reopen_anew(Some(settings::HERE), cx);
    });
    wait(cx, "the yard again", |cx| {
        is_read(&view, settings::HERE, cx)
    });
    wait(cx, "the words with the question", |cx| {
        let at = ("bead-a".to_string(), 3);
        view.read_with(cx, |v, _| v.ask_words.get(&at).is_some_and(|w| w == SAID))
    });
    assert_eq!(near.asked("DeferAsk").len(), 1);
    assert_ne!(notice(&view, cx), super::super::asks::WORDS_KEPT);
}

/// Sends what stands on the open card as the yard goes away, which leaves the
/// write with no answer, and the words back where they were typed.
fn goes_unanswered(view: &Entity<Footplate>, near: &Yard, ask: u64, cx: &mut VisualTestContext) {
    near.answer_nothing("AnswerAsk");
    near.answer_nothing("AddNote");
    view.update_in(cx, |v, window, cx| {
        v.decide(window, cx);
        v.down = Some("away".into());
    });
    wait(cx, "that nobody answered", |cx| {
        matches!(
            sending_of(view, cx, "bead-a", ask),
            Some(crate::model::Sending::Unsure { .. })
        )
    });
    cx.run_until_parked();
    assert_eq!(typed(view, cx), SAID);
}

/// An answer went with no word back, and its yard is opened anew before it was
/// read for that: what its queue says settles the answer still. Where it was
/// taken the words are gone, and nobody is told that they did not go. Where it
/// was not the card says so, and where the question was answered another way the
/// window says where the words are.
#[gpui::test]
fn an_answer_with_no_reply_is_settled_in_a_yard_that_is_opened_anew(cx: &mut TestAppContext) {
    let (kept, refused) = (
        super::super::asks::WORDS_KEPT,
        crate::model::ANSWER_NOT_TAKEN,
    );
    for (option, history) in [
        (Some(2), true),
        (Some(2), false),
        (None, true),
        (None, false),
        (Some(1), false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        let (view, cx) = on_a_near_card(dir.path(), (&near, &second), cx);
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        cx.simulate_keystrokes("2 i");
        cx.simulate_input(SAID);
        goes_unanswered(&view, &near, 3, cx);
        // A yard of before `UserOpenAsks` has the history in its state.
        let queue = match option {
            Some(option) => links_queue_after(3, json!({"state": "answered", "option": option})),
            None => asks_three(),
        };
        match history {
            true => near.answer("UserAsks", &queue),
            false => serves_open_asks(&near, &queue),
        }
        opens_anew(&view, cx);
        wait(cx, "the answer settled", |cx| {
            is_read(&view, settings::HERE, cx)
                && sending_of(&view, cx, "bead-a", 3).is_none()
                && decided_in_queue(&view, cx, "bead-a", 3) == option.is_some()
        });
        cx.run_until_parked();
        let at = ("bead-a".to_string(), 3);
        let with_it = view.read_with(cx, |v, _| v.ask_words.get(&at).cloned());
        let with_it = with_it.unwrap_or_default();
        let what = format!("{option:?}, history: {history}");
        match option {
            Some(2) => {
                assert_eq!(
                    (with_it.as_str(), notice(&view, cx).as_str()),
                    ("", ""),
                    "{what}"
                );
            }
            Some(_) => {
                assert_eq!((with_it.as_str(), notice(&view, cx).as_str()), (SAID, kept));
            }
            None => {
                to_card(&view, "bead-a", cx);
                assert_eq!(refused_of(&view, cx, "bead-a", 3), refused, "{what}");
                assert_eq!(typed(&view, cx), SAID);
                assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
            }
        }
        assert_eq!(near.asked("AnswerAsk").len(), 1);
    }
}

/// A note leaves its question open, so nothing but the bead says that it was
/// taken: the yard is opened anew, shown or not as it is read, and Return does
/// not send the note once more.
#[gpui::test]
fn a_note_with_no_reply_is_not_sent_twice_where_its_yard_is_opened_anew(cx: &mut TestAppContext) {
    for shown in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        let (view, cx) = on_a_near_card(dir.path(), (&near, &second), cx);
        view.update(cx, |v, cx| v.select_ask("bead-a".into(), 5, cx));
        view.update_in(cx, |v, window, cx| {
            v.set_line_in_window(SAID.to_string(), Some(window), cx)
        });
        goes_unanswered(&view, &near, 5, cx);
        near.answer("Bead", &bead_three_with_note(SAID, 0));
        if !shown {
            view.update(cx, |v, cx| {
                v.set(v.settings.clone().opening("second home"), cx);
                v.reopen(cx);
            });
        }
        opens_anew(&view, cx);
        wait(cx, "the note settled", |cx| {
            view.read_with(cx, |v, _| {
                let held = v.held.get(settings::HERE).map(|held| &held.model);
                let model = held.unwrap_or(&v.model).as_ref();
                assert_eq!(held.is_none(), shown);
                model.is_some_and(|m| m.has_bead("bead-a") && !m.unsettled("bead-a", 5))
            })
        });
        view.update(cx, |v, cx| v.show(settings::HERE, true, cx));
        to_card(&view, "bead-a", cx);
        view.update(cx, |v, cx| v.select_ask("bead-a".into(), 5, cx));
        assert_eq!(typed(&view, cx), "", "shown: {shown}");
        view.update_in(cx, |v, window, cx| v.decide(window, cx));
        cx.run_until_parked();
        assert_eq!(near.asked("AddNote").len(), 1);
    }
}
