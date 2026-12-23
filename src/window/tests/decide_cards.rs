//! Window tests of Decide's column and its card in every kind.

use super::*;

use crate::model::{NoticeAct, Show, Undo};
use crate::window::commands::Id;

/// The window on Decide's first card, the keys in the window and not in a
/// field.
pub(super) fn on_a_card<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("UserAsks", &asks_three());
    yard.answer("Bead", &bead_three());
    for call in ["AnswerAsk", "DeferAsk", "DeclineAsk"] {
        yard.answer(call, "{}");
    }
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    wait(cx, "the card", |cx| {
        has_bead(&view, cx, "bead-a")
            && open_row(&view, cx) == Some(Selected::Decision("bead-a".into()))
    });
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    assert_eq!(current_ask_of(&view, cx), 3);
    (view, cx)
}

/// What the notice that stands offers.
fn offered(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<NoticeAct> {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.act.clone())
}

/// What the notice of an answer to `ask` on `bead` offers once it stands.
fn answered(view: &Entity<Footplate>, cx: &mut VisualTestContext, said: &str) -> Option<NoticeAct> {
    wait(cx, said, |cx| notice(view, cx).starts_with(said));
    offered(view, cx)
}

fn show(bead: &str, ask: u64) -> Option<NoticeAct> {
    Some(NoticeAct::Show(Show::Answer {
        bead: bead.into(),
        ask,
    }))
}

/// `.` hangs the card's menu from the ⋯ at the end of its quiet line, and
/// so does a press on it. Esc shuts it with the card as it stood, and Return
/// then answers.
#[gpui::test]
fn the_card_s_menu_hangs_from_its_dots_by_key_and_by_press(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let dots = bounds_of(cx, "card menu");
    let line = bounds_of(cx, "ask line bead-a 3");
    assert!(dots.top() < line.bottom() && line.top() < dots.bottom());
    assert!(!drawn(cx, "card menu list"));

    cx.simulate_keystrokes(".");
    let menu = bounds_of(cx, "card menu list");
    assert!(menu.top() >= dots.bottom(), "{menu:?} {dots:?}");
    assert!(menu.left() < dots.right() && menu.right() > dots.left());
    let aside = view.read_with(cx, |v, _| {
        let model = v.model.as_ref().unwrap();
        let cards = model.decide_cards();
        let entries = decide::decide_menu_entries(&cards[model.open_card(&cards).unwrap()]);
        entries
            .iter()
            .any(|entry| entry.selector.ends_with("aside"))
    });
    assert!(aside, "Put Aside, which a narrow foot leaves to the menu");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!drawn(cx, "card menu list"));
    assert_eq!(current_ask_of(&view, cx), 3);
    assert!(yard.asked("AnswerAsk").is_empty());

    click_on(cx, "card menu");
    assert!(drawn(cx, "card menu list"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!drawn(cx, "card menu list"));

    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
}

/// Esc over words typed on the open card clears them, and ⌘Z brings them
/// back to that card and opens no other. A put-aside card that answers early
/// does the same: its recommended option stands as the answer and is no pick
/// of the person's, so that Esc gets past it to the words.
#[gpui::test]
fn the_words_esc_cleared_come_back_to_their_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let clear = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("i");
        cx.simulate_input("count again");
        cx.simulate_keystrokes("escape escape");
        cx.run_until_parked();
    };
    clear(cx);
    assert_eq!(typed(&view, cx), "");
    assert!(matches!(
        offered(&view, cx),
        Some(NoticeAct::Undo(Undo::Words { .. }))
    ));
    cx.simulate_keystrokes("secondary-z");
    cx.run_until_parked();
    assert_eq!(typed(&view, cx), "count again");
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-a".into()))
    );
    assert_eq!(current_ask_of(&view, cx), 3);
}

/// The same on a card that was put aside. Esc leaves a pick of the person's
/// own first, as on an open card.
#[gpui::test]
fn the_words_esc_cleared_come_back_to_a_put_aside_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = history_view(&yard, cx);
    to_decisions(&view, cx);
    yard.answer("Bead", &bead_decided());
    open_decided(&view, cx, "bead-d", 13);
    wait(cx, "the options", |cx| drawn(cx, "pick bead-d 13 1"));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let open = open_row(&view, cx);
    assert_eq!(decided_detail_of(&view, cx, "bead-d", 13).chosen, 1);

    cx.simulate_keystrokes("2 i");
    cx.simulate_input("only these");
    cx.simulate_keystrokes("escape escape");
    cx.run_until_parked();
    assert_eq!(decided_detail_of(&view, cx, "bead-d", 13).chosen, 1);
    assert_eq!(typed(&view, cx), "only these");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(typed(&view, cx), "");
    cx.simulate_keystrokes("secondary-z");
    cx.run_until_parked();
    assert_eq!(typed(&view, cx), "only these");
    assert_eq!(open_row(&view, cx), open);
}

/// Every answer says that the yard took it, and offers what can still be
/// done: another pick where the ask takes one, and else a look at it, in the
/// place it went to.
#[gpui::test]
fn each_answer_s_notice_offers_what_can_still_be_done(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    // The yard's queue lets go of each ask as it is answered.
    let left = |yard: &Yard, asks: &[u64]| {
        let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
        (queue["result"]["open"].as_array_mut().unwrap())
            .retain(|open| asks.contains(&open["ask"].as_u64().unwrap()));
        // The one put aside waits among the decided from then on.
        if !asks.contains(&4) {
            let mut aside =
                serde_json::from_str::<Value>(&asks_three()).unwrap()["result"]["open"][1].take();
            aside["state"] = json!("put aside");
            aside["return_at"] = json!("2099-10-10T18:00:00Z");
            queue["result"]["decided"] = json!([aside]);
        }
        yard.answer("UserAsks", &queue.to_string());
    };
    let next = |view: &Entity<Footplate>, cx: &mut VisualTestContext, ask: u64| {
        wait(cx, "the next ask", |cx| {
            open_row(view, cx) == Some(Selected::Decision("bead-a".into()))
                && current_ask_of(view, cx) == ask
        });
    };
    left(&yard, &[4, 5]);
    cx.simulate_keystrokes("2 enter");
    assert_eq!(
        answered(&view, cx, "Answered: After Friday"),
        Some(NoticeAct::Change {
            bead: "bead-a".into(),
            ask: 3
        })
    );
    next(&view, cx, 4);
    left(&yard, &[5]);
    cx.simulate_keystrokes("x");
    assert_eq!(answered(&view, cx, "Put aside"), show("bead-a", 4));
    // The look goes to the ask where it waits, under Put Aside.
    click_on(cx, "toast show");
    wait(cx, "the put aside", |cx| {
        open_row(&view, cx) == Some(Selected::Decided("bead-a".into(), 4))
    });
    assert!(view.read_with(cx, |v, _| {
        v.decide_section == decide::DecideSection::Aside
    }));
    click_on(cx, "decide waiting");
    next(&view, cx, 5);
    left(&yard, &[]);
    cx.simulate_keystrokes("d");
    cx.simulate_input("no");
    cx.simulate_keystrokes("enter");
    // A question that was declined still takes a pick.
    assert_eq!(
        answered(&view, cx, "Declined"),
        Some(NoticeAct::Change {
            bead: "bead-a".into(),
            ask: 5
        })
    );
}

/// A note with a picture keeps its words readable: beside the picture where
/// the pane has room for both, over it in the smallest window, where the day
/// stands in the note's head and leaves the words its column.
#[gpui::test]
fn a_note_s_words_keep_their_measure_beside_its_picture(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let hash = "ab".repeat(32);
    yard.blob(&hash, &png());
    let (view, cx) = on_a_card(&yard, cx);
    let mut bead: Value =
        serde_json::from_str(&bead_note_pictures(&hash, &"cd".repeat(32))).unwrap();
    bead["result"]["notes"][0]["text"] = json!("The two stood apart by a hair. ".repeat(6));
    bead["result"]["notes"][0]["files"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    let bead = serde_json::from_value::<crate::api::Bead>(bead["result"].take()).unwrap();
    view.update(cx, |v, cx| {
        v.model.as_mut().unwrap().bead_loaded(bead);
        cx.notify();
    });
    let picture = format!("thread image {hash}");
    let laid = |cx: &mut VisualTestContext, wide: f32, high: f32| {
        cx.simulate_resize(gpui::size(px(wide), px(high)));
        wait(cx, "the feed at this width", |cx| {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            drawn(cx, "thread note bead-a 0") && drawn(cx, &picture)
        });
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        (
            bounds_of(cx, "thread note bead-a 0"),
            bounds_of(cx, &picture),
            view.read_with(cx, |v, _| v.decision.bounds()),
        )
    };
    let (words, image, _) = laid(cx, 960., 640.);
    assert!(words.right() <= image.left() && words.size.width > px(200.));
    assert!((words.top() - image.top()).abs() < px(4.), "{words:?}");

    let (words, image, pane) = laid(cx, 624., 418.);
    assert!(words.size.width >= px(200.), "{words:?}");
    assert!(image.top() >= words.bottom(), "{words:?} {image:?}");
    assert!(words.right() <= pane.right() && image.right() <= pane.right());
    // The day is said all the same, on the head's own line.
    let day = model::decided_day(
        chrono::NaiveDate::from_ymd_opt(2026, 10, 10),
        chrono::Local::now().date_naive(),
    );
    let day = bounds_of(cx, &format!("thread day {day}"));
    let head = bounds_of(cx, "thread head bead-a 1");
    assert!(head.contains(&day.origin), "{day:?} {head:?}");
}

/// The crew's newest note opens Activity, so no line says it over a folded
/// About, however long the bead. With the bead shown whole Activity is far
/// below, and the line says it at the top.
#[gpui::test]
fn the_crew_s_note_is_said_over_a_long_bead_shown_whole(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let mut bead: Value =
        serde_json::from_str(&bead_note_pictures(&"ab".repeat(32), &"cd".repeat(32))).unwrap();
    bead["result"]["body"] = json!("The links move tonight.\n\n".repeat(30));
    let bead = serde_json::from_value::<crate::api::Bead>(bead["result"].take()).unwrap();
    view.update(cx, |v, cx| {
        v.model.as_mut().unwrap().bead_loaded(bead);
        cx.notify();
    });
    wait(cx, "the feed", |cx| drawn(cx, "thread note bead-a 1"));
    assert!(!drawn(cx, "crew note bead-a"));
    click_on(cx, "decide about all");
    wait(cx, "the line", |cx| drawn(cx, "crew note bead-a"));
    let about = bounds_of(cx, "decide about");
    assert!(bounds_of(cx, "crew note bead-a").bottom() <= about.top());
    cx.simulate_keystrokes("e");
    wait(cx, "the bead folded", |cx| !drawn(cx, "crew note bead-a"));
}

/// An option's name keeps a readable measure: its mark stands at the row's
/// end beside it, and under it in a pane that has no room for both.
#[gpui::test]
fn an_option_s_mark_goes_under_its_name_in_a_narrow_pane(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_, cx) = on_a_card(&yard, cx);
    let laid = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        (
            bounds_of(cx, "pick words bead-a 3 1"),
            bounds_of(cx, "pick leads bead-a 3 1"),
            bounds_of(cx, "recommended bead-a 3 1"),
        )
    };
    let (name, leads, mark) = laid(cx);
    assert!(mark.left() >= name.right() && mark.right() == leads.right());
    assert_eq!(mark.top(), name.top());

    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    let (name, leads, mark) = laid(cx);
    assert_eq!(name.size.width, leads.size.width, "{name:?} {leads:?}");
    assert!(mark.top() >= name.bottom(), "{mark:?} {name:?}");
    assert_eq!(mark.left(), name.left());
    assert!(mark.bottom() <= leads.top(), "{mark:?} {leads:?}");
}

/// An answer the yard refuses says so and offers nothing of the kind.
#[gpui::test]
fn a_refused_answer_offers_no_other_pick(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    yard.answer(
        "AnswerAsk",
        r#"{"error": {"code": "refused", "message": "it is closed"}}"#,
    );
    cx.simulate_keystrokes("2 enter");
    wait(cx, "the refusal", |cx| drawn(cx, "refused bead-a 3"));
    assert_eq!(offered(&view, cx), None);
}

/// A card that was filed from another pane says so on its quiet line, and
/// what its answer offers is that pane.
#[gpui::test]
fn a_card_filed_from_a_pane_leads_back_to_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let plain = bounds_of(cx, "asked end bead-a 3").size.width;
    view.update(cx, |v, cx| {
        v.filed_from = Some(Show::Teammates);
        cx.notify();
    });
    assert!(bounds_of(cx, "asked end bead-a 3").size.width > plain);
    cx.simulate_keystrokes("2 enter");
    assert_eq!(
        answered(&view, cx, "Answered"),
        Some(NoticeAct::Show(Show::Teammates))
    );
}

/// A run's approval cannot be taken back: its notice leads to what ran.
#[gpui::test]
fn an_approval_s_notice_leads_to_what_ran(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &file, cx);
    yard.answer(
        "ApproveAsk",
        r#"{"result": {"command": "yardr peer allow airy", "result": "allowed"}}"#,
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(
        yard.asked("ApproveAsk").is_empty(),
        "Return approves nothing"
    );
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
    wait(cx, "its notice", |cx| !notice(&view, cx).is_empty());
    assert_eq!(offered(&view, cx), show("bead-s", 7));
}

/// A decline that waits for its words makes its own act the filled one, and
/// stands Cancel where Decline… stood: Cancel leaves it as Esc does, and the
/// filled one sends the words.
#[gpui::test]
fn a_decline_that_waits_for_its_words_is_what_the_card_offers(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    click_on(cx, "decline bead-a 3");
    assert!(view.read_with(cx, |v, _| v.declining().is_some()));
    assert!(drawn(cx, "send decline bead-a 3") && drawn(cx, "keep bead-a 3"));
    assert!(!drawn(cx, "send bead-a 3") && !drawn(cx, "decline bead-a 3"));
    // With no words yet the act does nothing.
    click_on(cx, "send decline bead-a 3");
    assert!(yard.asked("DeclineAsk").is_empty());

    click_on(cx, "keep bead-a 3");
    assert!(view.read_with(cx, |v, _| v.declining().is_none()));
    assert!(drawn(cx, "send bead-a 3") && drawn(cx, "decline bead-a 3"));

    click_on(cx, "decline bead-a 3");
    cx.simulate_input("not before Friday");
    click_on(cx, "send decline bead-a 3");
    wait(cx, "the decline", |_| !yard.asked("DeclineAsk").is_empty());
    assert_eq!(
        yard.asked("DeclineAsk")[0]["words"],
        json!("not before Friday")
    );
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// What the keys have in the field `at` stands inside Decide's pane, once
/// the frames it takes to bring it there are drawn.
fn comes_in_view(view: &Entity<Footplate>, cx: &mut VisualTestContext, at: &str) {
    wait(cx, "the field in view", |cx| {
        // A test's platform runs what waits for a frame only when told.
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        let pane = view.read_with(cx, |v, _| v.decision.bounds());
        drawn(cx, at) && {
            let field = bounds_of(cx, at);
            pane.top() <= field.top() && field.bottom() <= pane.bottom()
        }
    });
}

/// Decline… on a card that was put aside brings the line for its words into
/// view too, though no row of it stands at the pane's foot; and with the
/// bead shown whole under the card it goes to the card's own foot, not to
/// the end of what follows it.
#[gpui::test]
fn a_put_aside_card_s_decline_is_typed_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let put_aside = queued_run("put aside", false);
    let queue = json!({"result": {"open": [], "decided": [put_aside]}});
    yard.answer("UserAsks", &queue.to_string());
    let mut bead: Value = serde_json::from_str(&bead_run()).unwrap();
    bead["result"]["asks"][0]["state"] = json!("put aside");
    let long = "The link was made in the spring and has carried little. ".repeat(60);
    bead["result"]["body"] = json!(long.trim());
    yard.answer("Bead", &bead.to_string());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    to_decisions(&view, cx);
    for whole in [false, true] {
        open_decided(&view, cx, "bead-s", 7);
        wait(cx, "the card", |cx| drawn(cx, "decline bead-s 7"));
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        if whole {
            cx.simulate_keystrokes("e");
            wait(cx, "the bead whole", |cx| {
                view.read_with(cx, |v, _| v.decision.max_offset().y > px(800.))
            });
        }
        view.update(cx, |v, cx| {
            v.decision.set_offset(gpui::Point::default());
            cx.notify();
        });
        cx.run_until_parked();
        let row = bounds_of(cx, "decline bead-s 7");
        let pane = view.read_with(cx, |v, _| v.decision.bounds());
        assert!(row.top() > pane.bottom(), "{row:?} in {pane:?}");
        cx.simulate_keystrokes("d");
        comes_in_view(&view, cx, "words bead-s 7");
        cx.simulate_input("not now");
        assert_eq!(typed(&view, cx), "not now", "whole: {whole}");
        view.update_in(cx, |v, window, cx| {
            v.set_line_in_window(String::new(), Some(window), cx)
        });
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
}

/// Where a secret's field is below the fold the row at the pane's foot leads
/// to it, by the name it takes, in place of a Give that does nothing; once
/// something is typed there it is Give again.
#[gpui::test]
fn the_row_at_the_foot_leads_to_the_field_of_a_secret(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_secret_ask(&yard, &["BOOKS_TOKEN"], &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the card whole", |cx| drawn(cx, "give bead-s 7"));
    assert!(!drawn(cx, "pinned write bead-s 7") && !drawn(cx, "write bead-s 7"));

    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    wait(cx, "the pinned row", |cx| {
        drawn(cx, "pinned write bead-s 7")
    });
    assert!(!drawn(cx, "pinned give bead-s 7"));
    click_on(cx, "pinned write bead-s 7");
    comes_in_view(&view, cx, "secret bead-s 7");
    let focused = view.update_in(cx, |v, window, cx| {
        v.secret.focus_handle(cx).is_focused(window)
    });
    assert!(focused);
    cx.simulate_input("bk");
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::Point::default());
        cx.notify();
    });
    wait(cx, "Give at the foot", |cx| {
        drawn(cx, "pinned give bead-s 7")
    });
    assert!(!drawn(cx, "pinned write bead-s 7"));
}

/// So does the row of a question that takes words alone.
#[gpui::test]
fn the_row_at_the_foot_leads_to_the_line_of_a_written_answer(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut asks: Value = serde_json::from_str(&long_asks()).unwrap();
    asks["result"]["open"].as_array_mut().unwrap().remove(0);
    yard.answer("UserAsks", &asks.to_string());
    let mut bead: Value = serde_json::from_str(&long_bead("yd-p1js", 31590, "How?")).unwrap();
    bead["result"]["asks"][0]["options"] = json!([]);
    bead["result"]["asks"][0]["recommend"] = json!(0);
    yard.answer("Bead", &bead.to_string());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    to_decisions(&view, cx);
    wait(cx, "the pinned row", |cx| {
        drawn(cx, "pinned write yd-p1js 31590")
    });
    assert!(!drawn(cx, "pinned send yd-p1js 31590"));
    // It has no options for the row to lead to.
    assert!(!drawn(cx, "decide show all"));
    click_on(cx, "pinned write yd-p1js 31590");
    comes_in_view(&view, cx, "words yd-p1js 31590");
    cx.simulate_input("in place");
    assert_eq!(typed(&view, cx), "in place");
}

/// A question longer than its pane has its options in the pinned foot, a
/// line each, until its own come into view; a press on one picks it. A pane
/// too low to leave the card half of itself has the way to them in the answer
/// row instead.
#[gpui::test]
fn a_long_question_has_its_options_at_the_foot_until_its_own_show(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let question = "Do we cut it out in place, or build a new core beside the old one?";
    yard.answer("UserAsks", &long_asks());
    for (bead, ask) in [("yd-p1js", 31590), ("yardr-55a8", 31600)] {
        yard.answer_for("Bead", "bead", bead, &long_bead(bead, ask, question));
    }
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    wait(cx, "the options at the foot", |cx| {
        drawn(cx, "pinned pick yd-p1js 31590 4")
    });
    let foot = bounds_of(cx, "decide pinned");
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    assert!(
        foot.size.height < pane.size.height / 2.,
        "{foot:?} {pane:?}"
    );
    assert!((foot.bottom() - pane.bottom()).abs() <= px(1.));
    // Four are all there are, so nothing offers more.
    assert!(!drawn(cx, "decide show all"));
    click_on(cx, "pinned pick yd-p1js 31590 2");
    assert_eq!(chosen_of(&view, cx, "yd-p1js", 31590), 2);

    // Its own come into view, and the foot lets its copy go.
    view.update(cx, |v, cx| v.show_options(cx));
    wait(cx, "the card's own options", |cx| {
        !drawn(cx, "pinned pick yd-p1js 31590 1")
    });
    let own = bounds_of(cx, "pick yd-p1js 31590 1");
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    assert!(own.top() >= pane.top() && own.top() < pane.bottom());

    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::Point::default());
        cx.notify();
    });
    wait(cx, "the answer row", |cx| {
        drawn(cx, "pinned send yd-p1js 31590")
            && !drawn(cx, "pinned pick yd-p1js 31590 1")
            && drawn(cx, "decide show all")
    });
    assert!(!drawn(cx, "decide next"));
    let foot = bounds_of(cx, "decide pinned");
    // Put Aside would be a third line there: the card's menu has it.
    assert!(!drawn(cx, "pinned later yd-p1js 31590"));
    for act in ["send", "ask", "decline"] {
        let at = bounds_of(cx, &format!("pinned {act} yd-p1js 31590"));
        assert!(
            foot.contains(&at.origin) && at.right() <= foot.right(),
            "{act}"
        );
    }
    let all = bounds_of(cx, "decide show all");
    assert!(foot.contains(&all.origin) && all.right() <= foot.right());
    // It brings the card's own in view, and has nothing to lead to then.
    click_on(cx, "decide show all");
    wait(cx, "the options in view", |cx| {
        !drawn(cx, "decide show all")
    });
    let own = bounds_of(cx, "pick yd-p1js 31590 1");
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    let foot = bounds_of(cx, "decide pinned");
    assert!(
        own.top() >= pane.top() && own.top() < foot.top(),
        "{own:?} {foot:?}"
    );
}

/// The clock the window keeps, held by the test, and the hold a card that
/// opened by itself has in a release.
pub(super) fn hold_cards(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> std::rc::Rc<std::cell::Cell<std::time::Instant>> {
    let clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    view.update(cx, |v, _| {
        let now = clock.clone();
        v.means.now = std::rc::Rc::new(move || now.get());
        v.means.card_hold = std::time::Duration::from_millis(500);
    });
    clock
}

pub(super) fn later(clock: &std::rc::Rc<std::cell::Cell<std::time::Instant>>, millis: u64) {
    clock.set(clock.get() + std::time::Duration::from_millis(millis));
}

pub(super) fn let_go(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
}

/// The questions the yard lists once `gone` are dealt with: what the window
/// reads after each answer.
pub(super) fn waiting_without(yard: &Yard, gone: &[u64]) {
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    (queue["result"]["open"].as_array_mut().unwrap())
        .retain(|ask| !gone.contains(&ask["ask"].as_u64().unwrap()));
    yard.answer("UserAsks", &queue.to_string());
}

/// The card that opens by itself after an answer takes none for a moment: a
/// second Return, a held one and an `x` meant for the card before are let go
/// by, each starts the moment again, and a key held down answers nothing
/// until it is let go, however long the system waits before it repeats one.
/// A card the person opened answers at once.
#[gpui::test]
fn the_card_that_opens_by_itself_is_not_answered_unread(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let clock = hold_cards(&view, cx);

    waiting_without(&yard, &[3]);
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    wait(cx, "the next card", |cx| current_ask_of(&view, cx) == 4);
    for _ in 0..3 {
        later(&clock, 400);
        cx.simulate_keystrokes("enter");
        let_go(cx, "enter");
        cx.simulate_keystrokes("x");
        let_go(cx, "x");
        cx.run_until_parked();
    }
    assert_eq!(current_ask_of(&view, cx), 4);
    assert_eq!(yard.asked("AnswerAsk").len(), 1);
    assert!(yard.asked("DeferAsk").is_empty());

    // Read, it is answered, and the key that answers it is held down.
    waiting_without(&yard, &[3, 4]);
    later(&clock, 600);
    cx.simulate_keystrokes("enter");
    wait(cx, "the third card", |cx| current_ask_of(&view, cx) == 5);
    assert_eq!(yard.asked("AnswerAsk").len(), 2);
    later(&clock, 1_800);
    cx.simulate_keystrokes("enter enter");
    cx.run_until_parked();
    assert_eq!(yard.asked("AnswerAsk").len(), 2);

    // Stepped to, a card is the person's to answer at once.
    let_go(cx, "enter");
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    cx.simulate_keystrokes("1 enter");
    wait(cx, "the answer", |_| yard.asked("AnswerAsk").len() == 3);
}

/// So is a card reached with Tab, and one opened from its row under Taken by
/// Default. A row of Put Aside and of Answered Today stands where its card
/// opens, so that card lets the second press of a double click go by.
#[gpui::test]
fn a_card_reached_with_tab_is_answered_at_once(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_the_only_question(&yard, cx);
    hold_cards(&view, cx);
    cx.simulate_keystrokes("tab");
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Decision("bead-a".into()))
    );
    cx.simulate_keystrokes("1 enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
    assert_eq!(
        yard.asked("AnswerAsk"),
        [json!({"bead": "bead-a", "ask": 3, "option": 1, "actor": "jo"})]
    );

    // A bead with all the questions is one row, and Tab goes nowhere: the
    // question that opened by itself is not answered unread for it.
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    hold_cards(&view, cx);
    waiting_without(&yard, &[3]);
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    wait(cx, "the next card", |cx| current_ask_of(&view, cx) == 4);
    cx.simulate_keystrokes("tab enter");
    cx.run_until_parked();
    assert_eq!(current_ask_of(&view, cx), 4);
    assert_eq!(yard.asked("AnswerAsk").len(), 1);

    let now = chrono::Utc::now().to_rfc3339();
    let row = |ask: u64, more: Value| {
        let mut row = json!({"bead": "bead-d", "bead_title": "Switch the inbox", "topic": "",
            "ask": ask, "question": "Now?", "asker": "mayor",
            "since": now, "state": "answered", "option": 2,
            "option_label": "Add only the three", "answered_at": now});
        for (name, value) in more.as_object().unwrap() {
            row[name] = value.clone();
        }
        row
    };
    let aside = json!({"state": "put aside", "return_at": "2099-10-13T09:30:00Z"});
    let taken = json!({"default": [2], "default_at": now, "by_default": true});
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    queue["result"]["decided"] = json!([row(11, taken), row(12, json!({})), row(13, aside)]);
    yard.answer("UserAsks", &queue.to_string());
    yard.answer("Bead", &bead_three());
    yard.answer_for("Bead", "bead", "bead-d", &bead_decided());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    wait(cx, "the rows", |cx| drawn(cx, "decide taken bead-d 11"));
    hold_cards(&view, cx);
    for (list, row, ask) in [
        (None, "decide taken bead-d 11", 11),
        (Some("decide aside"), "decide done bead-d 13", 13),
        (Some("decide answered"), "decide done bead-d 12", 12),
    ] {
        click_on(cx, "decide row bead-a 3");
        if let Some(list) = list {
            click_on(cx, list);
        }
        wait(cx, row, |cx| drawn(cx, row));
        click_on(cx, row);
        assert_eq!(
            open_row(&view, cx),
            Some(Selected::Decided("bead-d".into(), ask))
        );
        let held = view.update(cx, |v, _| v.card_held());
        assert_eq!(held, list.is_some(), "{row}");
    }
}

/// The second press of a double click on a parked bead's move is on the bead
/// that opened under it, and moves nothing.
#[gpui::test]
fn a_double_click_moves_one_parked_bead(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    let open = |cx: &mut VisualTestContext| match open_row(&view, cx) {
        Some(Selected::Waiting(bead)) => bead,
        other => panic!("no parked bead is open: {other:?}"),
    };
    wait(cx, "the row", |cx| drawn(cx, "decide row bead-q"));
    click_on(cx, "decide row bead-q");
    let first = open(cx);
    wait(cx, "its moves", |cx| {
        drawn(cx, &format!("decide move {first} 1"))
    });
    let clock = hold_cards(&view, cx);
    click_on(cx, &format!("decide move {first} 1"));
    wait(cx, "the next bead", |cx| open(cx) != first);
    let next = open(cx);
    wait(cx, "its moves", |cx| {
        drawn(cx, &format!("decide move {next} 1"))
    });
    later(&clock, 200);
    click_on(cx, &format!("decide move {next} 1"));
    cx.run_until_parked();
    assert_eq!(yard.asked("MoveBead").len(), 1);
    later(&clock, 600);
    click_on(cx, &format!("decide move {next} 1"));
    wait(cx, "the second move", |_| yard.asked("MoveBead").len() == 2);
}

/// The key that approves a command approves no second one that opened under
/// it, nor does the button.
#[cfg(unix)]
#[gpui::test]
fn an_approval_is_for_the_command_that_was_read(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    let (view, cx) = opened_on_a_run_ask(&yard, &file, cx);
    let (bead, ask) = view.read_with(cx, |v, _| v.card().unwrap());
    let clock = hold_cards(&view, cx);
    // As if the card before it had just been answered.
    view.update(cx, |v, cx| v.card_turns(None, cx));
    later(&clock, 300);
    cx.simulate_keystrokes("secondary-enter");
    click_on(cx, &format!("approve {bead} {ask}"));
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
    later(&clock, 600);
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}

/// Words sent with an answer leave the keys with the window, so that what is
/// pressed on the next question picks and is not typed. A plain note leaves
/// them in the line, since its question stays open.
#[gpui::test]
fn the_keys_leave_the_line_with_the_answer(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let in_line = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            v.line.focus_handle(cx).is_focused(window)
        })
    };
    waiting_without(&yard, &[3]);
    cx.simulate_keystrokes("1 i");
    cx.simulate_input("after lunch");
    cx.simulate_keystrokes("enter");
    wait(cx, "the next card", |cx| current_ask_of(&view, cx) == 4);
    assert!(!in_line(cx));
    cx.simulate_keystrokes("2");
    assert_eq!(typed(&view, cx), "");
    assert_eq!(chosen_of(&view, cx, "bead-a", 4), 2);

    // A decline with its words, and Put Aside pressed while typing.
    waiting_without(&yard, &[3, 4]);
    cx.simulate_keystrokes("d");
    assert!(in_line(cx));
    cx.simulate_input("not mine");
    cx.simulate_keystrokes("enter");
    wait(cx, "the third card", |cx| current_ask_of(&view, cx) == 5);
    assert!(!in_line(cx));
    cx.simulate_keystrokes("i");
    assert!(in_line(cx));
    click_on(cx, "later bead-a 5");
    wait(cx, "the deferral", |_| !yard.asked("DeferAsk").is_empty());
    assert!(!in_line(cx));
}

/// A window that starts on a question has its keys on the card: the first
/// digit picks.
#[gpui::test]
fn a_window_that_starts_on_a_question_picks_with_the_first_digit(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &asks_three());
    yard.answer("Bead", &bead_three());
    cx.update(|cx| {
        crate::theme::kit_ensure(cx);
        bind_keys(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        let view = Footplate::new(yard.client(), "jo".into(), window, cx);
        let kept = view.settings.clone().with_mode(&view.yard, Mode::Decisions);
        let mut view = view;
        view.settings = kept;
        window.focus(&view.line.focus_handle(cx), cx);
        view
    });
    wait(cx, "the card", |cx| {
        open_row(&view, cx) == Some(Selected::Decision("bead-a".into()))
            && has_bead(&view, cx, "bead-a")
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("2");
    assert_eq!(typed(&view, cx), "");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
}

/// Put Aside sends no words, so it keeps the ones that were typed: with the
/// ask they were typed on, on its card under Put Aside, and never on the next
/// question's.
#[gpui::test]
fn put_aside_keeps_the_words_typed_on_the_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let ask = current_ask_of(&view, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("half an answer");
    assert_eq!(typed(&view, cx), "half an answer");
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    let open = queue["result"]["open"].as_array_mut().unwrap();
    let at = open.iter().position(|held| held["ask"] == ask).unwrap();
    let mut aside = open.remove(at);
    aside["state"] = json!("put aside");
    aside["return_at"] = json!("2099-10-10T18:00:00Z");
    queue["result"]["decided"] = json!([aside]);
    yard.answer("UserAsks", &queue.to_string());
    yard.answer("DeferAsk", "{}");
    view.update(cx, |v, cx| v.later_now(cx));
    wait(cx, "the next card", |cx| current_ask_of(&view, cx) != ask);
    assert_eq!(typed(&view, cx), "");
    view.read_with(cx, |v, _| {
        assert_eq!(v.ask_words[&("bead-a".to_string(), ask)], "half an answer")
    });
    // Its card, by the toast's Show or its row, has them in its field again.
    click_on(cx, "toast show");
    wait(cx, "the ask put aside", |cx| {
        open_row(&view, cx) == Some(Selected::Decided("bead-a".into(), ask))
    });
    assert_eq!(typed(&view, cx), "half an answer");
}

/// A note half typed for one move does not go with another: the bead was moved
/// on by somebody else, and its new stage offers one move, which Return does
/// not make until the person picks it. The note stays in view, and with the
/// bead where its card is left meanwhile.
#[gpui::test]
fn a_note_goes_with_no_move_of_a_stage_somebody_moved_the_bead_to(cx: &mut TestAppContext) {
    for left in [false, true] {
        let yard = Yard::start();
        a_yard_with_parked_beads(&yard);
        let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
        cx.simulate_resize(gpui::size(px(1280.), px(860.)));
        to_decisions(&view, cx);
        wait(cx, "the parked bead", |cx| drawn(cx, "decide row bead-p"));
        click_on(cx, "decide row bead-p");
        wait(cx, "its moves", |cx| drawn(cx, "decide move bead-p 2"));
        cx.simulate_keystrokes("2 i");
        cx.simulate_input("the fares are missing");
        if left {
            click_on(cx, "decide row bead-q");
            wait(cx, "the other bead", |cx| {
                open_row(&view, cx) == Some(Selected::Waiting("bead-q".into()))
            });
            assert_eq!(typed(&view, cx), "");
        }
        let mut board: Value = serde_json::from_str(&parked_board()).unwrap();
        let row = &mut board["result"][0];
        (row["stage"], row["revision"]) = (json!("draft"), json!("rev-p2"));
        row["actions"] = json!([{"kind": "advance", "label": "Close it", "to": "closed"}]);
        yard.answer("Waiting", &board.to_string());
        view.update(cx, |v, cx| v.run(vec![Effect::Waiting], cx));
        wait(cx, "the new stage", |cx| {
            view.read_with(cx, |v, _| {
                let model = v.model.as_ref().unwrap();
                let detail = model.waiting_detail("bead-p", &chrono::Utc::now());
                detail.unwrap().moves.len() == 1
            })
        });
        if left {
            click_on(cx, "decide row bead-p");
            wait(cx, "its card", |cx| {
                open_row(&view, cx) == Some(Selected::Waiting("bead-p".into()))
            });
            cx.simulate_keystrokes("i");
        }
        assert_eq!(typed(&view, cx), "the fares are missing");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(yard.asked("MoveBead").is_empty(), "left: {left}");
        assert_eq!(notice(&view, cx), super::super::waiting::PICK_A_MOVE);
        assert_eq!(typed(&view, cx), "the fares are missing");
        // Esc, which takes the note away, picks no move, and the note it
        // gives back goes with none.
        cx.simulate_keystrokes("escape escape");
        assert_eq!(typed(&view, cx), "");
        let undone = view.update_in(cx, |v, window, cx| {
            v.press_notice_act(window, cx);
            v.line.read(cx).value().to_string()
        });
        assert_eq!(undone, "the fares are missing");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(yard.asked("MoveBead").is_empty(), "left: {left}");
        assert_eq!(notice(&view, cx), super::super::waiting::PICK_A_MOVE);

        cx.simulate_keystrokes("1 enter");
        wait(cx, "the move", |_| !yard.asked("MoveBead").is_empty());
        assert_eq!(yard.asked("MoveBead")[0]["revision"], json!("rev-p2"));
    }
}

/// The person's own move got no reply and was made all the same: the bead
/// stands in its next stage with the note still in the line, and Return, made
/// again, does not send it with the one move of that stage.
#[gpui::test]
fn a_move_whose_reply_was_lost_does_not_become_the_next(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    wait(cx, "the parked bead", |cx| drawn(cx, "decide row bead-q"));
    click_on(cx, "decide row bead-q");
    wait(cx, "its move", |cx| drawn(cx, "decide move bead-q 1"));
    cx.simulate_keystrokes("i");
    cx.simulate_input("the fares are checked");
    let mut board: Value = serde_json::from_str(&parked_board()).unwrap();
    let row = &mut board["result"][1];
    (row["stage"], row["revision"]) = (json!("build"), json!("rev-q2"));
    row["actions"] = json!([{"kind": "advance", "label": "Close it", "to": "closed"}]);
    yard.answer("Waiting", &board.to_string());
    yard.answer_nothing("MoveBead");
    cx.simulate_keystrokes("enter");
    wait(cx, "what became of it", |cx| {
        view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            let detail = model.waiting_detail("bead-q", &chrono::Utc::now());
            detail.is_some_and(|d| d.line.contains("build")) && v.moving.is_empty()
        })
    });
    assert_eq!(typed(&view, cx), "the fares are checked");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(yard.asked("MoveBead").len(), 1);
    assert_eq!(notice(&view, cx), super::super::waiting::PICK_A_MOVE);
}

/// The same by every way to the moves: on the bead's own page, with the yard
/// lost and found, and with another yard shown meanwhile. The note is in the
/// line again, and Return sends it with no move of the new stage.
#[gpui::test]
fn a_note_waits_for_its_own_move_by_every_way_back_to_it(cx: &mut TestAppContext) {
    for way in ["page", "lost", "another yard"] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        a_yard_with_parked_beads(&near);
        a_second_yard_of_jo(&second);
        let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
        cx.simulate_resize(gpui::size(px(1280.), px(860.)));
        to_decisions(&view, cx);
        wait(cx, "the parked bead", |cx| drawn(cx, "decide row bead-p"));
        click_on(cx, "decide row bead-p");
        wait(cx, "its moves", |cx| drawn(cx, "decide move bead-p 2"));
        if way == "page" {
            let page = Selected::Bead("bead-p".into());
            view.update_in(cx, |v, window, cx| v.select(page, window, cx));
            wait(cx, "its page", |cx| drawn(cx, "waiting move bead-p 2"));
        }
        cx.simulate_keystrokes("2 i");
        cx.simulate_input("the fares are missing");
        let mut board: Value = serde_json::from_str(&parked_board()).unwrap();
        let row = &mut board["result"][0];
        (row["stage"], row["revision"]) = (json!("draft"), json!("rev-p2"));
        row["actions"] = json!([{"kind": "advance", "label": "Close it", "to": "closed"}]);
        near.answer("Waiting", &board.to_string());
        match way {
            "page" => view.update(cx, |v, cx| v.run(vec![Effect::Waiting], cx)),
            "lost" => {
                let state = session::load(&near.client(), "jo").unwrap();
                view.update(cx, |v, cx| {
                    v.down = Some("away".into());
                    v.told(Update::Up(Box::new(state)), cx);
                });
            }
            _ => {
                view.update(cx, |v, cx| {
                    v.show("second home", true, cx);
                    let session = v.held["this machine"].session;
                    v.run_in(session, vec![Effect::Waiting], cx);
                });
                wait(cx, "the new stage there", |cx| {
                    view.read_with(cx, |v, _| {
                        let held = v.held["this machine"].model.as_ref().unwrap();
                        let detail = held.waiting_detail("bead-p", &chrono::Utc::now());
                        detail.unwrap().moves.len() == 1
                    })
                });
                assert_eq!(typed(&view, cx), "");
                view.update(cx, |v, cx| v.show("this machine", true, cx));
            }
        }
        wait(cx, "the new stage", |cx| {
            view.read_with(cx, |v, _| {
                let model = v.model.as_ref().unwrap();
                let detail = model.waiting_detail("bead-p", &chrono::Utc::now());
                detail.unwrap().moves.len() == 1
            })
        });
        assert_eq!(typed(&view, cx), "the fares are missing", "{way}");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(near.asked("MoveBead").is_empty(), "{way}");
        assert_eq!(notice(&view, cx), super::super::waiting::PICK_A_MOVE);
    }
}

/// The note of a bead's page can be kept and not in the line, while its moves
/// are read: left so, it is still a note for the move it was written for.
#[gpui::test]
fn a_note_that_is_not_in_the_line_keeps_its_move(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_decisions(&view, cx);
    wait(cx, "the parked bead", |cx| drawn(cx, "decide row bead-q"));
    view.update(cx, |v, _| {
        let picked = |v: &Footplate| v.model.as_ref().unwrap().picked_move("bead-q");
        let row = |stage: &str| crate::api::Parked {
            bead: "bead-q".into(),
            stage: stage.into(),
            actions: vec![crate::api::Move::default()],
            ..crate::api::Parked::default()
        };
        for (note, stands) in [("", Some(1)), ("the fares are missing", None)] {
            v.model.as_mut().unwrap().waiting(vec![row("siding")]);
            v.model.as_mut().unwrap().forget_move("bead-q");
            v.ask_words.insert(("bead-q".into(), 0), note.into());
            v.keep_noted_move("bead-q", "");
            assert_eq!(picked(v), Some(1));
            v.model.as_mut().unwrap().waiting(vec![row("draft")]);
            assert_eq!(picked(v), stands, "{note}");
        }
    });
}

/// A parked bead's move goes on one press, and the next bead stands in its
/// place with the same buttons: a toast says which bead moved and how, with
/// the way to it.
#[gpui::test]
fn a_move_says_which_bead_it_moved(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    to_decisions(&view, cx);
    wait(cx, "the parked bead", |cx| drawn(cx, "decide row bead-p"));
    click_on(cx, "decide row bead-p");
    wait(cx, "its moves", |cx| drawn(cx, "decide move bead-p 2"));
    let label = view.read_with(cx, |v, _| {
        let detail = v.model.as_ref().unwrap();
        let detail = detail.waiting_detail("bead-p", &chrono::Utc::now());
        detail.unwrap().moves[0].label.clone()
    });
    click_on(cx, "decide move bead-p 1");
    let said = format!("{label} · Release the autumn timetable");
    wait(cx, "the toast", |cx| notice(&view, cx) == said);
    assert_eq!(
        open_row(&view, cx),
        Some(Selected::Waiting("bead-q".into()))
    );
    click_on(cx, "toast show");
    wait(cx, "the bead", |cx| {
        open_row(&view, cx) == Some(Selected::Bead("bead-p".into()))
    });
}

/// A weighty card's button waits for the number it asks for: a press before
/// it is no fault, the key says what is missing, and the button lights with
/// the number.
#[gpui::test]
fn a_weighty_card_s_button_waits_for_its_number(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_run_ask(&yard, &file, cx);
    unlock_as(&view, cx, false, false);
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    wait(cx, "the card", |cx| drawn(cx, "approve bead-s 7"));
    cx.simulate_keystrokes("i");
    for typed in ["", "8"] {
        cx.simulate_input(typed);
        click_on(cx, "approve bead-s 7");
        cx.run_until_parked();
        assert_eq!(notice(&view, cx), "", "{typed}");
        assert!(yard.asked("ApproveAsk").is_empty(), "{typed}");
    }
    cx.simulate_keystrokes("secondary-enter");
    cx.run_until_parked();
    assert_eq!(
        notice(&view, cx),
        "Ask 7's number was not typed back, so nothing was done"
    );
    cx.simulate_keystrokes("backspace");
    cx.simulate_input("7");
    click_on(cx, "approve bead-s 7");
    wait(cx, "the approval", |_| {
        yard.asked("ApproveAsk") == [weighed_approval(&yard)]
    });
}

/// A row's menu puts aside a question that is not the open one: what is typed
/// on the open card stays in its line, and goes with no other ask.
#[gpui::test]
fn put_aside_from_a_row_leaves_the_open_card_its_words(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("half an answer");
    let other = view.read_with(cx, |v, _| {
        let cards = v.model.as_ref().unwrap().decide_cards();
        cards.into_iter().find(|card| card.ask == Some(5)).unwrap()
    });
    waiting_without(&yard, &[5]);
    view.update(cx, |v, cx| v.decide_menu_act(&other, "aside", cx));
    wait(cx, "put aside", |cx| notice(&view, cx) == "Put aside");
    assert_eq!(yard.asked("DeferAsk")[0]["ask"], json!(5));
    assert_eq!(current_ask_of(&view, cx), 3);
    assert_eq!(typed(&view, cx), "half an answer");
    view.read_with(cx, |v, _| {
        let kept = v.ask_words.get(&("bead-a".to_string(), 5));
        assert!(kept.is_none_or(String::is_empty), "{kept:?}");
    });
}

/// The yard takes away the question a sentence is being typed on, and the
/// bead's next one stands in its place: the words stay with their own, and
/// the rest of the sentence, its Return with it, answers nothing until the
/// typing has stopped for a moment.
#[gpui::test]
fn a_sentence_typed_over_a_new_card_does_not_answer_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let clock = hold_cards(&view, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("not before");
    waiting_without(&yard, &[3]);
    yard.emit(&noted_on_the_links(21));
    wait(cx, "the next card", |cx| current_ask_of(&view, cx) == 4);
    assert_eq!(typed(&view, cx), "");
    view.read_with(cx, |v, _| {
        assert_eq!(v.ask_words[&("bead-a".to_string(), 3)], "not before")
    });
    for letter in [" ", "F", "r", "i"] {
        later(&clock, 300);
        cx.simulate_input(letter);
    }
    later(&clock, 300);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(yard.asked("AnswerAsk").is_empty());
    assert_eq!(typed(&view, cx), " Fri");
    later(&clock, 600);
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
}

/// A command's card has no line, so the sentence goes on over the window: no
/// letter of it puts the command aside or asks for a decline.
#[cfg(unix)]
#[gpui::test]
fn no_letter_of_a_sentence_acts_on_a_command_that_opened_under_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    let (view, cx) = opened_on_a_run_ask(&yard, &file, cx);
    yard.answer("DeferAsk", "{}");
    let clock = hold_cards(&view, cx);
    view.update(cx, |v, cx| v.card_turns(None, cx));
    for letter in [
        "n", "o", "w", "space", "t", "h", "e", "space", "b", "o", "x",
    ] {
        later(&clock, 300);
        cx.simulate_keystrokes(letter);
    }
    later(&clock, 300);
    cx.simulate_keystrokes("d");
    cx.run_until_parked();
    assert!(yard.asked("DeferAsk").is_empty());
    assert!(view.read_with(cx, |v, _| v.declining().is_none()));
    later(&clock, 600);
    cx.simulate_keystrokes("x");
    wait(cx, "put aside", |_| !yard.asked("DeferAsk").is_empty());
}

/// The words of an answer the yard refuses are back with their own question,
/// in its line where it is open and never in the line of the card the person
/// went on to, over which the window says what was refused.
#[gpui::test]
fn refused_words_come_back_to_their_own_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    yard.answer(
        "AnswerAsk",
        r#"{"error": {"code": "refused", "message": "it is closed"}}"#,
    );
    cx.simulate_keystrokes("1 i");
    cx.simulate_input("after lunch");
    // The person goes on before the yard has answered: no turn runs the call
    // between the two.
    view.update_in(cx, |v, window, cx| v.decide(window, cx));
    view.update(cx, |v, cx| v.step_decide(1, cx));
    assert_eq!(current_ask_of(&view, cx), 4);
    wait(cx, "the refusal", |cx| {
        view.read_with(cx, |v, _| {
            v.refused.contains_key(&("bead-a".to_string(), 3))
        })
    });
    assert_eq!(typed(&view, cx), "");
    let said = notice(&view, cx);
    assert!(said.starts_with("ask 3 on bead-a: not answered"), "{said}");
    cx.simulate_keystrokes("up");
    assert_eq!(current_ask_of(&view, cx), 3);
    assert_eq!(typed(&view, cx), "after lunch");
}

/// A card that a pane filed, or an answer's Show, opens once the yard's read
/// has it: what is pressed as it comes is not for it.
#[gpui::test]
fn a_card_that_opens_with_a_read_is_held(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Providers", &steps_answer(json!({"installed": false})));
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([]), json!([]), json!([]), json!([])),
    );
    yard.answer("Groups", &groups_answer());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the providers read", |cx| {
        providers_of(&view, cx).is_some() && status_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    wait(cx, "the row", |cx| drawn(cx, "providers step codex"));
    let clock = hold_cards(&view, cx);
    yard.file_step("codex", "yard-providers", 100);
    // Beside one it asked before, which is the bead's current one.
    yard.answer("UserAsks", &journal_asks(&[99, 100]));
    click_on(cx, "providers step codex");
    wait(cx, "the card open in Decide", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().current_ask() == Some(("yard-providers".into(), 100))
        })
    });
    assert!(view.update(cx, |v, _| v.card_held()));
    later(&clock, 600);
    assert!(!view.update(cx, |v, _| v.card_held()));
}

/// So is an answered ask that a notice's Show waited for the history to hold.
#[gpui::test]
fn an_answer_that_opens_with_the_history_is_held(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let clock = hold_cards(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.open_answer("bead-d".into(), 13, window, cx)
    });
    assert!(view.read_with(cx, |v, _| v.answer_wanted.is_some()));
    let queue = queue_of(&asks_three(), &asks_decided(1, "Switch to attention"));
    yard.answer("UserAsks", &queue);
    yard.answer("Bead", &bead_decided());
    let whole = vec![Effect::Asks(crate::model::Width::Whole)];
    view.update(cx, |v, cx| v.run(whole, cx));
    wait(cx, "the answer open", |cx| {
        open_row(&view, cx) == Some(Selected::Decided("bead-d".into(), 13))
            && has_bead(&view, cx, "bead-d")
    });
    later(&clock, 300);
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    cx.run_until_parked();
    assert!(yard.asked("AnswerAsk").is_empty());
    later(&clock, 600);
    cx.simulate_keystrokes("enter");
    wait(cx, "the early answer", |_| {
        !yard.asked("AnswerAsk").is_empty()
    });
}

/// Another yard opens on a question: the keys are on its card, as where the
/// window starts on one, so that the first digit picks.
#[gpui::test]
fn a_yard_that_opens_on_a_question_picks_with_the_first_digit(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_yard_of_jo(&second);
    second.answer("UserAsks", &asks_three());
    second.answer("Bead", &bead_three());
    let file = two_yards(dir.path(), &second);
    let kept = Settings::read(&file).with_mode("second home", Mode::Decisions);
    kept.write(&file).unwrap();
    let (view, cx) = watched(&near, &file, session::WATCH, cx);
    wait(cx, "the first yard", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
    });
    wait(cx, "the second yard's questions", |cx| {
        view.read_with(cx, |v, _| {
            let held = v.held.get("second home").and_then(|h| h.model.as_ref());
            held.is_some_and(|m| m.decide_cards().len() == 3)
        })
    });
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the card", |cx| {
        open_row(&view, cx) == Some(Selected::Decision("bead-a".into()))
            && has_bead(&view, cx, "bead-a")
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("2");
    assert_eq!(typed(&view, cx), "");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
}

/// An arrow that is kept down walks the cards on as the system repeats it:
/// the person opens each of them, and holds no key of theirs.
#[gpui::test]
fn a_held_arrow_walks_the_cards(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    hold_cards(&view, cx);
    cx.simulate_keystrokes("down down");
    assert_eq!(current_ask_of(&view, cx), 5);
    cx.simulate_keystrokes("up up");
    assert_eq!(current_ask_of(&view, cx), 3);
}

/// Two beads with one question each, asks 3 and 9, and the bead of ask 9 as
/// the yard reads it: `dealt`, what became of it on the phone.
fn one_question_each(yard: &Yard, dealt: Option<&str>) {
    a_yard_of_jo(yard);
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    let mut asked = json!({"bead": "bead-b", "bead_title": "Name the train", "topic": "",
        "ask": 9, "question": "Move the links now?", "asker": "yardmaster",
        "since": "2026-10-10T12:00:00Z"});
    let open = queue["result"]["open"].as_array_mut().unwrap();
    open.truncate(1);
    let state = match dealt {
        Some("answered") => {
            json!({"state": "answered", "option": 2, "option_label": "After Friday"})
        }
        Some(state) => json!({ "state": state }),
        None => json!({}),
    };
    match dealt {
        Some(_) => {
            for (name, value) in state.as_object().unwrap() {
                asked[name] = value.clone();
            }
            queue["result"]["decided"] = json!([asked]);
        }
        None => open.push(asked),
    }
    serves_open_asks(yard, &queue.to_string());
    yard.answer("Bead", &bead_three());
    let ask = default_ask(9, state);
    let bead = json!({"result": {"id": "bead-b", "title": "Name the train", "body": "",
        "stage": "decide", "labels": [], "notes": [], "asks": [ask]}});
    yard.answer_for("Bead", "bead", "bead-b", &bead.to_string());
    yard.answer("AnswerAsk", "{}");
}

/// The window on the one question of bead-b, the keys in the window.
fn on_the_only_question<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    one_question_each(yard, None);
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    wait(cx, "the rows", |cx| drawn(cx, "decide row bead-b 9"));
    click_on(cx, "decide row bead-b 9");
    wait(cx, "the card", |cx| {
        has_bead(&view, cx, "bead-a") && has_bead(&view, cx, "bead-b")
    });
    assert_eq!(current_ask_of(&view, cx), 9);
    (view, cx)
}

/// The one question of a bead is answered on the phone while an answer is
/// being typed on it here, or while the yard is away: another bead's opens in
/// its place with an empty line, and the words stay with their own. The notice
/// says so, and its Show opens that card, which has them again for another
/// pick. A question that was taken back takes none, and shows them.
#[gpui::test]
fn words_typed_on_a_question_answered_elsewhere_stay_with_it(cx: &mut TestAppContext) {
    for (away, dealt) in [
        (false, "answered"),
        (true, "answered"),
        (false, "taken back"),
    ] {
        let yard = Yard::start();
        let (view, cx) = on_the_only_question(&yard, cx);
        cx.simulate_keystrokes("i");
        cx.simulate_input("not before");
        one_question_each(&yard, Some(dealt));
        match away {
            false => yard.emit(&noted_on_the_links(21)),
            true => {
                let state = session::load(&yard.client(), "jo").unwrap();
                view.update(cx, |v, cx| {
                    v.down = Some("away".into());
                    v.told(Update::Up(Box::new(state)), cx);
                });
            }
        }
        wait(cx, "the next card", |cx| {
            open_row(&view, cx) == Some(Selected::Decision("bead-a".into()))
        });
        assert_eq!(typed(&view, cx), "");
        view.read_with(cx, |v, _| {
            assert_eq!(v.ask_words[&("bead-b".to_string(), 9)], "not before")
        });
        assert!(notice(&view, cx).contains("kept with it"));
        assert_eq!(offered(&view, cx), show("bead-b", 9));
        click_on(cx, "toast show");
        // Its card takes words again, or shows those it has.
        let (line, words) = ("words bead-b 9", "unsent bead-b 9");
        let has = if dealt == "answered" { line } else { words };
        wait(cx, "its card's words", |cx| drawn(cx, has));
        assert!(!drawn(cx, line) || !drawn(cx, words));
        assert_eq!(typed(&view, cx), "not before");
    }
}

/// An answer that got no reply did not go: the question was dealt with
/// another way meanwhile. Its card gives way to the next as the queue says so,
/// so the window says where the words are, as for words that were never sent.
/// The same where the yard was lost with the answer and found again, by
/// whichever read says it first.
#[gpui::test]
fn words_of_an_answer_that_was_not_the_one_taken_are_told_of(cx: &mut TestAppContext) {
    let no_such = r#"{"error": {"code": "error", "message": "no such method UserOpenAsks"}}"#;
    for (away, dealt) in [
        (false, "answered"),
        (false, "taken back"),
        (false, "declined"),
        (true, "answered"),
        (true, "taken back"),
    ] {
        let yard = Yard::start();
        let (view, cx) = on_the_only_question(&yard, cx);
        cx.simulate_keystrokes("1 i");
        cx.simulate_input("not before May");
        one_question_each(&yard, Some(dealt));
        yard.answer_nothing("AnswerAsk");
        match away {
            false => cx.simulate_keystrokes("enter"),
            true => {
                // The state of a yard this old carries the history itself.
                yard.answer("UserOpenAsks", no_such);
                view.update_in(cx, |v, window, cx| {
                    v.decide(window, cx);
                    v.down = Some("away".into());
                });
                wait(cx, "the words back", |cx| {
                    typed(&view, cx) == "not before May"
                });
                let state = session::load(&yard.client(), "jo").unwrap();
                view.update(cx, |v, cx| v.told(Update::Up(Box::new(state)), cx));
            }
        }
        wait(cx, "the notice", |cx| {
            notice(&view, cx).contains("kept with it")
        });
        assert_eq!(
            open_row(&view, cx),
            Some(Selected::Decision("bead-a".into()))
        );
        assert_eq!(typed(&view, cx), "");
        assert_eq!(offered(&view, cx), show("bead-b", 9));
        assert_eq!(yard.asked("AnswerAsk").len(), 1);
        view.read_with(cx, |v, _| {
            assert_eq!(v.ask_words[&("bead-b".to_string(), 9)], "not before May")
        });
    }
}

/// The question the words are typed on is answered on the phone while another
/// yard shows: back in this one, on the next card, the window says so and
/// where they are. The same for its card on the bead's page, and for an answer
/// that got no reply before the yard was left.
#[gpui::test]
fn words_on_a_question_answered_while_another_yard_showed_are_told_of(cx: &mut TestAppContext) {
    for (page, sent) in [(false, false), (true, false), (false, true), (true, true)] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        one_question_each(&near, None);
        a_second_yard_of_jo(&second);
        let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
        cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
        to_decisions(&view, cx);
        wait(cx, "the rows", |cx| drawn(cx, "decide row bead-b 9"));
        click_on(cx, "decide row bead-b 9");
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-b"));
        match page {
            true => {
                let bead = Selected::Bead("bead-b".into());
                view.update_in(cx, |v, window, cx| v.select(bead, window, cx));
                wait(cx, "its card there", |cx| drawn(cx, "words bead-b 9"));
                click_on(cx, "words bead-b 9");
            }
            false => cx.simulate_keystrokes("1 i"),
        }
        cx.simulate_input("not before May");
        if sent && page {
            click_on(cx, "pick bead-b 9 1");
            view.update(cx, |v, cx| v.answer_inline("bead-b".into(), 9, cx));
        } else if sent {
            view.update_in(cx, |v, window, cx| v.decide(window, cx));
        }
        view.update(cx, |v, cx| v.show("second home", true, cx));
        one_question_each(&near, Some("answered"));
        near.answer_nothing("AnswerAsk");
        near.emit(&noted_on_the_links(21));
        wait(cx, "the answer there", |cx| {
            view.read_with(cx, |v, _| {
                let held = v.held["this machine"].model.as_ref().unwrap();
                !held.asks_still("bead-b", 9) && !held.unsettled("bead-b", 9)
            })
        });
        assert_eq!(notice(&view, cx), "");
        view.update(cx, |v, cx| v.show("this machine", true, cx));
        wait(cx, "the notice", |cx| {
            notice(&view, cx).contains("kept with it")
        });
        assert_eq!(offered(&view, cx), show("bead-b", 9));
        assert_eq!(typed(&view, cx), "");
        view.read_with(cx, |v, _| {
            assert_eq!(v.ask_words[&("bead-b".to_string(), 9)], "not before May")
        });
        // Said once: the yard shown again another time says nothing of it.
        view.update(cx, |v, cx| {
            v.show("second home", true, cx);
            v.show("this machine", true, cx);
        });
        cx.run_until_parked();
        assert_eq!(notice(&view, cx), "");
    }
}

/// The window that left this machine's yard for the second one with words typed
/// on the question of bead-b, which is answered on the phone meanwhile. Where
/// `sent`, the question of bead-a was answered here right before.
fn left_with_words<'a>(
    dir: &std::path::Path,
    (near, second): (&Yard, &Yard),
    sent: bool,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    one_question_each(near, None);
    a_second_yard_of_jo(second);
    let (view, cx) = opened_on_two_yards(dir, (near, second), &Told::new(), false, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    to_decisions(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Decision("bead-a".into()), window, cx)
    });
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    view.update_in(cx, |v, window, cx| {
        if sent {
            v.pick(1, cx);
            v.decide(window, cx);
        }
        v.select(Selected::Decision("bead-b".into()), window, cx);
        v.set_line_in_window("not before May".to_string(), Some(window), cx);
        v.set(v.settings.clone().opening("second home"), cx);
        v.reopen(cx);
        assert_eq!(v.yard, "second home");
    });
    one_question_each(near, Some("answered"));
    near.emit(&noted_on_the_links(21));
    wait(cx, "the answer there", |cx| {
        view.read_with(cx, |v, _| {
            let held = v.held[settings::HERE].model.as_ref().unwrap();
            !held.asks_still("bead-b", 9) && held.sending("bead-a", 3).is_none()
        })
    });
    (view, cx)
}

/// Two things end while another yard shows: an answer given here, or something
/// that went wrong, and the question that words are typed on. What the yard said
/// of the first stands as it shows again, and where the words are is said once
/// that is gone: after its time, closed, or left behind for the other yard.
#[gpui::test]
fn what_a_yard_had_to_say_stands_before_where_the_words_are(cx: &mut TestAppContext) {
    for (fault, left) in [(false, false), (true, false), (true, true)] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        let (view, cx) = left_with_words(dir.path(), (&near, &second), !fault, cx);
        let first = match fault {
            false => "Answered: Move them now",
            true => "The page was not kept.",
        };
        view.update(cx, |v, cx| {
            if fault {
                v.notice_in(v.held[settings::HERE].session, first.to_string(), cx);
            }
            v.show(settings::HERE, true, cx);
        });
        cx.run_until_parked();
        assert_eq!(notice(&view, cx), first);
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(7));
        cx.run_until_parked();
        if fault {
            assert_eq!(notice(&view, cx), first, "it waits to be closed");
            match left {
                false => click_on(cx, "toast close"),
                true => view.update(cx, |v, cx| {
                    v.show("second home", true, cx);
                    v.show(settings::HERE, true, cx);
                }),
            }
        }
        cx.run_until_parked();
        assert_eq!(notice(&view, cx), super::super::asks::WORDS_KEPT);
        assert_eq!(offered(&view, cx), show("bead-b", 9));
        // Said once.
        view.update(cx, |v, cx| v.notice(String::new(), cx));
        cx.run_until_parked();
        assert_eq!(notice(&view, cx), "");
    }
}

/// The question is open still as its yard shows again, under something that
/// went wrong there and stands: answered on the phone then, with the words in
/// the line, it is told of at once, and not a second time when that is gone.
#[gpui::test]
fn words_told_of_at_once_are_not_told_of_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    one_question_each(&near, None);
    a_second_yard_of_jo(&second);
    let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
    to_decisions(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Decision("bead-b".into()), window, cx);
    });
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-b"));
    view.update_in(cx, |v, window, cx| {
        v.set_line_in_window("not before May".to_string(), Some(window), cx);
        v.show("second home", true, cx);
        let session = v.held[settings::HERE].session;
        v.notice_in(session, "The page was not kept.".into(), cx);
        v.show(settings::HERE, true, cx);
    });
    cx.run_until_parked();
    assert_eq!(notice(&view, cx), "The page was not kept.");
    assert_eq!(typed(&view, cx), "not before May");
    one_question_each(&near, Some("answered"));
    near.emit(&noted_on_the_links(21));
    wait(cx, "where the words are", |cx| {
        notice(&view, cx) == super::super::asks::WORDS_KEPT
    });
    cx.run_until_parked();
    view.update(cx, |v, cx| v.notice(String::new(), cx));
    cx.run_until_parked();
    assert_eq!(notice(&view, cx), "");
}

/// Two answers given here did not count, since both questions were answered on
/// the phone while another yard showed: each has its notice, the second once the
/// first is gone, and none where the person has opened its words by then.
#[gpui::test]
fn words_on_two_questions_are_told_of_one_after_the_other(cx: &mut TestAppContext) {
    for opened in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        one_question_each(&near, None);
        a_second_yard_of_jo(&second);
        let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
        cx.simulate_resize(gpui::size(px(1280.), px(1600.)));
        to_decisions(&view, cx);
        let asks = [("bead-a", 3), ("bead-b", 9)];
        for (bead, _) in asks {
            view.update_in(cx, |v, window, cx| {
                v.select(Selected::Decision(bead.into()), window, cx)
            });
            wait(cx, "the card", |cx| has_bead(&view, cx, bead));
        }
        near.answer_nothing("AnswerAsk");
        for (bead, _) in asks {
            view.update_in(cx, |v, window, cx| {
                v.select(Selected::Decision(bead.into()), window, cx);
                v.pick(1, cx);
                v.set_line_in_window(format!("words on {bead}"), Some(window), cx);
                v.decide(window, cx);
            });
        }
        view.update(cx, |v, cx| v.show("second home", true, cx));
        let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
        queue["result"]["decided"] = asks
            .map(|(bead, ask)| {
                json!({"bead": bead, "bead_title": "", "topic": "", "ask": ask, "question": "",
                    "asker": "yardmaster", "since": "2026-10-10T12:00:00Z",
                    "state": "answered", "option": 2, "option_label": "After Friday"})
            })
            .into_iter()
            .collect();
        queue["result"]["open"] = json!([]);
        serves_open_asks(&near, &queue.to_string());
        near.emit(&noted_on_the_links(21));
        wait(cx, "both settled", |cx| {
            view.read_with(cx, |v, _| {
                let held = v.held[settings::HERE].model.as_ref().unwrap();
                (asks.iter()).all(|(bead, ask)| {
                    !held.asks_still(bead, *ask) && held.sending(bead, *ask).is_none()
                })
            })
        });
        view.update(cx, |v, cx| v.show(settings::HERE, true, cx));
        wait(cx, "the first", |cx| {
            notice(&view, cx).contains("kept with it")
        });
        let first = offered(&view, cx);
        let other = asks
            .into_iter()
            .find(|(bead, ask)| show(bead, *ask) != first);
        let other = other.unwrap();
        if opened {
            open_decided(&view, cx, other.0, other.1);
            assert_eq!(typed(&view, cx), format!("words on {}", other.0));
        }
        view.update(cx, |v, cx| v.notice(String::new(), cx));
        cx.run_until_parked();
        assert_eq!(
            offered(&view, cx),
            (!opened).then(|| show(other.0, other.1)).flatten()
        );
        view.update(cx, |v, cx| v.notice(String::new(), cx));
        cx.run_until_parked();
        assert_eq!(notice(&view, cx), "");
    }
}

/// A yard that is away as it shows says nothing of the words until it is read
/// again: the question may be open once more, and there is nothing to say then.
#[gpui::test]
fn where_the_words_are_waits_for_a_yard_that_is_away(cx: &mut TestAppContext) {
    for again in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        let (view, cx) = left_with_words(dir.path(), (&near, &second), false, cx);
        view.update(cx, |v, cx| {
            let held = v.held.get_mut(settings::HERE).unwrap();
            held.down = Some("away".into());
            v.show(settings::HERE, true, cx);
        });
        cx.run_until_parked();
        assert_eq!(notice(&view, cx), "");
        if again {
            one_question_each(&near, None);
        }
        let state = session::load(&near.client(), "jo").unwrap();
        view.update(cx, |v, cx| v.told(Update::Up(Box::new(state)), cx));
        cx.run_until_parked();
        assert_eq!(notice(&view, cx).contains("kept with it"), !again);
        assert_eq!(
            offered(&view, cx),
            (!again).then(|| show("bead-b", 9)).flatten()
        );
    }
}

/// What is to be said of the words goes with their yard: under the name it is
/// given meanwhile, and to nobody where it is removed. The yard that shows until
/// then says nothing of it.
#[gpui::test]
fn where_the_words_are_is_said_in_their_own_yard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let (view, cx) = left_with_words(dir.path(), (&near, &second), false, cx);
    assert_eq!(notice(&view, cx), "");
    view.update_in(cx, |v, window, cx| {
        v.adding = Some(Adding::Rename(settings::HERE.into()));
        (v.yard_name).update(cx, |field, cx| field.set_value("workshop", window, cx));
        v.rename_yard(cx);
        assert_eq!(v.yard_said, None);
    });
    cx.run_until_parked();
    assert_eq!(notice(&view, cx), "");
    view.update(cx, |v, cx| v.show("workshop", true, cx));
    cx.run_until_parked();
    assert_eq!(notice(&view, cx), super::super::asks::WORDS_KEPT);
    assert_eq!(offered(&view, cx), show("bead-b", 9));

    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    let cx = &mut cx.cx.clone();
    let (view, cx) = left_with_words(dir.path(), (&near, &second), false, cx);
    view.update(cx, |v, cx| {
        assert!(v.typed_on.contains_key(settings::HERE));
        v.remove_yard(settings::HERE, cx);
        assert!(!v.typed_on.contains_key(settings::HERE));
    });
}

/// Put Aside keeps all that was typed on the card: what was there as it was
/// pressed, and what was typed on until the yard said that it had taken it, or
/// its queue did where its answer was lost.
#[gpui::test]
fn put_aside_keeps_what_is_typed_on_as_it_goes(cx: &mut TestAppContext) {
    for lost in [false, true] {
        let yard = Yard::start();
        let (view, cx) = on_a_card(&yard, cx);
        cx.simulate_keystrokes("i");
        cx.simulate_input("not before May");
        let aside = json!({"state": "put aside", "return_at": "2099-10-10T18:00:00Z"});
        if !lost {
            yard.answer("UserAsks", &links_queue_after(3, aside.clone()));
        }
        view.update(cx, |v, cx| {
            v.later_now(cx);
            if lost {
                v.down = Some("away".into());
            }
        });
        if lost {
            // The words are back meanwhile, and typed on.
            yard.answer_nothing("DeferAsk");
            wait(cx, "the words back", |cx| {
                typed(&view, cx) == "not before May"
            });
        }
        view.update(cx, |v, cx| {
            let line = v.line.read(cx).value().to_string();
            v.set_line(crate::draft::rejoin(line, "or June".into()), cx);
        });
        if lost {
            yard.answer("UserAsks", &links_queue_after(3, aside));
            let state = session::load(&yard.client(), "jo").unwrap();
            view.update(cx, |v, cx| v.told(Update::Up(Box::new(state)), cx));
        }
        wait(cx, "the next card", |cx| {
            current_ask_of(&view, cx) == 4 && sending_of(&view, cx, "bead-a", 3).is_none()
        });
        assert_eq!(typed(&view, cx), "", "lost: {lost}");
        open_decided(&view, cx, "bead-a", 3);
        assert_eq!(typed(&view, cx), "not before May or June", "lost: {lost}");
        assert_eq!(yard.asked("DeferAsk").len(), 1);
    }
}

/// Put Aside went out as the yard went away, and the yard took it: found
/// again, the words that were typed are with the question that was put aside,
/// and not on the one in its place.
#[gpui::test]
fn words_put_aside_as_the_yard_went_away_stay_with_their_question(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("half an answer");
    yard.answer_nothing("DeferAsk");
    view.update(cx, |v, cx| {
        v.later_now(cx);
        v.down = Some("away".into());
    });
    wait(cx, "the words back", |cx| {
        typed(&view, cx) == "half an answer"
    });
    let aside = json!({"state": "put aside", "return_at": "2099-10-10T18:00:00Z"});
    yard.answer("UserAsks", &links_queue_after(3, aside));
    let state = session::load(&yard.client(), "jo").unwrap();
    view.update(cx, |v, cx| v.told(Update::Up(Box::new(state)), cx));
    cx.run_until_parked();
    assert_eq!(current_ask_of(&view, cx), 4);
    assert_eq!(typed(&view, cx), "");
    view.read_with(cx, |v, _| {
        assert_eq!(v.ask_words[&("bead-a".to_string(), 3)], "half an answer")
    });
    // The person's own Put Aside is no news to them.
    assert_eq!(offered(&view, cx), None);
}

/// The yard is left as Put Aside goes: shown again, it keeps the words with
/// the question and says nothing of a thing the person did themselves, whether
/// its answer came meanwhile or its queue alone said so.
#[gpui::test]
fn put_aside_as_the_yard_is_left_is_no_news_in_it(cx: &mut TestAppContext) {
    for lost in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (near, second) = (Yard::start(), Yard::start());
        one_question_each(&near, None);
        a_second_yard_of_jo(&second);
        let (view, cx) = opened_on_two_yards(dir.path(), (&near, &second), &Told::new(), false, cx);
        to_decisions(&view, cx);
        wait(cx, "the rows", |cx| drawn(cx, "decide row bead-b 9"));
        click_on(cx, "decide row bead-b 9");
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-b"));
        cx.simulate_keystrokes("i");
        cx.simulate_input("not before May");
        one_question_each(&near, Some("put aside"));
        near.answer("DeferAsk", "{}");
        if lost {
            near.answer_nothing("DeferAsk");
        }
        view.update(cx, |v, cx| {
            v.later_now(cx);
            v.show("second home", true, cx);
        });
        wait(cx, "that it is put aside", |cx| {
            view.read_with(cx, |v, _| {
                let held = v.held["this machine"].model.as_ref().unwrap();
                !held.asks_still("bead-b", 9) && !held.unsettled("bead-b", 9)
            })
        });
        view.update(cx, |v, cx| v.show("this machine", true, cx));
        cx.run_until_parked();
        assert_ne!(notice(&view, cx), super::super::asks::WORDS_KEPT);
        view.read_with(cx, |v, _| {
            assert_eq!(v.ask_words[&("bead-b".to_string(), 9)], "not before May")
        });
    }
}

/// A move with more words than a narrow window has room for says all of them:
/// its button takes the lines it needs, and stays in the pane.
#[gpui::test]
fn a_long_move_is_whole_in_a_narrow_window(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_parked_beads(&yard);
    let long = "changes: send it back to shape with the fares, the days and the \
                stops it does not have yet, each with who is to say";
    let board = parked_board().replace("changes: send back to shape (note required)", long);
    assert_ne!(board, parked_board());
    yard.answer("Waiting", &board);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    to_decisions(&view, cx);
    open_band(&view, cx, "bead-p");
    wait(cx, "the move", |cx| drawn(cx, "decide move bead-p 2"));
    let (short, move_) = (
        bounds_of(cx, "decide move bead-p 1"),
        bounds_of(cx, "decide move bead-p 2"),
    );
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    assert!(
        move_.size.height > short.size.height + px(12.),
        "{move_:?} beside {short:?}"
    );
    assert!(
        move_.left() >= pane.left() && move_.right() <= pane.right(),
        "{move_:?} in {pane:?}"
    );
}

/// The window on the run ask 7 of bead-s put aside, its card open and read,
/// and the yard taking every write of it.
#[cfg(unix)]
fn on_a_run_put_aside<'a>(
    yard: &Yard,
    file: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let queue = json!({"result": {"open": [], "decided": [queued_run("put aside", false)]}});
    yard.answer("UserAsks", &queue.to_string());
    let mut bead: Value = serde_json::from_str(&bead_run()).unwrap();
    bead["result"]["asks"][0]["state"] = json!("put aside");
    yard.answer("Bead", &bead.to_string());
    yard.answer("DeclineAsk", "{}");
    let (view, cx) = opened_at(env_on(yard, file), file, cx);
    to_decisions(&view, cx);
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(|m| m.decided_count() == 1)
        })
    });
    open_decided(&view, cx, "bead-s", 7);
    wait(cx, "the card", |cx| drawn(cx, "decline bead-s 7"));
    (view, cx)
}

/// The keys are the window's again after a press on what the card says, and
/// the yard was asked for nothing.
#[cfg(unix)]
fn read_once_more(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    click_on(cx, "run command bead-s 7");
    cx.run_until_parked();
    assert!(!line_focused(view, cx));
}

/// While a decline of a command waits for its words the command cannot run:
/// not by the key that approves, once a press on the card took the keys from
/// the field, not by its row in the Card menu, and not after a digit or an
/// arrow, which a run has no use for. Return sends the decline still. The
/// same on one that was put aside.
#[cfg(unix)]
#[gpui::test]
fn a_command_that_is_being_declined_cannot_run(cx: &mut TestAppContext) {
    for aside in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        let (view, cx) = match aside {
            true => on_a_run_put_aside(&yard, &file, cx),
            false => opened_on_a_run_ask(&yard, &file, cx),
        };
        yard.answer(
            "ApproveAsk",
            r#"{"result": {"command": "yardr peer allow airy", "result": "allowed"}}"#,
        );
        let approves = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
            cx.update(|window, cx| view.read(cx).can(Id::CardApprove, window, cx))
        };
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        assert!(approves(&view, cx), "aside: {aside}");
        cx.simulate_keystrokes("d");
        cx.simulate_input("not this week");
        read_once_more(&view, cx);
        assert!(!approves(&view, cx), "aside: {aside}");
        for keys in [
            "secondary-enter",
            "1 secondary-enter",
            "down secondary-enter",
        ] {
            cx.simulate_keystrokes(keys);
            cx.run_until_parked();
            assert!(
                yard.asked("ApproveAsk").is_empty(),
                "{keys}, aside: {aside}"
            );
            assert!(drawn(cx, "send decline bead-s 7"), "{keys}, aside: {aside}");
        }
        view.update_in(cx, |v, window, cx| v.perform(Id::CardApprove, window, cx));
        cx.run_until_parked();
        assert!(yard.asked("ApproveAsk").is_empty(), "aside: {aside}");
        assert_eq!(typed(&view, cx), "not this week");

        cx.simulate_keystrokes("enter");
        wait(cx, "the decline", |_| !yard.asked("DeclineAsk").is_empty());
        assert_eq!(yard.asked("DeclineAsk")[0]["words"], json!("not this week"));
        assert!(yard.asked("ApproveAsk").is_empty(), "aside: {aside}");
    }
}

/// Esc leaves the decline, and the key approves the command again.
#[cfg(unix)]
#[gpui::test]
fn a_command_runs_again_once_its_decline_is_left(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_run_ask(&yard, &file, cx);
    yard.answer(
        "ApproveAsk",
        r#"{"result": {"command": "yardr peer allow airy", "result": "allowed"}}"#,
    );
    cx.simulate_keystrokes("d");
    cx.simulate_input("not this week");
    read_once_more(&view, cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(drawn(cx, "approve bead-s 7"));
    cx.simulate_keystrokes("secondary-enter");
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
    assert!(yard.asked("DeclineAsk").is_empty());
}

/// A weighty command's number, typed back before, approves nothing either while
/// the decline waits: its field is gone meanwhile, and back with what it held.
#[cfg(unix)]
#[gpui::test]
fn a_number_typed_back_runs_nothing_while_the_decline_waits(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_run_ask(&yard, &file, cx);
    yard.answer("DeclineAsk", "{}");
    click_on(cx, "typeback bead-s 7");
    cx.simulate_input("7");
    click_on(cx, "decline bead-s 7");
    cx.simulate_input("not this week");
    assert!(!drawn(cx, "typeback bead-s 7"));
    cx.simulate_keystrokes("secondary-enter");
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
    assert_eq!(typed(&view, cx), "not this week");
    assert!(drawn(cx, "send decline bead-s 7"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(drawn(cx, "typeback bead-s 7"));
    assert_eq!(typeback_text(&view, cx), "7");
}

/// A person who begins to decline a command while the system's unlock for its
/// approval still stands runs nothing by passing it after all.
#[cfg(unix)]
#[gpui::test]
fn an_unlock_passed_late_runs_nothing_that_is_being_declined(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_run_ask(&yard, &file, cx);
    let at = ("bead-s".to_string(), 7);
    view.update(cx, |v, _| v.approving = Some(at.clone()));
    cx.simulate_keystrokes("d");
    cx.simulate_input("not this week");
    let session = view.read_with(cx, |v, _| v.session);
    let passed = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.approve_unlocked(session, "bead-s".into(), 7, 0, cx)
        });
        cx.run_until_parked();
    };
    passed(&view, cx);
    assert!(yard.asked("ApproveAsk").is_empty());
    view.read_with(cx, |v, _| {
        assert!(v.approving.is_none());
        assert_eq!(v.declining(), Some(at.clone()));
    });
    assert_eq!(typed(&view, cx), "not this week");
    // Left, the unlock approves as it always did.
    cx.simulate_keystrokes("escape");
    passed(&view, cx);
    wait(cx, "the approval", |_| !yard.asked("ApproveAsk").is_empty());
}

/// Nor once the decline went and the yard took it.
#[cfg(unix)]
#[gpui::test]
fn an_unlock_passed_after_the_decline_runs_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_run_ask(&yard, &file, cx);
    let at = ("bead-s".to_string(), 7);
    view.update(cx, |v, _| v.approving = Some(at));
    let queue = json!({"result": {"open": [], "decided": [queued_run("declined", false)]}});
    yard.answer("UserAsks", &queue.to_string());
    cx.simulate_keystrokes("d");
    cx.simulate_input("not this week");
    cx.simulate_keystrokes("enter");
    wait(cx, "the decline", |cx| {
        decided_in_queue(&view, cx, "bead-s", 7) && sending_of(&view, cx, "bead-s", 7).is_none()
    });
    view.update(cx, |v, cx| {
        v.approve_unlocked(v.session, "bead-s".into(), 7, 0, cx)
    });
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
    view.read_with(cx, |v, _| assert!(v.approving.is_none()));
}

/// A command under Put Aside that is declined is so in the window at once,
/// before the queue is read again: it leaves that list for what was answered,
/// its card offers neither answer, and an unlock passed late runs nothing.
#[cfg(unix)]
#[gpui::test]
fn a_command_declined_from_put_aside_is_declined_at_once(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = on_a_run_put_aside(&yard, &file, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    view.update(cx, |v, _| v.approving = Some(("bead-s".to_string(), 7)));
    // No read says it for the window.
    for read in ["UserAsks", "UserOpenAsks", "Bead"] {
        yard.answer(read, &turned_away("busy"));
    }
    cx.simulate_keystrokes("d");
    cx.simulate_input("not this week");
    cx.simulate_keystrokes("enter");
    wait(cx, "the decline", |cx| {
        !yard.asked("DeclineAsk").is_empty() && sending_of(&view, cx, "bead-s", 7).is_none()
    });
    let detail = decided_detail_of(&view, cx, "bead-s", 7);
    assert_eq!(detail.state, "declined");
    assert!(detail.state_line.ends_with("not this week"));
    view.read_with(cx, |v, _| {
        let model = v.model.as_ref().unwrap();
        assert!(model.put_aside().is_empty());
        assert_eq!(model.decided_count(), 1);
    });
    assert!(!drawn(cx, "decline bead-s 7") && !drawn(cx, "approve bead-s 7"));
    view.update(cx, |v, cx| {
        v.approve_unlocked(v.session, "bead-s".into(), 7, 0, cx)
    });
    cx.run_until_parked();
    assert!(yard.asked("ApproveAsk").is_empty());
}

/// What the edge says where its link did not carry a call: none of it is the
/// yard's word.
fn turned_away(code: &str) -> String {
    json!({"error": {"code": code, "message": "the yard is away"}}).to_string()
}

/// A decline that did not reach the yard, or whose answer was lost, is asked
/// still: its words stand in its field, Return sends them as a decline again,
/// and the command cannot be run meanwhile.
#[cfg(unix)]
#[gpui::test]
fn a_decline_that_did_not_go_is_a_decline_still(cx: &mut TestAppContext) {
    for lost in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        let (view, cx) = opened_on_a_run_ask(&yard, &file, cx);
        match lost {
            true => yard.answer_nothing("DeclineAsk"),
            false => yard.answer("DeclineAsk", &turned_away("away")),
        }
        cx.simulate_keystrokes("d");
        cx.simulate_input("not this week");
        cx.simulate_keystrokes("enter");
        wait(cx, "why it did not go", |cx| match lost {
            true => refused_of(&view, cx, "bead-s", 7) == model::DECLINE_NOT_TAKEN,
            false => notice(&view, cx).starts_with("not declined"),
        });
        assert!(drawn(cx, "words bead-s 7"), "lost: {lost}");
        assert!(drawn(cx, "send decline bead-s 7"), "lost: {lost}");
        assert_eq!(typed(&view, cx), "not this week");
        assert!(!drawn(cx, "approve bead-s 7"), "lost: {lost}");
        cx.simulate_keystrokes("secondary-enter");
        cx.run_until_parked();
        assert!(yard.asked("ApproveAsk").is_empty(), "lost: {lost}");

        yard.answer("DeclineAsk", "{}");
        cx.simulate_keystrokes("enter");
        wait(cx, "the decline again", |_| {
            yard.asked("DeclineAsk").len() == 2
        });
        assert_eq!(yard.asked("DeclineAsk")[1]["words"], json!("not this week"));
        assert!(yard.asked("ApproveAsk").is_empty(), "lost: {lost}");
    }
}

/// A question's the same: Return sends the words as its decline again, and
/// never with the answer it recommends.
#[gpui::test]
fn the_words_of_a_decline_that_did_not_go_answer_nothing(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    yard.answer("DeclineAsk", &turned_away("busy"));
    cx.simulate_keystrokes("d");
    cx.simulate_input("not mine to take");
    cx.simulate_keystrokes("enter");
    wait(cx, "why it did not go", |cx| {
        notice(&view, cx).starts_with("not declined")
    });
    assert!(placeholder(&view, cx).starts_with("Why decline?"));
    yard.answer("DeclineAsk", "{}");
    cx.simulate_keystrokes("enter");
    wait(cx, "the decline again", |_| {
        yard.asked("DeclineAsk").len() == 2
    });
    assert_eq!(
        yard.asked("DeclineAsk")[1]["words"],
        json!("not mine to take")
    );
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// It is no other card's: with the next question open, and that one being
/// declined, a decline that comes back leaves it so and keeps its words with
/// its own card.
#[gpui::test]
fn a_decline_that_comes_back_takes_no_other_card_s_away(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    yard.answer("DeclineAsk", &turned_away("away"));
    view.update_in(cx, |v, _, cx| {
        v.send_decline("bead-a".into(), 3, "not mine to take".into(), cx);
        v.select_ask("bead-a".into(), 4, cx);
        v.model.as_mut().unwrap().begin_decline("bead-a", 4);
    });
    wait(cx, "why it did not go", |cx| {
        notice(&view, cx).starts_with("not declined")
    });
    view.read_with(cx, |v, _| {
        assert_eq!(v.declining(), Some(("bead-a".to_string(), 4)));
    });
    assert_eq!(typed(&view, cx), "");
    view.update(cx, |v, cx| v.select_ask("bead-a".into(), 3, cx));
    cx.run_until_parked();
    assert_eq!(typed(&view, cx), "not mine to take");
    // It is a decline there still: Return sends it as one again, and no
    // answer with its words.
    assert!(placeholder(&view, cx).starts_with("Why decline?"));
    yard.answer("DeclineAsk", "{}");
    view.update_in(cx, |v, window, cx| {
        window.focus(&v.line.focus_handle(cx), cx)
    });
    cx.simulate_keystrokes("enter");
    wait(cx, "the decline again", |_| {
        yard.asked("DeclineAsk").len() == 2
    });
    let again = &yard.asked("DeclineAsk")[1];
    assert_eq!(
        (&again["ask"], &again["words"]),
        (&json!(3), &json!("not mine to take"))
    );
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// A card under Put Aside is answered elsewhere while it is being declined, a
/// command's or a question's: it only reads, so the words stand as not sent,
/// the keys leave the field that is drawn no more, and nothing sends them.
#[cfg(unix)]
#[gpui::test]
fn the_words_of_a_decline_answered_elsewhere_stand_as_not_sent(cx: &mut TestAppContext) {
    for run in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        let (view, cx) = match run {
            true => on_a_run_put_aside(&yard, &file, cx),
            false => on_a_question_put_aside(&yard, cx),
        };
        let (id, ask, bead) = match run {
            true => ("bead-s", 7, bead_run()),
            false => ("bead-a", 3, bead_three()),
        };
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        // A pick that was made before asks for no other: its card had a line.
        cx.simulate_keystrokes(["2 d", "d"][usize::from(run)]);
        cx.simulate_input("not this week");
        let send = format!("send decline {id} {ask}");
        assert!(drawn(cx, &send) && line_focused(&view, cx), "run: {run}");

        let mut bead: Value = serde_json::from_str(&bead).unwrap();
        bead["result"]["asks"][0]["state"] = json!("answered");
        view.update(cx, |v, cx| {
            let read = serde_json::from_value(bead["result"].clone()).unwrap();
            v.change(cx, |m| {
                m.bead_loaded(read);
                Vec::new()
            });
        });
        cx.run_until_parked();
        assert!(drawn(cx, &format!("unsent {id} {ask}")), "run: {run}");
        assert!(!drawn(cx, &send) && !drawn(cx, &format!("words {id} {ask}")));
        assert!(!line_focused(&view, cx), "run: {run}");
        cx.simulate_keystrokes("enter secondary-enter");
        cx.run_until_parked();
        for call in ["DeclineAsk", "ApproveAsk", "AnswerAsk"] {
            assert!(yard.asked(call).is_empty(), "{call}, run: {run}");
        }
    }
}

/// The window on the first question of bead-a put aside, its card open and
/// read.
#[cfg(unix)]
fn on_a_question_put_aside<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let mut queue: Value = serde_json::from_str(&asks_three()).unwrap();
    let mut aside = queue["result"]["open"][0].take();
    aside["state"] = json!("put aside");
    queue["result"] = json!({"open": [], "decided": [aside]});
    yard.answer("UserAsks", &queue.to_string());
    let mut bead: Value = serde_json::from_str(&bead_three()).unwrap();
    bead["result"]["asks"][0]["state"] = json!("put aside");
    yard.answer("Bead", &bead.to_string());
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    wait(cx, "the history", |cx| {
        decided_in_queue(&view, cx, "bead-a", 3)
    });
    open_decided(&view, cx, "bead-a", 3);
    wait(cx, "the card", |cx| drawn(cx, "decline bead-a 3"));
    (view, cx)
}

/// The answer to the decline of a card that was put aside is lost, and the
/// queue says that the yard took it: the card stands as declined, with no
/// decline left to send.
#[cfg(unix)]
#[gpui::test]
fn a_decline_the_yard_took_after_all_is_asked_no_more(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = on_a_run_put_aside(&yard, &file, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    yard.answer_nothing("DeclineAsk");
    cx.simulate_keystrokes("d");
    cx.simulate_input("not this week");
    let mut declined = queued_run("declined", false);
    declined["words"] = json!("not this week");
    let queue = json!({"result": {"open": [], "decided": [declined]}});
    yard.answer("UserAsks", &queue.to_string());
    let mut bead: Value = serde_json::from_str(&bead_run()).unwrap();
    bead["result"]["asks"][0]["state"] = json!("declined");
    yard.answer("Bead", &bead.to_string());
    cx.simulate_keystrokes("enter");
    wait(cx, "the card as declined", |cx| {
        sending_of(&view, cx, "bead-s", 7).is_none()
            && decided_detail_of(&view, cx, "bead-s", 7).state == "declined"
    });
    assert_eq!(yard.asked("DeclineAsk").len(), 1);
    assert_eq!(typed(&view, cx), "");
    view.read_with(cx, |v, _| assert_eq!(v.declining(), None));
    assert!(!drawn(cx, "words bead-s 7") && !drawn(cx, "send decline bead-s 7"));
}

/// The window on ask 7 of bead-d, which names a default and recommends its
/// first option, `several` of them to tick: its card open and read.
fn on_a_default<'a>(
    yard: &Yard,
    several: bool,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    on_a_default_in(yard, several, chrono::Duration::hours(2), cx)
}

/// [`on_a_default`], where the yard takes the default `after` this long.
fn on_a_default_in<'a>(
    yard: &Yard,
    several: bool,
    after: chrono::Duration,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let at = (chrono::Utc::now() + after).to_rfc3339();
    a_yard_of_jo(yard);
    let queue = json!({"result": {"open": [
        {"bead": "bead-d", "bead_title": "The links", "topic": "", "ask": 7,
         "question": "Move the links now?", "asker": "yardmaster",
         "since": "2026-10-10T10:00:00Z", "default": [1], "default_at": at}
    ], "decided": []}});
    yard.answer("UserAsks", &queue.to_string());
    let mut fields = json!({"default": [1], "default_at": at});
    if several {
        (fields["several"], fields["recommended"]) = (json!(true), json!([1]));
    }
    let bead = json!({"result": {"id": "bead-d", "title": "The links", "body": "",
        "stage": "decide", "labels": [], "notes": [], "asks": [default_ask(7, fields)]}});
    yard.answer("Bead", &bead.to_string());
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    to_decisions(&view, cx);
    wait(cx, "its row", |cx| drawn(cx, "decide row bead-d 7"));
    click_on(cx, "decide row bead-d 7");
    wait(cx, "the card", |cx| drawn(cx, "default line bead-d 7"));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    (view, cx)
}

/// In the smallest window at the largest text the column's heads keep their
/// chevrons in it, and a row whose day and time leave no room beside its
/// question has them under it: neither is cut by the column's edge.
#[gpui::test]
fn the_column_cuts_no_time_at_the_largest_text(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_default_in(&yard, false, chrono::Duration::days(3), cx);
    let ends = |cx: &mut VisualTestContext| {
        let column = bounds_of(cx, "list band");
        let (head, end) = (
            bounds_of(cx, "decide row bead-d 7 head"),
            bounds_of(cx, "decide row bead-d 7 end"),
        );
        assert!(end.right() <= column.right(), "{end:?} {column:?}");
        assert!(head.right() <= column.right(), "{head:?} {column:?}");
        assert!(head.size.width >= px(60.), "{head:?}");
        let chevron = bounds_of(cx, "decide defaulting chevron true");
        assert!(chevron.right() <= column.right(), "{chevron:?} {column:?}");
        end.top() >= head.bottom()
    };
    assert!(!ends(cx), "there is room beside the question");
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    view.update(cx, |v, cx| {
        let set = Settings {
            text: settings::TEXT_MAX,
            ..v.settings.clone()
        };
        v.set(set, cx)
    });
    cx.run_until_parked();
    assert!(ends(cx), "the day and the time stand beside the question");
}

/// A pick that never reached the yard stands with the words written for it,
/// and Return sends that one: not the recommended one in its place. Where the
/// yard itself refused it the card is read again, as it always was.
#[gpui::test]
fn a_pick_that_did_not_reach_the_yard_is_the_pick_still(cx: &mut TestAppContext) {
    for several in [false, true] {
        let yard = Yard::start();
        let (view, cx) = on_a_default(&yard, several, cx);
        let picked = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
            view.read_with(cx, |v, _| {
                let model = v.model.as_ref().unwrap();
                let made = model.choice_made("bead-d", 7);
                (made, model.answer_action("bead-d", 7, "the old ones"))
            })
        };
        let sent = match several {
            true => json!({"bead": "bead-d", "ask": 7, "picks": [1, 2],
                "words": "the old ones", "actor": "jo"}),
            false => json!({"bead": "bead-d", "ask": 7, "option": 2,
                "words": "the old ones", "actor": "jo"}),
        };
        cx.simulate_keystrokes("2 i");
        cx.simulate_input("the old ones");
        let picks = picked(&view, cx);
        for (tried, code) in ["away", "busy"].into_iter().enumerate() {
            yard.answer("AnswerAsk", &turned_away(code));
            cx.simulate_keystrokes("enter");
            wait(cx, "why it did not go", |cx| {
                yard.asked("AnswerAsk").len() == tried + 1
                    && refused_of(&view, cx, "bead-d", 7).starts_with("not answered")
            });
            assert_eq!(yard.asked("AnswerAsk")[tried], sent, "{code}, {several}");
            assert_eq!(picked(&view, cx), picks, "{code}, several: {several}");
            assert_eq!(typed(&view, cx), "the old ones");
        }

        let closed = r#"{"error": {"code": "error", "message": "bead bead-d is closed"}}"#;
        yard.answer("AnswerAsk", closed);
        cx.simulate_keystrokes("enter");
        wait(cx, "the yard's own no", |cx| {
            refused_of(&view, cx, "bead-d", 7).ends_with("is closed")
        });
        assert_eq!(yard.asked("AnswerAsk")[2], sent, "several: {several}");
        assert!(!picked(&view, cx).0, "several: {several}");
    }
}

/// The answer to a pick is lost, and the queue says that the yard took it: its
/// card stands answered with that pick, and offers it to nobody as another.
#[gpui::test]
fn a_pick_the_yard_took_after_all_is_let_go_of(cx: &mut TestAppContext) {
    for several in [false, true] {
        let yard = Yard::start();
        let (view, cx) = on_a_default(&yard, several, cx);
        cx.simulate_keystrokes("2 i");
        cx.simulate_input("the old ones");
        let answer = match several {
            true => json!({"state": "answered", "option": 1, "picks": [1, 2],
                "words": "the old ones", "several": true}),
            false => json!({"state": "answered", "option": 2, "words": "the old ones"}),
        };
        let mut dealt = json!({"bead": "bead-d", "bead_title": "The links", "topic": "",
            "ask": 7, "question": "Move the links now?", "asker": "yardmaster",
            "since": "2026-10-10T10:00:00Z"});
        for (name, value) in answer.as_object().unwrap() {
            dealt[name] = value.clone();
        }
        let queue = json!({"result": {"open": [], "decided": [dealt]}});
        yard.answer("UserAsks", &queue.to_string());
        let bead = json!({"result": {"id": "bead-d", "title": "The links", "body": "",
            "stage": "decide", "labels": [], "notes": [], "asks": [default_ask(7, answer)]}});
        yard.answer("Bead", &bead.to_string());
        yard.answer_nothing("AnswerAsk");
        cx.simulate_keystrokes("enter");
        wait(cx, "that the yard took it", |cx| {
            sending_of(&view, cx, "bead-d", 7).is_none() && decided_in_queue(&view, cx, "bead-d", 7)
        });
        open_decided(&view, cx, "bead-d", 7);
        wait(cx, "its card", |cx| {
            decided_detail_of(&view, cx, "bead-d", 7).state == "answered"
        });
        view.read_with(cx, |v, _| {
            let model = v.model.as_ref().unwrap();
            assert!(!model.choice_made("bead-d", 7), "several: {several}");
        });
        assert!(!drawn(cx, "send bead-d 7"), "several: {several}");
        assert_eq!(typed(&view, cx), "");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(yard.asked("AnswerAsk").len(), 1, "several: {several}");
    }
}

/// Decline… on a command asks again for the words that a decline was left
/// with: they stand in its field, and nothing goes until Return. The same on
/// one that was put aside.
#[cfg(unix)]
#[gpui::test]
fn a_command_is_not_declined_with_words_out_of_view(cx: &mut TestAppContext) {
    for aside in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let yard = Yard::start();
        let (view, cx) = match aside {
            true => on_a_run_put_aside(&yard, &file, cx),
            false => opened_on_a_run_ask(&yard, &file, cx),
        };
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        cx.simulate_keystrokes("d");
        cx.simulate_input("half a rea");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!drawn(cx, "words bead-s 7"), "aside: {aside}");

        click_on(cx, "decline bead-s 7");
        cx.run_until_parked();
        assert!(yard.asked("DeclineAsk").is_empty(), "aside: {aside}");
        assert!(drawn(cx, "words bead-s 7") && line_focused(&view, cx));
        assert_eq!(typed(&view, cx), "half a rea");

        // The words are in view now, and go as Return sends them.
        cx.simulate_input("son");
        cx.simulate_keystrokes("enter");
        wait(cx, "the decline", |_| !yard.asked("DeclineAsk").is_empty());
        assert_eq!(yard.asked("DeclineAsk")[0]["words"], json!("half a reason"));
        assert_eq!(yard.asked("DeclineAsk").len(), 1);
    }
}

/// The words field says what the card does with what is typed: words go with
/// the pick where an answer is recommended, since Return gives that one where
/// nothing is picked, and alone as a note only where none is.
#[gpui::test]
fn the_words_field_promises_a_note_only_where_words_alone_are_one(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    yard.answer("AddNote", "{}");
    yard.answer("AnswerAsk", "{}");
    assert_eq!(current_ask_of(&view, cx), 3);
    assert_eq!(placeholder(&view, cx), "Words with the pick");
    cx.simulate_keystrokes("down down");
    assert_eq!(current_ask_of(&view, cx), 5);
    cx.run_until_parked();
    assert_eq!(
        placeholder(&view, cx),
        "Words with the pick, or alone as a note"
    );
    cx.simulate_keystrokes("i");
    cx.simulate_input("what does it hold?");
    cx.simulate_keystrokes("enter");
    wait(cx, "the note", |_| !yard.asked("AddNote").is_empty());
    assert_eq!(
        yard.asked("AddNote")[0]["text"],
        json!("what does it hold?")
    );
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// The window on ask 68 of bead-s, which takes several, answered with its
/// first and third options: its card open and read.
fn on_a_several_answered<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let decided = json!({
        "bead": "bead-s", "bead_title": "Fix the review's findings", "ask": 68,
        "question": "Which of the findings get fixed in this change?",
        "asker": "yardmaster", "since": "2026-10-10T10:00:00Z", "state": "answered",
        "answered_at": "2026-10-10T11:00:00Z", "by": "jo", "option": 1,
        "option_label": "The race in the queue", "picks": [1, 3],
        "pick_labels": ["The race in the queue", "The slow test"]
    });
    let queue = json!({"result": {"open": [], "decided": [decided]}});
    yard.answer("UserAsks", &queue.to_string());
    let mut ask = several_ask();
    (ask["state"], ask["option"], ask["picks"]) = (json!("answered"), json!(1), json!([1, 3]));
    let bead = json!({"result": {"id": "bead-s", "title": "Fix the review's findings",
        "body": "", "stage": "decide", "labels": [], "notes": [], "asks": [ask]}});
    yard.answer("Bead", &bead.to_string());
    yard.answer("AnswerAsk", "{}");
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    to_decisions(&view, cx);
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(|m| m.decided_count() == 1)
        })
    });
    open_decided(&view, cx, "bead-s", 68);
    wait(cx, "the card", |cx| drawn(cx, "tick bead-s 68 4"));
    (view, cx)
}

/// An answer of several picks that is changed starts from them: one more box
/// goes with those that stand, and nothing goes, by a button or Return, until
/// a box is changed.
#[gpui::test]
fn one_more_pick_is_added_to_an_answer_of_several(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_several_answered(&yard, cx);
    let ticked = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        decided_detail_of(view, cx, "bead-s", 68).ticked
    };
    assert_eq!(ticked(&view, cx), [1, 3]);
    assert!(!drawn(cx, "send bead-s 68"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(yard.asked("AnswerAsk").is_empty());

    click_on(cx, "tick bead-s 68 4");
    assert_eq!(ticked(&view, cx), [1, 3, 4]);
    assert!(drawn(cx, "send bead-s 68"));
    // Esc leaves the change, and the answer stands as it was.
    cx.simulate_keystrokes("escape");
    assert_eq!(ticked(&view, cx), [1, 3]);
    assert!(!drawn(cx, "send bead-s 68"));

    cx.simulate_keystrokes("4 enter");
    wait(cx, "the changed answer", |_| {
        yard.asked("AnswerAsk")
            == [json!({"bead": "bead-s", "ask": 68, "picks": [1, 3, 4], "actor": "jo"})]
    });
}

/// An answered card has a line for words once another pick stands, which they
/// go with: before that Return sends nothing, so there is none to type in,
/// neither by `i` nor by the Card menu. Words typed stay in view though Esc
/// leaves the pick, and go once Esc has taken them away too.
#[gpui::test]
fn an_answered_card_takes_words_once_another_pick_stands(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &asks_decided(1, "Switch to attention"));
    yard.answer("Bead", &bead_decided());
    yard.answer("AnswerAsk", "{}");
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    to_decisions(&view, cx);
    wait(cx, "the history", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().is_some_and(|m| m.decided_count() == 6)
        })
    });
    open_decided(&view, cx, "bead-d", 11);
    wait(cx, "the options", |cx| drawn(cx, "pick bead-d 11 2"));
    let takes = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.read(cx).can(Id::CardNote, window, cx))
    };
    let there = "words bead-d 11";
    assert!(!drawn(cx, there) && !takes(&view, cx));
    cx.simulate_keystrokes("i");
    assert!(!line_focused(&view, cx));

    cx.simulate_keystrokes("2");
    assert!(drawn(cx, there) && takes(&view, cx));
    cx.simulate_keystrokes("i");
    assert!(line_focused(&view, cx));
    cx.simulate_input("after all");
    // Out of the line, then out of the pick: the words are still seen.
    cx.simulate_keystrokes("escape escape");
    assert_eq!(decided_detail_of(&view, cx, "bead-d", 11).chosen, 0);
    assert!(drawn(cx, there));
    cx.simulate_keystrokes("escape");
    assert_eq!(typed(&view, cx), "");
    assert!(!drawn(cx, there));

    // Emptied by hand the field goes too, and the keys with it: a digit picks.
    cx.simulate_keystrokes("2 i");
    cx.simulate_input("a");
    cx.simulate_keystrokes("escape escape i");
    assert!(drawn(cx, there) && line_focused(&view, cx));
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(typed(&view, cx), "");
    assert!(!drawn(cx, there) && !line_focused(&view, cx));

    cx.simulate_keystrokes("2 i");
    cx.simulate_input("it held");
    cx.simulate_keystrokes("enter");
    wait(cx, "the changed answer", |_| {
        yard.asked("AnswerAsk")
            == [json!({"bead": "bead-d", "ask": 11, "option": 2,
                "words": "it held", "actor": "jo"})]
    });
    // The field goes with the answer, and the keys are the window's.
    wait(cx, "the field gone", |cx| !drawn(cx, there));
    assert!(!line_focused(&view, cx));

    // One with no options is changed by its words, and one put aside answers
    // as an open one does: each has its line at once.
    for ask in [16, 13] {
        open_decided(&view, cx, "bead-d", ask);
        assert!(drawn(cx, &format!("words bead-d {ask}")), "{ask}");
        assert!(takes(&view, cx), "{ask}");
    }
}
