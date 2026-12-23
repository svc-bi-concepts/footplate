//! Window tests of a conversation with a card in it that is typed on: that the
//! card stays where it is, whatever arrives and whatever stands over it for a
//! while, since a field that is not drawn takes no letter. And that nothing is
//! held once the card is out of view or left.

use super::*;

use super::answer_in_place::{queue, queued};
use super::decide_cards::let_go;
use super::decide_list::next_frame;
use super::read_first::{frames, noted};
#[cfg(unix)]
use super::seams::{lost_and_found, watched};
use super::unlock_ends::reads_anew;

const WORDS: &str = "words bead-a 3";

/// A mail that fills most of the window.
fn long() -> String {
    "The link was made in the spring and has carried little. ".repeat(12)
}

/// Ask 3 in a conversation with `under` long mails under it, in a yard of jo's.
fn talk(yard: &Yard, under: usize) -> Vec<String> {
    a_yard_of_jo(yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let mut said = vec!["one".to_string(), "ask 3 waits for you".to_string()];
    said.extend((0..under).map(|_| long()));
    mails(yard, &said.iter().map(String::as_str).collect::<Vec<_>>());
    said
}

fn talk_open<'a>(
    yard: &Yard,
    under: usize,
    size: (f32, f32),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let said = talk(yard, under);
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    let (view, cx) = opened(yard, &said, cx);
    cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    // The frame after the one that had the new size puts it at its newest.
    cx.update(|window, _| window.refresh());
    frames(cx);
    (view, cx)
}

/// Types on the card of ask 3, and gives where its field stands.
fn typed_on(cx: &mut VisualTestContext) -> gpui::Pixels {
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    bounds_of(cx, WORDS).top()
}

/// The rest of the words is typed, a letter at a time, and all of it is on the
/// card.
fn takes_the_rest(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    for letter in ["space", "w", "e", "e", "k"] {
        cx.simulate_keystrokes(letter);
        let_go(cx, letter);
        frames(cx);
    }
    let words = view.read_with(cx, |v, cx| {
        let card = v.inline_cards.get(&("bead-a".to_string(), 3));
        card.map(|card| card.typed(cx))
    });
    assert_eq!(words.as_deref(), Some("not this week"));
    assert!(in_view(view, cx));
}

/// Whether the field of ask 3 is whole in view.
fn in_view(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> bool {
    let pane = view.read_with(cx, |v, _| v.mail.viewport_bounds());
    drawn(cx, WORDS) && {
        let at = bounds_of(cx, WORDS);
        at.top() >= pane.top() && at.bottom() <= pane.bottom()
    }
}

fn arrives(yard: &Yard, seq: u64, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    let shown = texts(view, cx).len();
    tells_of(yard, seq);
    wait(cx, "the mail", |cx| texts(view, cx).len() > shown);
    frames(cx);
}

fn tells_of(yard: &Yard, seq: u64) {
    let data = json!({"to": "jo", "to_user": true, "text": long()});
    let mail = json!({"seq": seq, "kind": "mail", "actor": "yardmaster",
        "data": data, "at": "2026-10-08T09:41:00Z"});
    yard.emit(&mail.to_string());
}

/// Whether the conversation stands at its newest, and what its jump control
/// counts below.
fn stands(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (bool, usize) {
    view.read_with(cx, |v, _| (v.at_bottom(), v.new_below))
}

fn wheel(view: &Entity<Footplate>, by: f32, cx: &mut VisualTestContext) {
    let pane = view.read_with(cx, |v, _| v.mail.viewport_bounds());
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(pane.right() - px(6.), pane.center().y),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(by))),
        ..Default::default()
    });
    frames(cx);
}

/// Go to… over the card gives it the keys back: mail that arrives meanwhile
/// leaves it where it stood.
#[gpui::test]
fn what_stands_over_a_card_gives_it_back_where_it_stood(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = talk_open(&yard, 0, (960., 640.), cx);
    let stood = typed_on(cx);
    cx.simulate_keystrokes("secondary-k");
    frames(cx);
    for seq in 40..44 {
        arrives(&yard, seq, &view, cx);
    }
    cx.simulate_keystrokes("escape");
    frames(cx);
    assert_eq!(bounds_of(cx, WORDS).top(), stood);
    assert_eq!(stands(&view, cx), (false, 4));
    takes_the_rest(&view, cx);
}

/// A yard lost and found is read anew, its mail with it: the card that is typed
/// on is come back to, though it stands above the newest. The same where the yard
/// goes away once more before its mail was read, the second time of `twice`.
#[cfg(unix)]
fn found_again(twice: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        talk(&yard, 6);
        yard
    };
    let mut yard = start();
    let (view, cx) = watched(&dir, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    typed_on(cx);
    if twice {
        let goes = || {
            let yard = start();
            yard.answer_nothing("Conversation");
            yard
        };
        yard = lost_and_found(yard, goes, &view, cx);
        frames(cx);
    }
    let _yard = lost_and_found(yard, start, &view, cx);
    wait(cx, "the mail", |cx| !texts(&view, cx).is_empty());
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    takes_the_rest(&view, cx);
}

#[cfg(unix)]
#[gpui::test]
fn a_card_that_is_typed_on_is_in_view_in_a_yard_found_again(cx: &mut TestAppContext) {
    found_again(false, cx);
}

#[cfg(unix)]
#[gpui::test]
fn a_card_that_is_typed_on_is_in_view_in_a_yard_found_the_second_time(cx: &mut TestAppContext) {
    found_again(true, cx);
}

/// Text made bigger twice before a frame was shown brings the line that is typed
/// into view once, and not twice as far.
#[gpui::test]
fn text_made_bigger_at_once_keeps_the_line_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    let mut more: Value = serde_json::from_str(&bead_three()).unwrap();
    more["result"]["asks"][0]["context"] = json!(vec![long(); 10]);
    yard.answer("Bead", &more.to_string());
    let long = long();
    let mut said = vec![long.as_str(); 3];
    said.push("ask 3 waits for you");
    said.extend([long.as_str(); 8]);
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(700.), px(440.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    assert!(in_view(&view, cx));
    for _ in 0..2 {
        cx.simulate_keystrokes("secondary-+");
        let_go(cx, "+");
    }
    frames(cx);
    assert!(in_view(&view, cx));
    takes_the_rest(&view, cx);
}

/// A bead read again makes the card under the one that is typed on taller, and
/// moves nothing.
#[gpui::test]
fn a_bead_read_again_leaves_the_words_where_they_are_typed(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3), queued(4)]));
    yard.answer("Bead", &bead_three());
    let said = ["one", "ask 3 waits for you", "ask 4 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(860.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    // A press, since the walk by F6 begins at the card's top.
    let field = bounds_of(cx, WORDS).center();
    cx.simulate_click(field, gpui::Modifiers::default());
    cx.simulate_input("not this");
    frames(cx);
    let stood = bounds_of(cx, WORDS).top();
    assert_eq!(stands(&view, cx), (true, 0));
    let mut more: Value = serde_json::from_str(&bead_three()).unwrap();
    more["result"]["asks"][1]["context"] = json!(vec![long(); 3]);
    yard.answer("Bead", &more.to_string());
    let reads = yard.asked("Bead").len();
    noted(&yard, 41, "bead-a");
    wait(cx, "the bead read again", |_| {
        yard.asked("Bead").len() > reads
    });
    frames(cx);
    assert!(!stands(&view, cx).0, "the card under it grew");
    assert_eq!(bounds_of(cx, WORDS).top(), stood);
    takes_the_rest(&view, cx);
}

/// A lower window keeps the card that is typed on in view, and the newest with
/// it where both have room. The field is drawn in the first frame too: a letter
/// that comes then is taken.
fn lower(under: usize, high: f32, newest: bool, cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = talk_open(&yard, under, (960., 800.), cx);
    let field = bounds_of(cx, WORDS).center();
    cx.simulate_click(field, gpui::Modifiers::default());
    cx.simulate_input("not this");
    frames(cx);
    assert_eq!(stands(&view, cx), (true, 0));
    cx.simulate_resize(gpui::size(px(960.), px(high)));
    assert!(drawn(cx, WORDS));
    frames(cx);
    assert!(in_view(&view, cx));
    assert_eq!(stands(&view, cx), (newest, 0));
    takes_the_rest(&view, cx);
}

#[gpui::test]
fn a_lower_window_keeps_a_card_over_long_mail(cx: &mut TestAppContext) {
    lower(2, 480., false, cx);
}

#[gpui::test]
fn a_lower_window_keeps_a_card_at_the_newest(cx: &mut TestAppContext) {
    lower(0, 480., true, cx);
}

/// At its newest the lowest window would show the card's end alone, without the
/// line that is typed.
#[gpui::test]
fn the_lowest_window_keeps_the_line_of_a_card(cx: &mut TestAppContext) {
    lower(1, super::super::WINDOW_MIN_H, false, cx);
}

/// Not for one frame is the field out of view as a window is made lower and
/// higher by hand, whether its card stands at the newest or above long mail.
#[gpui::test]
fn a_card_stays_drawn_as_the_window_is_dragged(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = talk_open(&yard, 2, (960., 800.), cx);
    let field = bounds_of(cx, WORDS).center();
    cx.simulate_click(field, gpui::Modifiers::default());
    cx.simulate_input("not this");
    frames(cx);
    assert_eq!(stands(&view, cx), (true, 0));
    let down = (0..20).map(|step| 784 - 16 * step);
    let up = (0..20).map(|step| 496 + 16 * step);
    for high in down.chain(up) {
        cx.simulate_resize(gpui::size(px(960.), px(high as f32)));
        for frame in 0..3 {
            assert!(drawn(cx, WORDS), "{high} {frame}");
            next_frame(cx);
        }
    }
    takes_the_rest(&view, cx);
}

/// A card at the foot of the view, with long mail above it and under it, is come
/// back to where the window is so low at once that it would stand under its edge.
#[gpui::test]
fn a_much_lower_window_keeps_a_card_at_its_foot(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let more = long();
    let mut said = vec![more.as_str(); 4];
    said.push("ask 3 waits for you");
    said.extend([more.as_str(); 4]);
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(860.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    cx.simulate_keystrokes("f6 i");
    cx.simulate_input("not this");
    frames(cx);
    let foot = view.read_with(cx, |v, _| v.mail.viewport_bounds().bottom());
    let by = foot - px(12.) - bounds_of(cx, WORDS).bottom();
    wheel(&view, by.into(), cx);
    assert_eq!(bounds_of(cx, WORDS).bottom(), foot - px(12.));
    assert_eq!(stands(&view, cx), (false, 0));
    cx.simulate_resize(gpui::size(px(960.), px(480.)));
    frames(cx);
    takes_the_rest(&view, cx);
}

/// An ask that is dealt with elsewhere while something stands over its card
/// holds nothing more: mail is followed again.
#[gpui::test]
fn a_card_that_is_gone_under_a_sheet_holds_no_mail(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = talk_open(&yard, 0, (960., 640.), cx);
    cx.simulate_keystrokes("f6");
    frames(cx);
    cx.simulate_keystrokes("secondary-k");
    frames(cx);
    let mut gone = queued(3);
    gone["state"] = json!("answered");
    gone["answer"] = json!({"pick": 1, "by": "jo", "at": "2026-10-10T12:00:00Z"});
    reads_anew(&yard, (&[], &[gone]), &view, cx);
    frames(cx);
    assert_eq!(stands(&view, cx), (true, 0));
    for seq in 40..42 {
        arrives(&yard, seq, &view, cx);
    }
    assert_eq!(stands(&view, cx), (true, 0));
}

/// A card out of view holds nothing, though it has the keys still: the person
/// went on to the newest, which mail is followed at.
#[gpui::test]
fn a_card_out_of_view_holds_no_mail(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = talk_open(&yard, 6, (960., 640.), cx);
    cx.simulate_keystrokes("f6");
    frames(cx);
    assert_eq!(stands(&view, cx), (false, 0));
    for _ in 0..20 {
        wheel(&view, -600., cx);
    }
    assert!(!drawn(cx, WORDS));
    assert_eq!(stands(&view, cx), (true, 0));
    arrives(&yard, 40, &view, cx);
    assert_eq!(stands(&view, cx), (true, 0));
    let held = view.read_with(cx, |v, _| v.inline_keys.clone());
    assert_eq!(held, Some(("bead-a".to_string(), 3)));
}

/// A message that is sent is in view, wherever the conversation stood: held by a
/// card that was left since, or scrolled up.
fn sent_in_view(card: bool, cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = talk_open(&yard, if card { 0 } else { 6 }, (960., 640.), cx);
    if card {
        typed_on(cx);
        arrives(&yard, 40, &view, cx);
        cx.simulate_keystrokes("escape escape");
        frames(cx);
        assert_eq!(stands(&view, cx), (false, 1));
    } else {
        scroll_up(&view, cx);
        assert_eq!(stands(&view, cx), (false, 0));
    }
    assert!(line_focused(&view, cx));
    yard.answer("Mail", "{}");
    cx.simulate_input("What of it?");
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    frames(cx);
    assert_eq!(stands(&view, cx), (true, 0));
    wait(cx, "the call", |_| !yard.asked("Mail").is_empty());
    let data = json!({"to": "yardmaster", "text": "What of it?"});
    let mail = json!({"seq": 41, "kind": "mail", "actor": "jo",
        "data": data, "at": "2026-10-08T09:42:00Z"});
    yard.emit(&mail.to_string());
    wait(cx, "the mail", |cx| {
        texts(&view, cx).last().map(String::as_str) == Some("What of it?")
    });
    frames(cx);
    assert_eq!(stands(&view, cx), (true, 0));
}

#[gpui::test]
fn a_message_sent_after_a_card_was_left_is_in_view(cx: &mut TestAppContext) {
    sent_in_view(true, cx);
}

#[gpui::test]
fn a_message_sent_by_a_reader_is_in_view(cx: &mut TestAppContext) {
    sent_in_view(false, cx);
}

/// Mail that arrived while Decide stood in the conversation's place is among
/// what the jump control counts below, once.
#[gpui::test]
fn mail_that_came_while_decide_stood_is_counted(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = talk_open(&yard, 6, (960., 640.), cx);
    for _ in 0..3 {
        scroll_up(&view, cx);
    }
    arrives(&yard, 40, &view, cx);
    assert_eq!(stands(&view, cx), (false, 1));
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Decision("bead-a".into()), window, cx)
    });
    frames(cx);
    tells_of(&yard, 41);
    // The events come in their order: past this one the mail is there.
    let reads = yard.asked("Bead").len();
    noted(&yard, 42, "bead-a");
    wait(cx, "the bead read again", |_| {
        yard.asked("Bead").len() > reads
    });
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Conversation("yardmaster".into()), window, cx)
    });
    frames(cx);
    assert_eq!(stands(&view, cx), (false, 2));
}
