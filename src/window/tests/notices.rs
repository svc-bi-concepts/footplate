//! Window tests of the toast and the one act it offers.

use super::*;

use crate::model::{Effect, Notice, NoticeAct, Show, Undo, Width};
use crate::window::chrome::act_tip;
use crate::window::ui::tip_text;

/// The window on Decide's first card, with two asks dealt with before: the
/// keys in the window and not in a field.
fn on_a_card<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("UserAsks", &queue(&[21, 22]));
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    wait(cx, "the card", |cx| {
        has_bead(&view, cx, "bead-a")
            && open_row(&view, cx) == Some(Selected::Decision("bead-a".into()))
    });
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().decided_count() == 2)
    });
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    assert_eq!(current_ask_of(&view, cx), 3);
    (view, cx)
}

/// The queue of three open asks, with those of `decided` answered.
fn queue(decided: &[u64]) -> String {
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    queue["result"]["decided"] = decided
        .iter()
        .map(|ask| {
            json!({"bead": format!("bead-{ask}"), "bead_title": "Links", "topic": "",
                   "ask": ask, "question": "Which one?", "asker": "yardmaster",
                   "since": "2026-10-10T10:00:00Z", "state": "answered", "option": 1,
                   "option_label": "Amber", "answered_at": "2026-10-10T11:00:00Z"})
        })
        .collect();
    queue.to_string()
}

/// A notice of the open yard, with what it offers.
fn say(view: &Entity<Footplate>, cx: &mut VisualTestContext, act: NoticeAct) {
    view.update(cx, |v, cx| {
        v.say_in(v.session, Notice::done("done".into()).with(act), cx)
    });
    cx.run_until_parked();
}

fn change(ask: u64) -> NoticeAct {
    NoticeAct::Change {
        bead: format!("bead-{ask}"),
        ask,
    }
}

/// Esc over the words typed on the open card, with nothing picked.
fn type_and_clear(cx: &mut VisualTestContext, words: &str) {
    cx.simulate_keystrokes("i");
    cx.simulate_input(words);
    cx.simulate_keystrokes("escape escape");
}

/// Undo names ⌘Z, which does the same, and Change names it only where it
/// opens that very answer. Show has none.
#[test]
fn an_act_names_the_key_that_does_the_same() {
    for (mac, key) in [(true, "⌘Z"), (false, "Ctrl+Z")] {
        let said = |act: &NoticeAct, last: Option<&(String, u64)>| {
            // In a field ⌘Z is the field's, and no act names it.
            assert!(act_tip(act, last, false, mac).is_none());
            act_tip(act, last, true, mac).map(|tip| {
                let (title, key, _) = tip_text(&tip);
                (title, key)
            })
        };
        let last = ("bead-21".to_string(), 21);
        let keyed = |title: &str| Some((title.to_string(), Some(key.to_string())));
        assert_eq!(said(&NoticeAct::Undo(Undo::Group), None), keyed("Undo"));
        assert_eq!(said(&change(21), Some(&last)), keyed("Change Last Answer"));
        assert_eq!(said(&change(22), Some(&last)), None);
        assert_eq!(said(&change(21), None), None);
        assert_eq!(said(&NoticeAct::Show(Show::Providers), Some(&last)), None);
    }
}

/// The words Esc cleared come back by the toast's Undo and by ⌘Z alike,
/// before what was typed since, on the card they were typed on: ⌘Z opens no
/// answered card while that notice stands, and does once it has gone.
#[gpui::test]
fn the_words_esc_cleared_come_back_by_the_toast_and_by_its_key(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    view.update(cx, |v, _| {
        v.model.as_mut().unwrap().last_answered = Some(("bead-21".into(), 21))
    });

    type_and_clear(cx, "after the train");
    assert_eq!(typed(&view, cx), "");
    assert_eq!(notice(&view, cx), "Draft cleared");
    // Edit's Undo names it while the notice stands, and not after.
    let undo =
        |cx: &mut VisualTestContext| cx.update(|window, cx| view.read(cx).undo_stands(window, cx));
    assert_eq!(undo(cx), Some("Clear Draft"));
    click_on(cx, "toast undo words");
    assert_eq!(typed(&view, cx), "after the train");
    assert!(!drawn(cx, "notice"));
    assert_eq!(undo(cx), None);

    cx.simulate_keystrokes("escape");
    assert_eq!(typed(&view, cx), "");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(typed(&view, cx), "after the train");
    assert_eq!(notice(&view, cx), "");
    assert_eq!(current_ask_of(&view, cx), 3);

    // Typed since: what was cleared stands before it.
    cx.simulate_keystrokes("escape i");
    cx.simulate_input("tonight");
    click_on(cx, "toast undo words");
    assert_eq!(typed(&view, cx), "after the train tonight");

    // Six seconds on the notice is gone, and ⌘Z is the last answer's again.
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("escape");
    hover_on(cx, "decide head");
    cx.executor().advance_clock(Duration::from_secs(7));
    assert!(!drawn(cx, "notice"));
    cx.simulate_keystrokes("secondary-z");
    cx.run_until_parked();
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decided("bead-21".into(), 21))
    );
}

/// With another card open the words go back to their own, which shows them
/// when it is opened: the card in view keeps its place and its line.
#[gpui::test]
fn the_words_of_a_card_that_was_left_wait_for_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let to = |cx: &mut VisualTestContext, ask: u64| {
        view.update(cx, |v, cx| v.select_ask("bead-a".into(), ask, cx));
        cx.run_until_parked();
    };
    type_and_clear(cx, "after the train");
    to(cx, 4);
    click_on(cx, "toast undo words");
    assert_eq!(current_ask_of(&view, cx), 4);
    assert_eq!(typed(&view, cx), "");
    to(cx, 3);
    assert_eq!(typed(&view, cx), "after the train");
}

/// A parked bead's note comes back the same way, in its own line, by the
/// button and by the key.
#[gpui::test]
fn a_parked_card_s_note_comes_back_too(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    open_band(&view, cx, "bead-p");
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-p"));
    cx.simulate_keystrokes("i");
    wait(cx, "the note line", |cx| drawn(cx, "waiting note bead-p"));
    cx.simulate_input("after the train");
    cx.simulate_keystrokes("escape escape");
    assert_eq!(typed(&view, cx), "");
    assert_eq!(notice(&view, cx), "Draft cleared");
    click_on(cx, "toast undo words");
    assert_eq!(typed(&view, cx), "after the train");
    assert!(drawn(cx, "waiting note bead-p"));
    cx.simulate_keystrokes("escape");
    assert_eq!(typed(&view, cx), "");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(typed(&view, cx), "after the train");
    assert!(drawn(cx, "waiting note bead-p"));
    assert_eq!(yard.asked("MoveBead"), Vec::<Value>::new());
}

/// Blanks alone are no draft: Esc clears them and says nothing.
#[gpui::test]
fn no_notice_follows_blanks(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    type_and_clear(cx, "   ");
    assert_eq!(typed(&view, cx), "");
    assert!(!drawn(cx, "notice"));
}

/// The away screen hides the card: Esc there drops neither its pick nor
/// its words, and says nothing. A yard that reconnects still shows it.
#[gpui::test]
fn esc_on_the_away_screen_leaves_the_hidden_card_alone(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("after the train");
    cx.simulate_keystrokes("escape");
    view.update(cx, |v, cx| {
        v.down = Some("this device is not let in".into());
        v.away = Away::Out;
        cx.notify();
    });
    cx.simulate_keystrokes("escape escape");
    assert_eq!(typed(&view, cx), "after the train");
    assert_eq!(notice(&view, cx), "");
    view.update(cx, |v, cx| {
        v.away = Away::Trying;
        cx.notify();
    });
    cx.simulate_keystrokes("escape");
    assert_eq!(typed(&view, cx), "");
}

/// A secret that Esc clears is kept nowhere: no notice offers it, and ⌘Z
/// brings back nothing.
#[gpui::test]
fn a_secret_esc_clears_is_offered_by_no_notice(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input(VALUE);
    cx.simulate_keystrokes("escape");
    assert_eq!(secret_field(&view, cx).0, "");
    assert!(!drawn(cx, "notice"));
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(secret_field(&view, cx).0, "");
}

/// Change opens the answer it was told of, though a later one is the last,
/// and from under a sheet too, which shuts.
#[gpui::test]
fn change_opens_that_answer_and_no_other(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    view.update(cx, |v, _| {
        v.model.as_mut().unwrap().last_answered = Some(("bead-21".into(), 21))
    });
    say(&view, cx, change(22));
    click_on(cx, "toast take back");
    let opened = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        open_row(view, cx)
    };
    assert_eq!(
        opened(&view, cx),
        Some(Selected::Decided("bead-22".into(), 22))
    );
    assert!(!drawn(cx, "notice"));

    click_on(cx, "agents tile");
    assert!(agents_open(&view, cx));
    say(&view, cx, change(21));
    click_on(cx, "toast take back");
    assert_eq!(
        opened(&view, cx),
        Some(Selected::Decided("bead-21".into(), 21))
    );
    assert!(!agents_open(&view, cx));
}

/// An answer the history does not hold yet: the press is kept, and the card
/// opens when the whole queue is read. A person who went to another place
/// meanwhile stays there.
#[gpui::test]
fn a_press_before_the_history_has_the_answer_is_kept(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let read = |cx: &mut VisualTestContext, holds: usize| {
        view.update(cx, |v, cx| {
            v.change(cx, |_| vec![Effect::Asks(Width::Whole)])
        });
        wait(cx, "the whole queue", |cx| {
            view.read_with(cx, |v, _| {
                v.model.as_ref().unwrap().decided_count() == holds
            })
        });
        cx.run_until_parked();
    };
    say(&view, cx, change(23));
    click_on(cx, "toast take back");
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-a".into()))
    );
    yard.answer("UserAsks", &queue(&[21, 22, 23]));
    read(cx, 3);
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decided("bead-23".into(), 23))
    );

    say(&view, cx, change(24));
    click_on(cx, "toast take back");
    to_chat(&view, cx);
    yard.answer("UserAsks", &queue(&[21, 22, 23, 24]));
    read(cx, 4);
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Conversation("yardmaster".into()))
    );
}

/// A read of the whole queue made before the press may be older than the
/// answer: it does not end the wait. Another card opened meanwhile does.
#[gpui::test]
fn an_older_read_does_not_end_the_wait_and_another_card_does(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let whole = |decided: &[u64]| {
        let read: Value = serde_json::from_str(&queue(decided)).unwrap();
        crate::api::OpenQueue::whole(serde_json::from_value(read["result"].clone()).unwrap())
    };
    let stamp = |cx: &mut VisualTestContext| view.update(cx, |v, _| v.stamp_in(v.session));
    let land = |cx: &mut VisualTestContext, stamp: u64, decided: &[u64]| {
        // What the card asks for as it opens says the same.
        yard.answer("UserAsks", &queue(decided));
        view.update(cx, |v, cx| {
            assert!(v.queue_in(v.session, stamp, whole(decided), cx))
        });
        cx.run_until_parked();
    };
    let before = stamp(cx);
    say(&view, cx, change(23));
    click_on(cx, "toast take back");
    land(cx, before, &[21, 22]);
    assert!(!matches!(open_row(&view, cx), Some(Selected::Decided(..))));
    let after = stamp(cx);
    land(cx, after, &[21, 22, 23]);
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decided("bead-23".into(), 23))
    );

    // The person goes on to an open card, by its row or by the arrows.
    open_band(&view, cx, "bead-a 3");
    say(&view, cx, change(24));
    click_on(cx, "toast take back");
    cx.simulate_keystrokes("down");
    let on = current_ask_of(&view, cx);
    assert_ne!(on, 3);
    let after = stamp(cx);
    land(cx, after, &[21, 22, 23, 24]);
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-a".into()))
    );
    assert_eq!(current_ask_of(&view, cx), on);
}

/// The undo of a write of Build is one more write. While that cannot be
/// made the press does not spend it: the toast stands with its act, dim, and
/// neither ⌘Z nor Edit's Undo has it.
#[cfg(unix)]
#[gpui::test]
fn an_undo_that_cannot_be_written_now_is_not_spent(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    standin::answers(&program, "flow-set", 0, &json!({"name": "default"}));
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let restore = crate::model::FlowRestore {
        depot: "yardr".into(),
        flow: "default".into(),
        stage: "review".into(),
        text: crate::model::line_flow_json(&[]),
        after: crate::model::line_flow_json(&[]),
        added: None,
        renamed: None,
    };
    let flow = json!({"name": "default", "source": "store", "stages": []});
    let line = json!({"result": {"depot": "yardr", "flows": [flow]}});
    yard.answer("Line", &line.to_string());
    view.update(cx, |v, _| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        v.line_filing = true;
    });
    say(&view, cx, NoticeAct::Undo(Undo::Flow(Box::new(restore))));
    let undo =
        |cx: &mut VisualTestContext| cx.update(|window, cx| view.read(cx).undo_stands(window, cx));
    click_on(cx, "toast undo deletion");
    cx.simulate_keystrokes("secondary-z");
    assert!(drawn(cx, "toast undo deletion"));
    assert_eq!(undo(cx), None);
    assert!(standin::calls(&program).is_empty());

    view.update(cx, |v, cx| {
        v.line_filing = false;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(undo(cx), Some("Delete Stage"));
    click_on(cx, "toast undo deletion");
    wait(cx, "the flow put back", |_| {
        standin::calls(&program).len() == 1
    });
    assert!(!drawn(cx, "toast undo deletion"));
}

/// Show leads to the answer, the bead, or the view that has it.
#[gpui::test]
fn show_goes_to_what_it_names(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    yard.answer("Teammates", r#"{"result": []}"#);
    let go = |cx: &mut VisualTestContext, show: Show| {
        say(&view, cx, NoticeAct::Show(show));
        click_on(cx, "toast show");
        cx.run_until_parked();
        assert!(!drawn(cx, "notice"));
    };
    go(
        cx,
        Show::Answer {
            bead: "bead-22".into(),
            ask: 22,
        },
    );
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decided("bead-22".into(), 22))
    );
    go(cx, Show::Bead("bead-a".into()));
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("bead-a".into())));
    go(cx, Show::Providers);
    assert!(agents_open(&view, cx));
    assert_eq!(
        view.read_with(cx, |v, _| v.agents_entry),
        YardEntry::Providers
    );
    let under = open_row(&view, cx);
    go(cx, Show::Teammates);
    assert!(agents_open(&view, cx));
    assert_eq!(people(&view, cx), Some(Selected::Teammates));
    // What is under the view is still the open row.
    assert_eq!(open_row(&view, cx), under);
}

/// The undo of a group's save and of a route's change, from the toast: each
/// writes back what its page holds, once, as ⌘Z there does.
#[gpui::test]
fn undo_writes_back_a_group_s_save_and_a_route_s_change(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Providers", &providers_answer(""));
    yard.answer("Groups", &frame_groups_answer());
    yard.answer("Routes", &frame_routes_answer(json!([])));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    wait(cx, "the reads", |cx| {
        groups_of(&view, cx).is_some() && routes_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry routing");
    wait(cx, "the bands", |cx| drawn(cx, "agents route r-10"));
    click_on(cx, "agents route r-2 menu");
    click_on(cx, "agents route r-2 menu edit");
    click_on(cx, "agents edit else");
    click_on(cx, "agents edit link 1 pick muse-builders");
    click_on(cx, "agents edit save");
    wait(cx, "the route saved", |cx| {
        view.read_with(cx, |v, _| v.agents_route_saved.is_some())
    });
    say(&view, cx, NoticeAct::Undo(Undo::Route));
    click_on(cx, "toast undo route");
    wait(cx, "the route put back", |_| {
        yard.asked("PutRoute").len() == 2
    });
    assert!(view.read_with(cx, |v, _| v.agents_route_saved.is_none()));

    click_on(cx, "agents entry groups");
    wait(cx, "the groups", |cx| {
        drawn(cx, "agents group builders menu")
    });
    click_on(cx, "agents group builders menu");
    click_on(cx, "agents group builders menu edit");
    click_on(cx, "agents edit model");
    click_on(cx, "agents edit model pick sonnet");
    click_on(cx, "agents edit save");
    wait(cx, "the group saved", |cx| {
        view.read_with(cx, |v, _| v.agents_saved.is_some())
    });
    say(&view, cx, NoticeAct::Undo(Undo::Group));
    // The toast covers neither the undo's line at the foot nor the bar.
    for hints in [true, false] {
        view.update(cx, |v, cx| {
            v.settings.key_hints = Some(hints);
            cx.notify();
        });
        let (toast, foot) = (
            bounds_of(cx, "notice"),
            bounds_of(
                cx,
                match hints {
                    true => "agents keys",
                    false => agents::UNDO_PROMISE,
                },
            ),
        );
        assert!(toast.bottom() < foot.top(), "{toast:?} over {foot:?}");
    }
    click_on(cx, "toast undo group");
    wait(cx, "the group put back", |_| {
        yard.asked("PutGroupSettings").len() == 2
    });
    assert!(view.read_with(cx, |v, _| v.agents_saved.is_none()));
}

/// The toast stands at the window's foot where nothing stays there, and
/// clear of what does, as the line of an open card.
#[gpui::test]
fn a_toast_covers_no_foot_and_leaves_no_gap_where_there_is_none(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    view.update(cx, |v, _| v.settings.key_hints = Some(false));
    for size in [(1280., 860.), (960., 640.)] {
        cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
        let to = |cx: &mut VisualTestContext, row: Selected| {
            view.update_in(cx, |v, window, cx| v.select(row.clone(), window, cx));
            cx.run_until_parked();
        };
        to(cx, Selected::Teammates);
        say(&view, cx, NoticeAct::Undo(Undo::Group));
        let toast = bounds_of(cx, "notice");
        assert!(near(toast.bottom(), px(size.1 - 12.)), "{toast:?}");
        assert!(near(toast.right(), px(size.0 - 12.)), "{toast:?}");
        // The mark, the words and the button are level.
        let button = bounds_of(cx, "toast undo group");
        for at in ["toast done", "toast words"] {
            let part = bounds_of(cx, at);
            assert!(near(part.center().y, button.center().y), "{at} {part:?}");
        }

        to(cx, Selected::Decision("bead-a".into()));
        let (toast, words) = (bounds_of(cx, "notice"), bounds_of(cx, "words bead-a 3"));
        assert!(!toast.intersects(&words), "{toast:?} over {words:?}");

        click_on(cx, "settings");
        // The settings have no foot: the toast is at the window's, and off
        // their last row's words.
        let toast = bounds_of(cx, "notice");
        assert!(near(toast.bottom(), px(size.1 - 12.)), "{toast:?}");
        let saved = bounds_of(cx, "settings saved");
        assert!(!toast.intersects(&saved), "{toast:?} over {saved:?}");
        click_on(cx, "settings");
    }
}
