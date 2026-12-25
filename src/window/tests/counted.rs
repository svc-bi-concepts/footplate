//! Window tests of the number of what calls the person: every place that shows
//! it of a yard shows the same, whether that yard is open or not, and says in
//! words what it is of. It counts beads and not their questions, and none for a
//! card that ran out.

use super::*;

use super::answer_in_place::queue;
use super::hints::tip_of as tip_under;
use crate::settings::YardOrder;
use crate::window::find_yard::Found;
use crate::window::ui::measured_text;

const NEAR: &str = "this machine";
const SECOND: &str = "second home";

/// An open question on `bead`, which waits until it is dealt with.
fn question(bead: &str, ask: u64) -> Value {
    json!({"bead": bead, "bead_title": "A thing", "topic": "", "ask": ask,
        "question": format!("Go ahead with {ask}?"), "asker": "yardmaster",
        "since": "2026-10-10T10:00:00Z"})
}

/// A general card on `bead`, asked for `minutes` ago: the yard runs it for an
/// hour from then.
fn general(bead: &str, ask: u64, minutes: i64) -> Value {
    let mut card = question(bead, ask);
    card["since"] = json!((chrono::Utc::now() - chrono::TimeDelta::minutes(minutes)).to_rfc3339());
    card["run"] = json!({"command": "systemctl restart board", "back": "",
        "argv": ["systemctl", "restart", "board"], "does": ["Restarts the board"],
        "general": ["systemctl", "restart", "board"]});
    card
}

/// The inbox of jo with `unread` mails.
fn inbox(unread: u64) -> String {
    let mail: Vec<Value> = (0..unread)
        .map(|n| {
            json!({"seq": 40 + n, "from": "assembly", "to": "jo", "text": "Built.",
                "read": false})
        })
        .collect();
    json!({"result": {"mail": mail, "unread": unread, "last": 39 + unread,
        "from": ["assembly"]}})
    .to_string()
}

/// `count` things in words, or nothing of them.
fn some(count: usize, one: &str, many: &str) -> Option<String> {
    match count {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {many}")),
    }
}

/// Every place that says what calls the person in `yard` says `decisions`
/// beads and `mail` mails: the one yard of the two where anything waits, so
/// that the dock and the tray have its number too.
fn agrees(
    view: &Entity<Footplate>,
    yard: &str,
    (decisions, mail): (usize, usize),
    cx: &mut VisualTestContext,
) {
    let at = |place: &str| format!("{place} of {yard}, {decisions} and {mail}");
    let number = (decisions + mail).to_string();
    let decided = some(decisions, "decision", "decisions");
    let mailed = some(mail, "mail", "mail");
    let joined = |parts: [&Option<String>; 2], with: &str| {
        let parts: Vec<&str> = parts.into_iter().flatten().map(String::as_str).collect();
        parts.join(with)
    };
    let dotted = joined([&decided, &mailed], " \u{b7} ");
    let line = joined([&mailed, &decided], ", ");

    // The dock, and the tray's number, words and row.
    assert_eq!(badge_of(view, cx).to_string(), number, "{}", at("the dock"));
    let (title, rows) = tray_of(view, cx).unwrap();
    assert_eq!(title.trim(), number, "{}", at("the tray"));
    let row = format!("{yard} \u{b7} {line}");
    assert!(rows.contains(&row), "{}: {rows:?}", at("the tray's row"));
    let tip = tip_of(view, cx).unwrap();
    assert!(tip.ends_with(&line), "{}: {tip}", at("the tray's words"));

    // The switcher's row, with what a list that is searched says of the yard.
    cx.simulate_keystrokes("secondary-y");
    let count = format!("switch count {yard}");
    assert_eq!(
        tip_under(cx, &count).as_ref(),
        Some(&dotted),
        "{}",
        at(&count)
    );
    assert_eq!(measured_text(&count).0, number, "{}", at(&count));
    cx.simulate_keystrokes("escape");
    let found = Found {
        yard: yard.into(),
        head: None,
        bead: None,
    };
    let words = view.update(cx, |v, _| {
        v.settings.yard_order = YardOrder::Beads;
        v.found_words(&found).unwrap()
    });
    let to_decide = some(decisions, "to decide", "to decide").unwrap();
    assert!(words.starts_with(&to_decide), "{}: {words}", at("found"));

    // All Yards, which stands in Lines.
    let before = open_yard(view, cx);
    to_timetable(view, cx);
    view.update_in(cx, |v, window, cx| v.select(Selected::AllYards, window, cx));
    let count = format!("all yards count {yard}");
    assert_eq!(
        tip_under(cx, &count).as_ref(),
        Some(&dotted),
        "{}",
        at(&count)
    );
    assert_eq!(measured_text(&count).0, number, "{}", at(&count));

    // Decide of the other yard says where something waits.
    if before != yard {
        let waits = view.read_with(cx, |v, _| v.waits_elsewhere());
        assert_eq!(
            waits,
            [(yard.to_string(), decisions)],
            "{}",
            at("elsewhere")
        );
        return;
    }
    // And what the open yard alone has: Lines' banner, the Decide tile and
    // the head over the questions.
    to_departures(cx);
    assert!(drawn(cx, "waits banner"));
    assert_eq!(measured_text("waits banner decide").0, to_decide);
    let tile = tip_under(cx, "rail decisions").unwrap();
    assert!(
        tile.ends_with(&format!(" \u{b7} {}", decided.unwrap())),
        "{}: {tile}",
        at("the tile")
    );
    assert!(drawn(cx, "rail dot decisions"));
    to_decisions(view, cx);
    assert!(drawn(cx, "decide waiting count"));
    assert_eq!(
        measured_text("decide waiting count").0,
        decisions.to_string(),
        "{}",
        at("Decide's head")
    );
}

/// What calls the person in one yard, as the queue, the mail and the time
/// change it: a card that ran out beside a fresh one, then a bead with two
/// questions, then mail, then the end of the fresh one's hour. `open` says
/// whether it is the open yard's or the other's.
fn one_count_everywhere(open: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    for yard in [&near, &second] {
        a_yard_of_jo(yard);
        yard.answer("UserInbox", &inbox(0));
        yard.answer("UserAsks", &queue(&[]));
        // With the call, so that Lines counts what Decide does.
        yard.answer("Waiting", r#"{"result": []}"#);
    }
    let (yard, name) = match open {
        true => (&near, NEAR),
        false => (&second, SECOND),
    };
    let mut asks = vec![general("yd-old", 1, 300), general("yd-new", 2, 19)];
    yard.answer("UserAsks", &queue(&asks));
    let file = two_yards(dir.path(), &second);
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let said = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.yard_waits(name));
    wait(cx, "the fresh card", |cx| said(cx) == "1 decision");
    agrees(&view, name, (1, 0), cx);

    // Two questions on one bead are one more, not two.
    asks.extend([question("yd-two", 3), question("yd-two", 4)]);
    yard.answer("UserAsks", &queue(&asks));
    yard.emit(r#"{"seq": 31, "kind": "noted", "actor": "yardmaster", "bead": "yd-two", "data": {"note": 4}, "at": "2026-10-08T09:31:00Z"}"#);
    wait_reread(cx, "the two questions", |cx| said(cx) == "2 decisions");
    agrees(&view, name, (2, 0), cx);
    if open {
        // The head's own words say why more rows stand under it.
        assert!(drawn(cx, "decide row yd-two 3") && drawn(cx, "decide row yd-two 4"));
        let tip = tip_under(cx, "decide waiting").unwrap();
        assert!(tip.starts_with("2 beads with 3 questions"), "{tip}");
    }

    for (seq, text) in [(41, "Built."), (42, "Tested.")] {
        yard.emit(&mail_event(seq, "assembly", text));
    }
    wait_reread(cx, "the mail", |cx| said(cx) == "2 mail, 2 decisions");
    agrees(&view, name, (2, 2), cx);

    // The hour ends with no word of the yard.
    let then = chrono::Utc::now() + chrono::TimeDelta::minutes(42);
    view.update(cx, |v, cx| v.run_outs_at(then, cx));
    cx.run_until_parked();
    agrees(&view, name, (1, 2), cx);
    if !open {
        // Opened, the yard shows what was said of it.
        cx.simulate_keystrokes("secondary-2");
        assert_eq!(open_yard(&view, cx), SECOND);
        cx.run_until_parked();
        view.update(cx, |v, cx| v.run_outs_at(then, cx));
        agrees(&view, name, (1, 2), cx);
    }
}

#[gpui::test]
fn the_open_yard_has_one_count_everywhere(cx: &mut TestAppContext) {
    one_count_everywhere(true, cx);
}

#[gpui::test]
fn a_yard_that_is_not_open_has_one_count_everywhere(cx: &mut TestAppContext) {
    one_count_everywhere(false, cx);
}
