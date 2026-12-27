//! Throwaway.
use super::*;

use super::answer_in_place::{queue, queued};
use super::decide_cards::let_go;
use super::declines::focus_the_line;
use super::read_first::{frames, noted};

const W3: &str = "words bead-a 3";
/// Shows what was printed of a test that passes.
fn end() {
    if std::env::var("ZZ_QUIET").is_err() {
        panic!("END: all of it held");
    }
}

const NEWS: &str = "The link was made in the spring and has carried little. ";

fn room<'a>(
    yard: &Yard,
    said: &[&str],
    asks: &[u64],
    size: (f32, f32),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let open: Vec<Value> = asks.iter().map(|a| queued(*a)).collect();
    yard.answer("UserAsks", &queue(&open));
    yard.answer("Bead", &bead_three());
    mails(yard, said);
    let (view, cx) = opened(yard, said, cx);
    cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    (view, cx)
}

fn arrives(
    yard: &Yard,
    seq: u64,
    text: &str,
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) {
    let n = texts(view, cx).len();
    let data = json!({"to": "jo", "to_user": true, "text": text});
    yard.emit(
        &json!({"seq": seq, "kind": "mail", "actor": "yardmaster",
        "data": data, "at": "2026-10-08T09:41:00Z"})
        .to_string(),
    );
    wait(cx, "the mail", |cx| texts(view, cx).len() == n + 1);
}

fn say(what: &str, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    let w = cx.debug_bounds(W3);
    let jump = cx.debug_bounds("jump newest").is_some();
    let count = cx.debug_bounds("jump newest count").is_some();
    view.read_with(cx, |v, _| {
        let top = v.mail.logical_scroll_top();
        println!(
            "{what}: frame {} at_bottom {} new_below {} shows_jump {} jump drawn {jump} count {count} keys {:?} top {}+{:?} view {:?} words {:?}",
            v.frame, v.at_bottom(), v.new_below, v.shows_jump(), v.inline_keys,
            top.item_ix, top.offset_in_item, v.mail.viewport_bounds(), w,
        );
    });
}

fn state(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (bool, usize, bool) {
    view.read_with(cx, |v, _| (v.at_bottom(), v.new_below, v.shows_jump()))
}

fn wheel(view: &Entity<Footplate>, y: f32, cx: &mut VisualTestContext) {
    let position = view.read_with(cx, |v, _| {
        let b = v.mail.viewport_bounds();
        gpui::point(b.right() - px(6.), b.center().y)
    });
    cx.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(y))),
        ..Default::default()
    });
    frames(cx);
}

fn words3(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| {
        v.inline_cards
            .get(&("bead-a".to_string(), 3))
            .map(|c| c.typed(cx))
            .unwrap_or("NO CARD".into())
    })
}

/// A short mail that fits whole under a card with the keys.
#[gpui::test]
fn z01_short_mail_that_fits(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you"],
        &[3],
        (1280., 1100.),
        cx,
    );
    cx.simulate_keystrokes("f6 i");
    frames(cx);
    say("before", &view, cx);
    arrives(&yard, 40, "Landed.", &view, cx);
    say("parked", &view, cx);
    let first = state(&view, cx);
    let jump = cx.debug_bounds("jump newest").is_some();
    frames(cx);
    say("frames", &view, cx);
    let then = state(&view, cx);
    assert_eq!(
        (first, jump, then),
        ((true, 0, false), false, (true, 0, false))
    );
    end();
}

/// The window made lower while the card has the keys, at the newest.
#[gpui::test]
fn z02_lower_window(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let news = NEWS.repeat(8);
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you", &news],
        &[3],
        (960., 800.),
        cx,
    );
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    for high in [700., 600., 520., 440., 418.] {
        cx.simulate_resize(gpui::size(px(960.), px(high)));
        frames(cx);
        say(&format!("high {high}"), &view, cx);
    }
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    assert_eq!(words3(&view, cx), "not this week");
    end();
}

/// Another ask's card comes under the card that is typed on, at the newest.
#[gpui::test]
fn z03_another_card_comes(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you", "ask 4 waits too"],
        &[3],
        (960., 640.),
        cx,
    );
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    let top = bounds_of(cx, W3).top();
    yard.answer("UserAsks", &queue(&[queued(3), queued(4)]));
    noted(&yard, 41, "bead-a");
    wait(cx, "ask 4", |cx| {
        view.read_with(cx, |v, _| {
            v.inline_cards.contains_key(&("bead-a".to_string(), 4))
        })
    });
    frames(cx);
    say("after", &view, cx);
    let after = cx.debug_bounds(W3).map(|b| b.top());
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    assert_eq!(words3(&view, cx), "not this week");
    assert_eq!(after, Some(top));
    end();
}

/// Notices that arrive under a card of Yard Notices that is typed on.
#[gpui::test]
fn z04_yard_notices(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let mail = |seq: u64, text: &str| json!({"seq": seq, "at": "2026-10-08T09:31:00Z", "from": "yard", "to": "jo", "text": text, "read": true});
    let news = NEWS.repeat(12);
    yard.converse(
        "yard",
        vec![
            mail(30, "ask 3 waits for you"),
            mail(31, &news),
            mail(32, &news),
        ],
    );
    super::mails(&yard, &["Hello."]);
    let (view, cx) = opened(&yard, &["Hello."], cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    view.update_in(cx, |v, window, cx| v.select(Selected::Yard, window, cx));
    wait(cx, "the card", |cx| drawn(cx, "inline card bead-a 3"));
    frames(cx);
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    let before = bounds_of(cx, W3);
    let pane = view.read_with(cx, |v, _| v.conversation.bounds());
    println!("before {before:?} pane {pane:?}");
    yard.answer("UserNotifications", &notices_many(3));
    yard.emit(r#"{"seq": 50, "kind": "created", "actor": "yard", "bead": "yd-shed", "data": {"notified": {"jo": "all"}}, "at": "2026-10-08T09:32:00Z"}"#);
    wait(cx, "the notices", |cx| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().notices().len() == 3)
    });
    frames(cx);
    let after = bounds_of(cx, W3);
    println!("after {after:?}");
    cx.simulate_input(" week");
    frames(cx);
    println!("typed {:?} {}", bounds_of(cx, W3), words3(&view, cx));
    assert_eq!(words3(&view, cx), "not this week");
    assert!(
        after.top() >= pane.top() && after.bottom() <= pane.bottom(),
        "{after:?} {pane:?}"
    );
}

/// Go to… opened over the card and left, with mail meanwhile.
#[gpui::test]
fn z05_go_to_meanwhile(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you"],
        &[3],
        (960., 640.),
        cx,
    );
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    cx.simulate_keystrokes("secondary-k");
    frames(cx);
    say("go to", &view, cx);
    let long = NEWS.repeat(12);
    for n in 0..4 {
        arrives(&yard, 40 + n, &long, &view, cx);
        frames(cx);
    }
    say("mail", &view, cx);
    cx.simulate_keystrokes("escape");
    frames(cx);
    say("left", &view, cx);
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    let focused = view.update_in(cx, |v, window, cx| v.inline_focused_at(window, cx));
    println!(
        "words {:?} line {:?} focused {focused:?} line focused {}",
        words3(&view, cx),
        typed(&view, cx),
        line_focused(&view, cx)
    );
    assert_eq!(words3(&view, cx), "not this week");
}

/// The card has the keys and the person went on to the newest by the wheel.
#[gpui::test]
fn z06_read_on_at_the_newest(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let long = NEWS.repeat(12);
    let mut said = vec!["one", "ask 3 waits for you"];
    said.extend((0..10).map(|_| long.as_str()));
    let (view, cx) = room(&yard, &said, &[3], (960., 640.), cx);
    cx.simulate_keystrokes("f6");
    frames(cx);
    say("f6", &view, cx);
    for _ in 0..20 {
        wheel(&view, -600., cx);
    }
    say("wheeled", &view, cx);
    assert!(state(&view, cx).0);
    arrives(&yard, 40, &long, &view, cx);
    frames(cx);
    say("mail", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
}

/// The answer sent from the card, and what comes after.
#[gpui::test]
fn z07_after_the_answer(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you"],
        &[3],
        (960., 640.),
        cx,
    );
    yard.answer("AnswerAsk", "{}");
    cx.simulate_keystrokes("f6 1");
    let_go(cx, "1");
    frames(cx);
    say("picked", &view, cx);
    yard.answer("UserAsks", &queue(&[]));
    cx.simulate_keystrokes("enter");
    wait(cx, "the answer", |_| !yard.asked("AnswerAsk").is_empty());
    let_go(cx, "enter");
    wait(cx, "gone", |cx| {
        view.read_with(cx, |v, _| v.inline_cards.is_empty())
    });
    say("answered, no more frames", &view, cx);
    let long = NEWS.repeat(12);
    arrives(&yard, 40, &long, &view, cx);
    say("mail", &view, cx);
    frames(cx);
    say("frames", &view, cx);
    println!("line focused {}", line_focused(&view, cx));
    arrives(&yard, 41, &long, &view, cx);
    frames(cx);
    say("second", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    end();
}

/// Mail under the held card, then each way on.
#[gpui::test]
fn z08_jump_and_esc(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you"],
        &[3],
        (960., 640.),
        cx,
    );
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    let long = NEWS.repeat(12);
    for n in 0..5 {
        arrives(&yard, 40 + n, &long, &view, cx);
        frames(cx);
    }
    say("five", &view, cx);
    assert_eq!(state(&view, cx), (false, 5, true));
    // Idle.
    let from = view.read_with(cx, |v, _| v.frame);
    for _ in 0..30 {
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        cx.run_until_parked();
    }
    let to = view.read_with(cx, |v, _| v.frame);
    println!("idle frames {}", to - from);
    assert!(to - from <= 1, "{}", to - from);
    cx.simulate_keystrokes("escape");
    frames(cx);
    say("esc 1", &view, cx);
    cx.simulate_keystrokes("escape");
    frames(cx);
    say("esc 2", &view, cx);
    println!("line focused {}", line_focused(&view, cx));
    arrives(&yard, 50, &long, &view, cx);
    frames(cx);
    say("mail after esc", &view, cx);
    assert_eq!(state(&view, cx), (false, 6, true));
    click_on(cx, "jump newest");
    frames(cx);
    say("jumped", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    arrives(&yard, 51, &long, &view, cx);
    frames(cx);
    say("mail after jump", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    // The card again, words kept.
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input(" week");
    frames(cx);
    say("card again", &view, cx);
    assert_eq!(words3(&view, cx), "not this week");
    arrives(&yard, 52, &long, &view, cx);
    frames(cx);
    say("mail at the card", &view, cx);
    assert_eq!(state(&view, cx).1, 1);
    // The key from the card.
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("secondary-end");
    frames(cx);
    say("jump key", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    assert!(line_focused(&view, cx));
}

/// Leaving and coming back.
#[gpui::test]
fn z09_leave_and_come_back(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you"],
        &[3],
        (960., 640.),
        cx,
    );
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    let long = NEWS.repeat(12);
    for n in 0..5 {
        arrives(&yard, 40 + n, &long, &view, cx);
        frames(cx);
    }
    say("five", &view, cx);
    let row = |name: &str| Selected::Conversation(name.into());
    view.update_in(cx, |v, window, cx| v.select(row("assembly"), window, cx));
    frames(cx);
    view.update_in(cx, |v, window, cx| v.select(row("yardmaster"), window, cx));
    wait(cx, "back", |cx| texts(&view, cx).len() == 7);
    frames(cx);
    say("back", &view, cx);
    println!(
        "line focused {} words {}",
        line_focused(&view, cx),
        words3(&view, cx)
    );
    assert_eq!(state(&view, cx), (true, 0, false));
    arrives(&yard, 50, &long, &view, cx);
    frames(cx);
    say("mail", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    // From the card to Decide and back.
    cx.simulate_keystrokes("f6");
    frames(cx);
    arrives(&yard, 51, &long, &view, cx);
    frames(cx);
    say("held", &view, cx);
    click_on(cx, "inline open bead-a 3");
    frames(cx);
    println!("row {:?}", open_row(&view, cx));
    arrives_anywhere(&yard, 52, &long, cx);
    frames(cx);
    view.update_in(cx, |v, window, cx| v.select(row("yardmaster"), window, cx));
    frames(cx);
    say("back from Decide", &view, cx);
    let after = state(&view, cx);
    println!("{after:?} words {}", words3(&view, cx));
    arrives(&yard, 53, &long, &view, cx);
    frames(cx);
    say("mail after", &view, cx);
    assert_eq!(state(&view, cx).1, if after.0 { 0 } else { after.1 + 1 });
    end();
}

fn arrives_anywhere(yard: &Yard, seq: u64, text: &str, cx: &mut VisualTestContext) {
    let data = json!({"to": "jo", "to_user": true, "text": text});
    yard.emit(
        &json!({"seq": seq, "kind": "mail", "actor": "yardmaster",
        "data": data, "at": "2026-10-08T09:41:00Z"})
        .to_string(),
    );
    for _ in 0..20 {
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(5));
    }
}

/// F6 to the next card, new mail between.
#[gpui::test]
fn z10_next_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let long = NEWS.repeat(12);
    let (view, cx) = room(
        &yard,
        &[
            "one",
            "ask 3 waits for you",
            &long,
            &long,
            "ask 4 waits for you",
        ],
        &[3, 4],
        (960., 640.),
        cx,
    );
    focus_the_line(&view, cx);
    cx.simulate_keystrokes("f6");
    frames(cx);
    say("first", &view, cx);
    for n in 0..3 {
        arrives(&yard, 40 + n, "Landed.", &view, cx);
        frames(cx);
    }
    say("mail", &view, cx);
    cx.simulate_keystrokes("f6");
    frames(cx);
    say("second card", &view, cx);
    assert!(cx.debug_bounds("inline card bead-a 4").is_some());
    cx.simulate_keystrokes("escape");
    frames(cx);
    wheel(&view, -5000., cx);
    say("wheel to the end", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    arrives(&yard, 50, &long, &view, cx);
    frames(cx);
    say("follows", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    end();
}

/// Lower, with more mail under the card: its field near the top of the view.
fn lower_with(under: usize, cx: &mut TestAppContext) {
    let yard = Yard::start();
    let news = NEWS.repeat(8);
    let mut said = vec!["one", "ask 3 waits for you"];
    said.extend((0..under).map(|_| news.as_str()));
    let (view, cx) = room(&yard, &said, &[3], (960., 800.), cx);
    scroll_down(&view, cx);
    frames(cx);
    say("open", &view, cx);
    let at = bounds_of(cx, W3).center();
    cx.simulate_click(at, gpui::Modifiers::default());
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    assert!(state(&view, cx).0);
    cx.simulate_resize(gpui::size(px(960.), px(480.)));
    frames(cx);
    say("lower", &view, cx);
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    assert_eq!(words3(&view, cx), "not this week");
}

#[gpui::test]
fn z13a_lower_with_two(cx: &mut TestAppContext) {
    lower_with(2, cx);
    end();
}
#[gpui::test]
fn z13b_lower_with_one(cx: &mut TestAppContext) {
    lower_with(1, cx);
    end();
}
#[gpui::test]
fn z13c_lower_with_none(cx: &mut TestAppContext) {
    lower_with(0, cx);
    end();
}

/// The yard lost and found while a card above the newest is typed on.
#[gpui::test]
fn z11_lost_and_found(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let long = NEWS.repeat(12);
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &queue(&[queued(3)]));
        yard.answer("Bead", &bead_three());
        let mut said = vec!["one", "ask 3 waits for you"];
        said.extend((0..6).map(|_| long.as_str()));
        mails(&yard, &said);
        yard
    };
    let yard = start();
    let (view, cx) = super::seams::watched(&dir, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    let _yard = super::seams::lost_and_found(yard, start, &view, cx);
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    say("found", &view, cx);
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    println!("words {:?} line {:?}", words3(&view, cx), typed(&view, cx));
    assert_eq!(words3(&view, cx), "not this week");
}

/// The bead read again makes a card under the one that is typed on taller.
#[gpui::test]
fn z12_bead_read_again(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3), queued(4)]));
    let whole: Value = serde_json::from_str(&bead_three()).unwrap();
    yard.answer("Bead", &bead_three());
    let said = ["one", "ask 3 waits for you", "ask 4 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(860.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    say("open", &view, cx);
    let at = bounds_of(cx, W3).center();
    cx.simulate_click(at, gpui::Modifiers::default());
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    let stood = bounds_of(cx, W3).top();
    let was = state(&view, cx).0;
    // The yardmaster says more under ask 4.
    let mut more = whole.clone();
    more["result"]["asks"][1]["context"] = json!(vec![NEWS.repeat(4); 6]);
    yard.answer("Bead", &more.to_string());
    let reads = yard.asked("Bead").len();
    noted(&yard, 41, "bead-a");
    wait(cx, "read again", |_| yard.asked("Bead").len() > reads);
    frames(cx);
    say("after", &view, cx);
    let now = cx.debug_bounds(W3).map(|b| b.top());
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    println!(
        "was at bottom {was}; stood {stood:?} now {now:?}; words {:?}",
        words3(&view, cx)
    );
    assert_eq!(words3(&view, cx), "not this week");
    assert_eq!(now, Some(stood));
    end();
}

/// Older mail above while the card has the keys.
#[gpui::test]
fn z15_older_mail(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer(
        "UserInbox",
        r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
    );
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    yard.converse("yardmaster", (1..=200u64).map(|seq| {
        let text = if seq == 153 { "ask 3 waits for you".to_string() } else { format!("Mail {seq}\nof the shed") };
        json!({"seq": seq, "at": mailed(seq - 1), "from": "yardmaster", "to": "jo", "read": true, "text": text})
    }).collect());
    let first: Vec<String> = (151..=200u64)
        .map(|seq| {
            if seq == 153 {
                "ask 3 waits for you".to_string()
            } else {
                format!("Mail {seq}\nof the shed")
            }
        })
        .collect();
    let shown: Vec<&str> = first.iter().map(String::as_str).collect();
    let (view, cx) = opened(&yard, &shown, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    say("open", &view, cx);
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    cx.run_until_parked();
    say("typed on", &view, cx);
    let before = cx.debug_bounds(W3);
    wait(cx, "older", |cx| texts(&view, cx).len() > 50);
    frames(cx);
    say("older in", &view, cx);
    let after = bounds_of(cx, W3);
    println!("{before:?} {after:?}");
    arrives(&yard, 501, "Landed.", &view, cx);
    frames(cx);
    say("mail", &view, cx);
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    println!("moved by {:?}", before.map(|b| after.top() - b.top()));
    assert_eq!(words3(&view, cx), "not this week");
    assert_eq!(state(&view, cx).1, 1);
    let from = view.read_with(cx, |v, _| v.frame);
    for _ in 0..30 {
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        cx.run_until_parked();
    }
    let to = view.read_with(cx, |v, _| v.frame);
    println!("idle frames {}", to - from);
    end();
}

/// A press on a card, then on to the newest: the wheel, the page key.
#[gpui::test]
fn z18_a_press_on_the_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let long = NEWS.repeat(12);
    let mut said = vec!["one", "ask 3 waits for you"];
    said.extend((0..6).map(|_| long.as_str()));
    let (view, cx) = room(&yard, &said, &[3], (960., 640.), cx);
    for _ in 0..40 {
        wheel(&view, 300., cx);
        if cx
            .debug_bounds("pick bead-a 3 2")
            .is_some_and(|b| b.top() > px(60.) && b.bottom() < px(560.))
        {
            break;
        }
    }
    say("top", &view, cx);
    click_on(cx, "pick bead-a 3 2");
    frames(cx);
    say("pressed", &view, cx);
    for _ in 0..10 {
        wheel(&view, -600., cx);
    }
    say("wheeled", &view, cx);
    println!("line focused {}", line_focused(&view, cx));
    assert!(state(&view, cx).0);
    arrives(&yard, 40, &long, &view, cx);
    frames(cx);
    say("mail", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
}

/// A message sent after the card was left, with one that came meanwhile.
#[gpui::test]
fn z19_sent_after(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you"],
        &[3],
        (960., 640.),
        cx,
    );
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    let long = NEWS.repeat(12);
    arrives(&yard, 40, &long, &view, cx);
    frames(cx);
    cx.simulate_keystrokes("escape escape");
    frames(cx);
    say("left", &view, cx);
    assert!(line_focused(&view, cx));
    yard.answer("Mail", "{}");
    cx.simulate_input("What of it?");
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    for _ in 0..20 {
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(5));
    }
    let data = json!({"to": "yardmaster", "text": "What of it?"});
    yard.emit(&json!({"seq": 41, "kind": "mail", "actor": "jo", "data": data, "at": "2026-10-08T09:42:00Z"}).to_string());
    wait(cx, "mine", |cx| {
        texts(&view, cx).last().map(String::as_str) == Some("What of it?")
    });
    frames(cx);
    say("sent", &view, cx);
    println!(
        "line {:?} asked {:?} texts {:?}",
        typed(&view, cx),
        yard.asked("Mail"),
        texts(&view, cx)
            .iter()
            .map(|t| t.chars().take(12).collect::<String>())
            .collect::<Vec<_>>()
    );
    assert_eq!(state(&view, cx), (true, 0, false));
}

/// A yard whose bead-s is parked, open in Decide or on its page.
fn parked<'a>(
    yard: &Yard,
    body: usize,
    page: bool,
    size: (f32, f32),
    text: u8,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_with_long_moves(yard);
    let bead = "bead-s";
    let mut full: Value =
        serde_json::from_str(&bead_parked(bead, "Release the autumn timetable")).unwrap();
    full["result"]["body"] = json!("The link was made in the spring. ".repeat(body).trim());
    yard.answer_for("Bead", "bead", bead, &full.to_string());
    let board: Value = serde_json::from_str(&parked_board_long()).unwrap();
    let row = board["result"][2].clone();
    yard.answer_for(
        "BeadMoves",
        "bead",
        bead,
        &json!({ "result": row }).to_string(),
    );
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    if page {
        view.update_in(cx, |v, window, cx| {
            v.select(Selected::Bead(bead.into()), window, cx)
        });
    } else {
        to_decisions(&view, cx);
        open_band(&view, cx, bead);
    }
    wait(cx, "the bead", |cx| has_bead(&view, cx, bead));
    cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    frames(cx);
    view.update(cx, |v, cx| {
        let settings = v.settings.clone();
        v.set(Settings { text, ..settings }, cx)
    });
    frames(cx);
    (view, cx)
}

fn parked_say(what: &str, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    frames(cx);
    let of = |cx: &mut VisualTestContext, at: &'static str| {
        cx.debug_bounds(at).map(|b| (b.top(), b.bottom()))
    };
    let (d, w, pinned, refused, r2) = (
        of(cx, "decide move bead-s 1"),
        of(cx, "waiting move bead-s 1"),
        of(cx, "decide pinned"),
        of(cx, "waiting refused bead-s"),
        of(cx, "pinned refused bead-s 0"),
    );
    view.read_with(cx, |v, _| {
        let b = v.decision.bounds();
        println!("{what}: frame {} mode {:?} offset {:?} max {:?} pane {:?}..{:?} move {d:?} / {w:?} pinned {pinned:?} refused {refused:?} {r2:?} foot shows {} notice {:?}",
            v.frame, v.mode(), v.decision.offset().y, v.decision.max_offset().y, b.top(), b.bottom(), v.card_foot_shows.get(), v.model.as_ref().unwrap().notice.text);
    });
}

fn off(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> gpui::Pixels {
    view.read_with(cx, |v, _| v.decision.offset().y)
}

fn put(view: &Entity<Footplate>, y: f32, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::point(px(0.), px(y)));
        cx.notify();
    });
    frames(cx);
}

/// A pick where the moves are in view already moves nothing.
#[gpui::test]
fn z17a_pick_in_view_low(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = parked(&yard, 40, false, (624., 418.), 16, cx);
    parked_say("open", &view, cx);
    let max = view.read_with(cx, |v, _| f32::from(v.decision.max_offset().y));
    let mut bad = Vec::new();
    for back in [0., 10., 20., 30., 40., 50., 60., 80., 100.] {
        put(&view, -(max - back), cx);
        parked_say(&format!("back {back}"), &view, cx);
        let before = off(&view, cx);
        let pane = view.read_with(cx, |v, _| v.decision.bounds());
        let seen = (1..=6).all(|n| {
            let at: &'static str = Box::leak(format!("decide move bead-s {n}").into_boxed_str());
            cx.debug_bounds(at)
                .is_some_and(|b| b.top() >= pane.top() && b.bottom() <= pane.bottom())
        });
        cx.simulate_keystrokes("1");
        let_go(cx, "1");
        parked_say("picked", &view, cx);
        let after = off(&view, cx);
        println!(
            "back {back}: all six seen {seen} moved by {:?}",
            after - before
        );
        if seen && after != before {
            bad.push((back, after - before));
        }
        cx.simulate_keystrokes("2");
        let_go(cx, "2");
        frames(cx);
    }
    let_go(cx, "9");
    put(&view, 0., cx);
    cx.simulate_keystrokes("9");
    let_go(cx, "9");
    parked_say("nine, of six", &view, cx);
    assert!(bad.is_empty(), "{bad:?}");
    end();
}

/// Where a foot is pinned nothing moves.
#[gpui::test]
fn z17b_pick_pinned(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = parked(&yard, 120, false, (960., 640.), 16, cx);
    parked_say("open", &view, cx);
    assert!(drawn(cx, "decide pinned"));
    let mut bad = Vec::new();
    for y in [0., -100., -200., -300.] {
        put(&view, y, cx);
        let before = off(&view, cx);
        let pinned = drawn(cx, "decide pinned");
        cx.simulate_keystrokes("1");
        let_go(cx, "1");
        parked_say(&format!("picked at {y}"), &view, cx);
        println!("pinned {pinned} moved {:?}", off(&view, cx) - before);
        if pinned && off(&view, cx) != before {
            bad.push(y);
        }
        cx.simulate_keystrokes("2");
        let_go(cx, "2");
        frames(cx);
    }
    put(&view, -50., cx);
    let before = off(&view, cx);
    yard.answer(
        "MoveBead",
        &json!({"error": {"code": "error", "message": "the bead was moved meanwhile"}}).to_string(),
    );
    cx.simulate_keystrokes("enter");
    wait(cx, "the refusal", |cx| {
        view.read_with(cx, |v, _| !v.refused.is_empty())
    });
    parked_say("refused", &view, cx);
    if off(&view, cx) != before {
        bad.push(1.);
    }
    assert!(bad.is_empty(), "{bad:?}");
    end();
}

/// On the bead's page.
#[gpui::test]
fn z17c_pick_on_page(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = parked(&yard, 120, true, (624., 418.), 16, cx);
    wait(cx, "moves", |cx| drawn(cx, "waiting move bead-s 1"));
    parked_say("page", &view, cx);
    cx.simulate_keystrokes("1");
    let_go(cx, "1");
    parked_say("picked", &view, cx);
    yard.answer(
        "MoveBead",
        &json!({"error": {"code": "error", "message": "the bead was moved meanwhile"}}).to_string(),
    );
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    wait(cx, "the refusal", |cx| {
        view.read_with(cx, |v, _| !v.refused.is_empty())
    });
    parked_say("refused", &view, cx);
    println!("asked {:?}", yard.asked("MoveBead"));
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    let r = cx.debug_bounds("waiting refused bead-s");
    println!("{r:?} {pane:?}");
    // Then Decide on another card: nothing kept scrolls it.
    to_decisions(&view, cx);
    open_band(&view, cx, "bead-o");
    parked_say("decide", &view, cx);
    let seen = r.is_some_and(|r| r.top() >= pane.top() && r.bottom() <= pane.bottom());
    assert!(seen, "the refusal is out of view");
}

/// The refusal that came while the settings stood over the card.
#[gpui::test]
fn z20a_refused_under_settings(cx: &mut TestAppContext) {
    under_settings(settings::TEXT_MAX, cx);
}
#[gpui::test]
fn z20b_refused_under_settings(cx: &mut TestAppContext) {
    under_settings(18, cx);
}
fn under_settings(size: u8, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start();
    let (view, cx) = super::read_first::in_a_low_pane(
        &yard,
        &dir.path().join("footplate/settings.json"),
        size,
        cx,
    );
    yard.answer("DeclineAsk", r#"{"error": "airy is no peer of this yard"}"#);
    cx.simulate_keystrokes("d");
    let_go(cx, "d");
    frames(cx);
    cx.simulate_input("not this week");
    frames(cx);
    // The answer comes once the settings stand.
    view.update_in(cx, |v, window, cx| v.decide(window, cx));
    view.update_in(cx, |v, window, cx| {
        v.decision.set_offset(gpui::Point::default());
        v.toggle_settings(window, cx)
    });
    wait(cx, "the refusal", |cx| {
        !refused_of(&view, cx, "bead-s", 7).is_empty()
    });
    frames(cx);
    println!(
        "sheet {} asked {:?} notice {:?}",
        view.read_with(cx, |v, _| v.sheet_open()),
        yard.asked("DeclineAsk").len(),
        notice(&view, cx)
    );
    view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
    frames(cx);
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    let refused = ["pinned refused bead-s 7", "refused bead-s 7"].map(|at| cx.debug_bounds(at));
    println!(
        "pane {pane:?} refused {refused:?} offset {:?} pinned {}",
        off(&view, cx),
        drawn(cx, "decide pinned")
    );
    assert!(
        refused
            .iter()
            .flatten()
            .any(|at| at.top() >= pane.top() && at.bottom() <= pane.bottom())
    );
    end();
}

/// The yardmaster's column beside Build.
#[gpui::test]
fn z14_beside_build(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    yard.answer("UserAsks", &queue(&[queued(3), queued(4)]));
    yard.answer("Bead", &bead_three());
    let said = ["one", "ask 3 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    to_timetable(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(
            Selected::Flow("yardr".into(), "default".into(), String::new()),
            window,
            cx,
        )
    });
    wait(cx, "the flow", |cx| drawn(cx, "flow strip default"));
    click_on(cx, "flow build");
    wait(cx, "the line", |cx| drawn(cx, "build stage new"));
    wait(cx, "the card", |cx| drawn(cx, "inline card bead-a 3"));
    frames(cx);
    focus_the_line(&view, cx);
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    let stood = bounds_of(cx, W3).top();
    let long = NEWS.repeat(12);
    for n in 0..4 {
        arrives(&yard, 40 + n, &long, &view, cx);
        frames(cx);
    }
    say("mail", &view, cx);
    assert_eq!(bounds_of(cx, W3).top(), stood);
    assert_eq!(state(&view, cx), (false, 4, true));
    cx.simulate_input(" week");
    assert_eq!(words3(&view, cx), "not this week");
    // To the line's own place and back: the column opens at its newest.
    cx.simulate_keystrokes("escape escape");
    frames(cx);
    say("esc", &view, cx);
    click_on(cx, "jump newest");
    frames(cx);
    say("jumped", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    arrives(&yard, 60, &long, &view, cx);
    frames(cx);
    say("mail", &view, cx);
    assert_eq!(state(&view, cx), (true, 0, false));
    let from = view.read_with(cx, |v, _| v.frame);
    for _ in 0..30 {
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        cx.run_until_parked();
    }
    println!("idle {}", view.read_with(cx, |v, _| v.frame) - from);
    end();
}

/// A new ask, its mail and its card, while another card is typed on.
fn new_ask(mail_first: bool, cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    let mut whole: Value = serde_json::from_str(&bead_three()).unwrap();
    let mut one = whole.clone();
    one["result"]["asks"] = json!([whole["result"]["asks"][0]]);
    yard.answer("Bead", &one.to_string());
    let said = ["one", "ask 3 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(860.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    let at = bounds_of(cx, W3).center();
    cx.simulate_click(at, gpui::Modifiers::default());
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    whole["result"]["asks"][1]["context"] = json!(vec![NEWS.repeat(4); 5]);
    let event = json!({"seq": 41, "kind": "asked", "actor": "yardmaster", "bead": "bead-a",
        "data": {"ask": 4, "to": "jo"}, "at": "2026-10-10T12:00:00Z"})
    .to_string();
    let tell = |yard: &Yard| {
        yard.answer("UserAsks", &queue(&[queued(3), queued(4)]));
        yard.answer("Bead", &whole.to_string());
        yard.emit(&event);
    };
    if mail_first {
        arrives(&yard, 40, "bead-a ask 4 waits for you", &view, cx);
        say("mail", &view, cx);
        tell(&yard);
    } else {
        tell(&yard);
        for _ in 0..40 {
            cx.run_until_parked();
            thread::sleep(Duration::from_millis(5));
        }
        say("asked", &view, cx);
        arrives(&yard, 42, "bead-a ask 4 waits for you", &view, cx);
    }
    noted(&yard, 45, "bead-a");
    wait_reread(cx, "card 4", |cx| {
        view.read_with(cx, |v, _| {
            v.inline_cards.contains_key(&("bead-a".to_string(), 4))
        })
    });
    frames(cx);
    for _ in 0..20 {
        cx.executor().advance_clock(model::READ_INTERVAL / 10);
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(5));
    }
    frames(cx);
    say("card 4", &view, cx);
    println!(
        "reads {} card 4 {:?}",
        yard.asked("Bead").len(),
        cx.debug_bounds("inline card bead-a 4")
    );
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    assert_eq!(words3(&view, cx), "not this week");
    end();
}
#[gpui::test]
fn z22a_new_ask_mail_first(cx: &mut TestAppContext) {
    new_ask(true, cx);
}
#[gpui::test]
fn z22b_new_ask_first(cx: &mut TestAppContext) {
    new_ask(false, cx);
}

/// A reader scrolled up, mail counted, then Decide, more mail, and back.
#[gpui::test]
fn z21_count_away(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let long = NEWS.repeat(12);
    let mut said = vec!["one", "ask 3 waits for you"];
    said.extend((0..6).map(|_| long.as_str()));
    let (view, cx) = room(&yard, &said, &[3], (960., 640.), cx);
    scroll_up(&view, cx);
    scroll_up(&view, cx);
    scroll_up(&view, cx);
    say("scrolled up", &view, cx);
    assert!(!state(&view, cx).0);
    arrives(&yard, 40, &long, &view, cx);
    frames(cx);
    say("one", &view, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Decision("bead-a".into()), window, cx)
    });
    frames(cx);
    arrives_anywhere(&yard, 41, &long, cx);
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Conversation("yardmaster".into()), window, cx)
    });
    frames(cx);
    say("back", &view, cx);
    println!("mails {}", texts(&view, cx).len());
    assert_eq!(state(&view, cx), (false, 2, true));
}

/// A digit that is no move's.
#[gpui::test]
fn z17d_no_such_move(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = parked(&yard, 40, false, (624., 418.), 16, cx);
    parked_say("open", &view, cx);
    cx.simulate_keystrokes("9");
    let_go(cx, "9");
    parked_say("nine, of six", &view, cx);
    println!(
        "picked {:?}",
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().picked_move("bead-s"))
    );
    assert_eq!(off(&view, cx), px(0.));
}

/// Larger text under the words, at the newest, then typed on.
#[gpui::test]
fn z23_larger_text(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let news = NEWS.repeat(8);
    let (view, cx) = room(
        &yard,
        &["one", "ask 3 waits for you", &news, &news],
        &[3],
        (960., 800.),
        cx,
    );
    scroll_down(&view, cx);
    frames(cx);
    let at = bounds_of(cx, W3).center();
    cx.simulate_click(at, gpui::Modifiers::default());
    cx.simulate_input("not this");
    frames(cx);
    say("before", &view, cx);
    for _ in 0..3 {
        cx.simulate_keystrokes("secondary-+");
        frames(cx);
    }
    say("larger", &view, cx);
    cx.simulate_input(" week");
    frames(cx);
    say("typed", &view, cx);
    assert_eq!(words3(&view, cx), "not this week");
    end();
}

/// The same reader who scrolled up sends a message, with no card: what was so
/// before.
#[gpui::test]
fn z24_sent_scrolled_up(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let long = NEWS.repeat(12);
    let mut said = vec!["one", "ask 3 waits for you"];
    said.extend((0..6).map(|_| long.as_str()));
    let (view, cx) = room(&yard, &said, &[3], (960., 640.), cx);
    scroll_up(&view, cx);
    scroll_up(&view, cx);
    scroll_up(&view, cx);
    say("scrolled up", &view, cx);
    assert!(!state(&view, cx).0);
    focus_the_line(&view, cx);
    yard.answer("Mail", "{}");
    cx.simulate_input("What of it?");
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    for _ in 0..20 {
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(5));
    }
    frames(cx);
    say("sent", &view, cx);
    let data = json!({"to": "yardmaster", "text": "What of it?"});
    yard.emit(&json!({"seq": 41, "kind": "mail", "actor": "jo", "data": data, "at": "2026-10-08T09:42:00Z"}).to_string());
    wait(cx, "mine", |cx| {
        texts(&view, cx).last().map(String::as_str) == Some("What of it?")
    });
    frames(cx);
    say("told", &view, cx);
    println!("texts {}", texts(&view, cx).len());
    end();
}
