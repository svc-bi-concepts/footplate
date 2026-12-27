#![allow(dead_code)]
use super::*;

use super::answer_in_place::{queue, queued, to_page};
use super::decide_cards::let_go;
use super::decide_list::next_frame;
use super::declines::focus_the_line;
use super::read_first::{asks_for, command_of, frames};

type V = Entity<Footplate>;

fn text(view: &V, size: u8, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        let settings = v.settings.clone();
        v.set(Settings { text: size, ..settings }, cx)
    });
    frames(cx);
}

const LONG: &str = "The link was made in the spring and has carried little. ";

/// Opens one of the kinds with its field in use.
fn open<'a>(
    kind: &'static str,
    yard: &Yard,
    file: &std::path::Path,
    (w, h): (f32, f32),
    size: u8,
    cx: &'a mut TestAppContext,
) -> (V, &'static str, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    let small = gpui::size(px(w), px(h));
    match kind {
        "question" => {
            yard.answer("UserAsks", &long_asks());
            for (bead, ask, question) in [
                ("yd-p1js", 31590, "Do we cut it out in place?"),
                ("yardr-55a8", 31600, "Should the yard also send work?"),
            ] {
                yard.answer_for("Bead", "bead", bead, &long_bead(bead, ask, question));
            }
            let (view, cx) = opened(yard, &["Shall I land it?"], cx);
            cx.simulate_resize(small);
            to_decisions(&view, cx);
            wait(cx, "the card", |cx| has_bead(&view, cx, "yd-p1js"));
            text(&view, size, cx);
            cx.simulate_keystrokes("i");
            frames(cx);
            (view, "words yd-p1js 31590", cx)
        }
        "decline" => {
            asks_for(yard, &command_of(60), &["airy asks for it."; 8]);
            let (view, cx) = opened_on_the_ask(env_on(yard, file), file, cx);
            cx.simulate_resize(small);
            text(&view, size, cx);
            cx.simulate_keystrokes("d");
            let_go(cx, "d");
            frames(cx);
            (view, "words bead-s 7", cx)
        }
        "inline" | "page" => {
            yard.answer("UserAsks", &queue(&[queued(3)]));
            yard.answer("Bead", &bead_three());
            let said = ["one", "ask 3 waits for you"];
            mails(yard, &said);
            let (view, cx) = opened(yard, &said, cx);
            cx.simulate_resize(small);
            wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
            if kind == "page" {
                to_page(&view, "bead-a", cx);
            }
            text(&view, size, cx);
            cx.simulate_keystrokes("f6 i");
            frames(cx);
            (view, "words bead-a 3", cx)
        }
        "aside" => {
            let queue = json!({"result": {"open": [queued(3)], "decided": [queued_run("put aside", false)]}});
            yard.answer("UserAsks", &queue.to_string());
            let mut bead: Value = serde_json::from_str(&bead_run()).unwrap();
            bead["result"]["asks"][0]["state"] = json!("put aside");
            bead["result"]["body"] = json!(LONG.repeat(60).trim());
            yard.answer_for("Bead", "bead", "bead-s", &bead.to_string());
            yard.answer_for("Bead", "bead", "bead-a", &bead_three());
            let (view, cx) = opened(yard, &["Shall I land it?"], cx);
            cx.simulate_resize(small);
            to_decisions(&view, cx);
            open_decided(&view, cx, "bead-s", 7);
            wait(cx, "the card", |cx| drawn(cx, "decline bead-s 7"));
            text(&view, size, cx);
            view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
            cx.simulate_keystrokes("d");
            let_go(cx, "d");
            frames(cx);
            (view, "words bead-s 7", cx)
        }
        "parked" | "moves" => {
            a_yard_with_parked_beads(yard);
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            let mut bead: Value =
                serde_json::from_str(&bead_parked("bead-p", "Release the autumn timetable")).unwrap();
            bead["result"]["body"] = json!(LONG.repeat(12).trim());
            yard.answer_for("Bead", "bead", "bead-p", &bead.to_string());
            if kind == "moves" {
                lines_with_parked_beads(yard);
            }
            let (view, cx) = opened(yard, &["Shall I land it?"], cx);
            cx.simulate_resize(gpui::size(px(1280.), px(860.)));
            if kind == "moves" {
                to_timetable(&view, cx);
                view.update_in(cx, |v, window, cx| {
                    v.select(Selected::Bead("bead-p".into()), window, cx)
                });
            } else {
                to_decisions(&view, cx);
                open_band(&view, cx, "bead-p");
            }
            wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-p"));
            cx.simulate_resize(small);
            text(&view, size, cx);
            cx.simulate_keystrokes("i");
            frames(cx);
            wait(cx, "the note line", |cx| drawn(cx, "waiting note bead-p"));
            (view, "waiting note bead-p", cx)
        }
        "mapping" => {
            let (view, cx) = opened_on_a_weighty_mapping_ask(yard, file, cx);
            unlock_as(&view, cx, false, false);
            cx.simulate_resize(small);
            text(&view, size, cx);
            view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
            cx.simulate_keystrokes("1");
            focus_the_line(&view, cx);
            frames(cx);
            (view, "words bead-s 7", cx)
        }
        _ => unreachable!(),
    }
}

struct At {
    pane: (f32, f32),
    field: (f32, f32),
    caret: Option<(f32, f32)>,
    offset: f32,
    pinned: bool,
}

impl At {
    /// The caret's line is in view, and in the field's own.
    fn good(&self) -> bool {
        self.caret.is_some_and(|(top, end)| top >= self.pane.0 - 0.5 && end <= self.pane.1 + 0.5)
    }
    fn say(&self) -> String {
        format!(
            "{} pane {:.0}..{:.0} field {:.0}..{:.0} caret {:?} off {:.0} pinned {}",
            if self.good() { "ok " } else { "BAD" },
            self.pane.0,
            self.pane.1,
            self.field.0,
            self.field.1,
            self.caret.map(|c| (c.0.round(), c.1.round())),
            self.offset,
            self.pinned
        )
    }
}

fn at(view: &V, field: &str, cx: &mut VisualTestContext) -> At {
    let pinned = drawn(cx, "decide pinned");
    let foot = pinned.then(|| f32::from(bounds_of(cx, "decide pinned").top()));
    let words = match drawn(cx, field) {
        true => bounds_of(cx, field),
        false => Bounds::default(),
    };
    view.update_in(cx, |v, window, cx| {
        let inline = v.inline_cards.values().filter_map(|c| c.words.clone())
            .find(|f| f.focus_handle(cx).is_focused(window));
        let chat = v.inline_scroll().is_none() && inline.is_some();
        let b = match chat {
            true => v.mail.viewport_bounds(),
            false => v.decision.bounds(),
        };
        let line = inline.unwrap_or_else(|| v.line.clone());
        let state = line.read(cx);
        let caret = state.cursor_layout().map(|(c, high)| {
            let top = f32::from(c.origin.y + state.scroll_offset().y);
            (top, top + f32::from(high))
        });
        let offset = match chat {
            true => {
                let top = v.mail.logical_scroll_top();
                top.item_ix as f32 * 10_000. + f32::from(top.offset_in_item)
            }
            false => f32::from(v.decision.offset().y),
        };
        At {
            pane: (b.top().into(), foot.unwrap_or(b.bottom().into())),
            field: (words.top().into(), words.bottom().into()),
            caret,
            offset,
            pinned,
        }
    })
}

/// How often the window draws in 30 frames with nothing happening.
fn idle(view: &V, cx: &mut VisualTestContext) -> u64 {
    frames(cx);
    let frame = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.frame);
    let before = frame(cx);
    for _ in 0..30 {
        next_frame(cx);
        cx.run_until_parked();
    }
    frame(cx) - before
}

fn lines(n: usize) -> String {
    (0..n).map(|n| format!("line {n} of it")).collect::<Vec<_>>().join("\n")
}

fn paste(text: String, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
    cx.simulate_keystrokes("secondary-v");
    frames(cx);
}

fn wheel_at(y: f32, x: f32, by: f32, cx: &mut VisualTestContext) {
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(px(x), px(y)),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(by))),
        ..Default::default()
    });
    frames(cx);
}

/// The keys in a long field.
fn keys(kind: &'static str, window: (f32, f32), size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, field, cx) = open(kind, &yard, &file, window, size, cx);
    let mut out = vec![format!("== {kind} {window:?} {size}")];
    let mut tell = |what: &str, always: bool, cx: &mut VisualTestContext| {
        let at = at(&view, field, cx);
        if always || !at.good() {
            out.push(format!("{what}: {}", at.say()));
        }
    };
    tell("opened", true, cx);
    cx.simulate_input("no");
    frames(cx);
    tell("typed", true, cx);
    paste(lines(30), cx);
    tell("pasted 30", true, cx);
    for n in 0..30 {
        cx.simulate_keystrokes("up");
        frames(cx);
        tell(&format!("up {n}"), n == 29, cx);
    }
    for n in 0..30 {
        cx.simulate_keystrokes("down");
        frames(cx);
        tell(&format!("down {n}"), n == 29, cx);
    }
    for n in 0..12 {
        cx.simulate_keystrokes("shift-up");
        frames(cx);
        tell(&format!("shift-up {n}"), n == 11, cx);
    }
    cx.simulate_keystrokes("secondary-a");
    frames(cx);
    tell("all", true, cx);
    cx.simulate_keystrokes("backspace");
    frames(cx);
    tell("cleared", true, cx);
    cx.simulate_keystrokes("secondary-z");
    frames(cx);
    tell("undone", true, cx);
    cx.simulate_input("x");
    frames(cx);
    tell("typed on", true, cx);
    let n = idle(&view, cx);
    out.push(format!("idle {n}{}", if n > 1 { " BAD" } else { "" }));
    out.join("\n")
}

/// The wheel over the field, inside which it scrolls.
fn inner(kind: &'static str, window: (f32, f32), size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, field, cx) = open(kind, &yard, &file, window, size, cx);
    let mut out = vec![format!("== inner {kind} {window:?} {size}")];
    for n in 0..20 {
        cx.simulate_input(&format!("line {n} of it"));
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
    }
    frames(cx);
    let a = at(&view, field, cx);
    out.push(format!("typed 20: {}", a.say()));
    let x = f32::from(bounds_of(cx, field).center().x);
    for by in [40.; 12] {
        let a = at(&view, field, cx);
        let (top, end) = (a.field.0.max(a.pane.0), a.field.1.min(a.pane.1));
        if end <= top {
            out.push("the field is out of view BAD".into());
            break;
        }
        wheel_at((top + end) / 2., x, by, cx);
        let b = at(&view, field, cx);
        out.push(format!("wheel {by} at {:.0}: {}", (top + end) / 2., b.say()));
    }
    out.join("\n")
}

/// Everything in the field taken, of `n` lines, typed or pasted.
fn all(kind: &'static str, window: (f32, f32), size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, field, cx) = open(kind, &yard, &file, window, size, cx);
    let mut out = vec![format!("== all {kind} {window:?} {size}")];
    let tell = |what: &str, out: &mut Vec<String>, cx: &mut VisualTestContext| {
        let a = at(&view, field, cx);
        let seen = a.field.1.min(a.pane.1) - a.field.0.max(a.pane.0);
        out.push(format!("{what}: field seen {seen:.0} of {:.0}{} {}",
            a.field.1 - a.field.0, if seen < 30. { " GONE" } else { "" }, a.say()));
    };
    for n in 0..20 {
        cx.simulate_input(&format!("line {n} of it"));
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
    }
    frames(cx);
    tell("typed 20", &mut out, cx);
    cx.simulate_keystrokes("secondary-a");
    frames(cx);
    tell("all", &mut out, cx);
    cx.simulate_keystrokes("secondary-c");
    frames(cx);
    cx.simulate_keystrokes("backspace");
    frames(cx);
    tell("cleared", &mut out, cx);
    paste(lines(30), cx);
    tell("pasted 30", &mut out, cx);
    cx.simulate_input("x");
    frames(cx);
    tell("typed x", &mut out, cx);
    out.join("\n")
}

/// Words on a card with mail under it.
fn pasted_over_mail(size: u8, long: usize, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let said: Vec<String> = ["one".to_string(), "ask 3 waits for you".to_string()].into_iter()
        .chain((0..20).map(|n| format!("mail {n}. {}", LONG.repeat(3)))).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    text(&view, size, cx);
    cx.simulate_keystrokes("f6 i");
    frames(cx);
    let field = "words bead-a 3";
    let mut out = vec![format!("== over mail {size} {long}")];
    let tell = |what: &str, out: &mut Vec<String>, cx: &mut VisualTestContext| {
        let a = at(&view, field, cx);
        let seen = a.field.1.min(a.pane.1) - a.field.0.max(a.pane.0);
        out.push(format!("{what}: field seen {seen:.0} of {:.0}{} {}",
            a.field.1 - a.field.0, if seen < 30. { " GONE" } else { "" }, a.say()));
    };
    tell("opened", &mut out, cx);
    cx.simulate_input("no");
    frames(cx);
    tell("typed", &mut out, cx);
    paste(lines(long), cx);
    tell("pasted", &mut out, cx);
    cx.simulate_input("x");
    frames(cx);
    tell("typed x", &mut out, cx);
    cx.simulate_keystrokes("secondary-a");
    frames(cx);
    tell("all", &mut out, cx);
    out.join("\n")
}

/// What pushes the line out: larger text, a lower window, a narrower one, a refusal.
fn pushed(kind: &'static str, window: (f32, f32), size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, field, cx) = open(kind, &yard, &file, window, size, cx);
    let mut out = vec![format!("== pushed {kind} {window:?} {size}")];
    let tell = |what: &str, out: &mut Vec<String>, cx: &mut VisualTestContext| {
        let a = at(&view, field, cx);
        out.push(format!("{what}: {}", a.say()));
    };
    for n in 0..5 {
        cx.simulate_input(&format!("line {n} of it"));
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
    }
    cx.simulate_input("the end");
    frames(cx);
    tell("typed", &mut out, cx);
    for more in 1..=4 {
        if size + more > settings::TEXT_MAX { break; }
        text(&view, size + more, cx);
        tell(&format!("text {}", size + more), &mut out, cx);
    }
    text(&view, size, cx);
    tell("text back", &mut out, cx);
    for high in [600., 560., 520., 480., 440., 418.] {
        if high >= window.1 { continue; }
        cx.simulate_resize(gpui::size(px(window.0), px(high)));
        cx.run_until_parked();
        frames(cx);
        tell(&format!("high {high}"), &mut out, cx);
    }
    cx.simulate_resize(gpui::size(px(window.0), px(window.1)));
    cx.run_until_parked();
    frames(cx);
    tell("high back", &mut out, cx);
    for wide in [860., 760., 700., 660., 624.] {
        if wide >= window.0 { continue; }
        cx.simulate_resize(gpui::size(px(wide), px(window.1)));
        cx.run_until_parked();
        frames(cx);
        tell(&format!("wide {wide}"), &mut out, cx);
    }
    let why = "the sender was mapped to another person an hour ago by the yardmaster, and this \
               ask is closed for good: ask the crew to file it again if it is still wanted";
    let said = json!({"error": {"code": "error", "message": why}}).to_string();
    for call in ["AnswerAsk", "DeclineAsk", "MoveBead", "AddNote"] {
        yard.answer(call, &said);
    }
    cx.simulate_keystrokes("enter");
    for _ in 0..40 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    frames(cx);
    let refused = view.read_with(cx, |v, _| v.refused.len());
    let focused = line_focused(&view, cx);
    tell(&format!("sent, refused {refused}, focused {focused}"), &mut out, cx);
    let n = idle(&view, cx);
    out.push(format!("idle {n}{}", if n > 1 { " BAD" } else { "" }));
    out.join("\n")
}

/// A press in a line of a field that is half in view.
fn press(kind: &'static str, window: (f32, f32), size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, field, cx) = open(kind, &yard, &file, window, size, cx);
    let mut out = vec![format!("== press {kind} {window:?} {size}")];
    paste(lines(7), cx);
    let a = at(&view, field, cx);
    out.push(format!("pasted: {}", a.say()));
    let pane = bounds_of(cx, field);
    let x = f32::from(pane.right()) - 60.;
    let xl = f32::from(pane.left()) + 40.;
    // Scrolled so that about half of the field is in view, over the foot.
    for _ in 0..200 {
        let a = at(&view, field, cx);
        if (a.field.0 + a.field.1) / 2. >= a.pane.1 { break; }
        let outside = (a.field.0 - 20.).max(a.pane.0 + 4.);
        let y = if outside < a.field.0 { outside } else { a.pane.0 + 4. };
        let _ = x;
        wheel_at(y, f32::from(pane.right()) + 4., 10., cx);
        let b = at(&view, field, cx);
        if (b.offset - a.offset).abs() < 0.1 { out.push("stuck".into()); break; }
    }
    let a = at(&view, field, cx);
    out.push(format!("scrolled: {}", a.say()));
    // The last line that is in view, near the floor.
    let y = a.pane.1.min(a.field.1) - 6.;
    let none = gpui::Modifiers::default();
    cx.simulate_mouse_down(gpui::point(px(xl), px(y)), MouseButton::Left, none);
    frames(cx);
    let b = at(&view, field, cx);
    out.push(format!("down at {y:.0}: {}", b.say()));
    cx.simulate_mouse_move(gpui::point(px(xl + 1.), px(y)), MouseButton::Left, none);
    frames(cx);
    let c = at(&view, field, cx);
    out.push(format!("moved by one: {}", c.say()));
    cx.simulate_mouse_up(gpui::point(px(xl + 1.), px(y)), MouseButton::Left, none);
    frames(cx);
    let (sel, all) = view.update_in(cx, |v, window, cx| {
        let inline = v.inline_cards.values().filter_map(|c| c.words.clone())
            .find(|f| f.focus_handle(cx).is_focused(window));
        let line = inline.unwrap_or_else(|| v.line.clone());
        let state = line.read(cx);
        (state.selected_range(), state.value().to_string())
    });
    out.push(format!("selected {:?}: {:?}{}", sel, all.get(sel.start..sel.end).map(str::to_string), ""));
    out.join("\n")
}

const LOW: (f32, f32) = (624., 418.);
const MID: (f32, f32) = (960., 640.);


/// How much of `selector` is in view: in the pane over the foot, or in the foot.
fn shown(view: &V, selector: &str, cx: &mut VisualTestContext) -> &'static str {
    if !drawn(cx, selector) {
        return "-";
    }
    let b = bounds_of(cx, selector);
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    let floor = match drawn(cx, "decide pinned") && !selector.starts_with("pinned") {
        true => bounds_of(cx, "decide pinned").top(),
        false => pane.bottom(),
    };
    match (b.top() >= pane.top() - px(1.), b.bottom() <= floor + px(1.)) {
        (true, true) => "SEEN",
        _ if b.bottom() <= pane.top() || b.top() >= floor => "out",
        _ => "part",
    }
}

fn toggles(cx: &mut VisualTestContext) -> String {
    let mut said = String::new();
    for _ in 0..12 {
        next_frame(cx);
        cx.run_until_parked();
        let at = cx.debug_bounds("decide pinned").is_some();
        said.push(if at { 'P' } else { '.' });
    }
    said
}

fn foot(kind: &'static str, size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let mut out = vec![format!("== foot {kind} {size}")];
    let (view, of, cx) = match kind {
        "question" => {
            a_yard_of_jo(&yard);
            yard.answer("UserAsks", &long_asks());
            for (bead, ask, question) in [
                ("yd-p1js", 31590, "Do we cut it out in place?"),
                ("yardr-55a8", 31600, "Should the yard also send work?"),
            ] {
                yard.answer_for("Bead", "bead", bead, &long_bead(bead, ask, question));
            }
            let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
            to_decisions(&view, cx);
            wait(cx, "the card", |cx| has_bead(&view, cx, "yd-p1js"));
            (view, "yd-p1js 31590", cx)
        }
        "mapping" => {
            let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
            unlock_as(&view, cx, false, false);
            (view, "bead-s 7", cx)
        }
        "secret" => {
            let (view, cx) = opened_on_a_weighty_secret_ask(&yard, &file, cx);
            unlock_as(&view, cx, false, false);
            (view, "bead-s 7", cx)
        }
        "parked6" | "parked7" | "parked2" => {
            let bead = if kind == "parked6" { "bead-s" } else if kind == "parked7" { "bead-o" } else { "bead-p" };
            match kind {
                "parked2" => a_yard_with_parked_beads(&yard),
                _ => a_yard_with_long_moves(&yard),
            }
            yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
            let mut full: Value = serde_json::from_str(&bead_parked(bead, "Six plain moves")).unwrap();
            full["result"]["body"] = json!(LONG.repeat(25).trim());
            yard.answer_for("Bead", "bead", bead, &full.to_string());
            let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
            cx.simulate_resize(gpui::size(px(1280.), px(860.)));
            to_decisions(&view, cx);
            open_band(&view, cx, bead);
            wait(cx, "the bead", |cx| has_bead(&view, cx, bead));
            (view, match kind { "parked6" => "bead-s", "parked7" => "bead-o", _ => "bead-p" }, cx)
        }
        _ => unreachable!(),
    };
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    text(&view, size, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::Point::default());
        cx.notify();
    });
    frames(cx);
    let parked = kind.starts_with("parked");
    let refused: Vec<String> = match parked {
        true => vec![format!("pinned refused {of} 0"), format!("waiting refused {of}")],
        false => vec![format!("pinned refused {of}"), format!("refused {of}")],
    };
    let pick = |n: u64| -> Vec<String> {
        match parked {
            true => vec![format!("pinned decide move {of} {n}"), format!("decide move {of} {n}")],
            false => vec![format!("pinned pick {of} {n}"), format!("pick {of} {n}")],
        }
    };
    let list = |what: &str, of: Vec<String>, out: &mut Vec<String>, cx: &mut VisualTestContext| {
        let said: Vec<String> = of.iter().map(|s| format!("{s}={}", shown(&view, s, cx))).collect();
        let any = said.iter().any(|s| s.ends_with("=SEEN"));
        out.push(format!("{what}: {}{}", said.join("  "), if any { "" } else { "  NONE" }));
    };
    let place = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| (f32::from(v.decision.offset().y), v.decide_foot_high.get().map(|h| h.1)));
    out.push(format!("opened: {} idle {} {:?}", toggles(cx), idle(&view, cx), place(cx)));
    let why = "the sender was mapped to another person an hour ago by the yardmaster, and this \
               ask is closed for good: ask the crew to file it again if it is still wanted";
    let said = json!({"error": {"code": "error", "message": why}}).to_string();
    for call in ["AnswerAsk", "DeclineAsk", "MoveBead", "AddNote", "GiveSecret"] {
        yard.answer(call, &said);
    }
    let calm = |cx: &mut VisualTestContext| {
        for _ in 0..30 {
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let n = if kind == "parked7" { 3 } else if parked { 1 } else { 2 };
    cx.simulate_keystrokes(if n == 3 { "3" } else if n == 1 { "1" } else { "2" });
    let t = toggles(cx);
    list(&format!("picked {n} [{t}]"), pick(n), &mut out, cx);
    if !parked {
        list("send", vec![format!("pinned send {of}"), format!("send {of}"), format!("pinned write {of}"), format!("pinned give {of}")], &mut out, cx);
    }
    if kind == "mapping" || kind == "secret" {
        cx.simulate_keystrokes("i");
        let t = toggles(cx);
        list(&format!("i [{t}]"), vec![format!("pinned typeback {of}"), format!("typeback {of}")], &mut out, cx);
        cx.simulate_input("7");
        frames(cx);
    }
    cx.simulate_keystrokes("enter");
    calm(cx);
    let t = toggles(cx);
    let n = view.read_with(cx, |v, _| v.refused.len());
    list(&format!("entered, refused {n} [{t}] idle {} {:?}", idle(&view, cx), place(cx)), refused.clone(), &mut out, cx);
    let_go(cx, "enter");
    if !parked {
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        view.update(cx, |v, cx| {
            v.decision.set_offset(gpui::Point::default());
            cx.notify();
        });
        frames(cx);
        cx.simulate_keystrokes("d");
        let_go(cx, "d");
        let t = toggles(cx);
        list(&format!("d [{t}]"), vec![format!("words {of}")], &mut out, cx);
        list("send decline", vec![format!("pinned send decline {of}"), format!("send decline {of}")], &mut out, cx);
        cx.simulate_input("not now");
        frames(cx);
        list("typed", vec![format!("words {of}")], &mut out, cx);
        cx.simulate_keystrokes("enter");
        calm(cx);
        let t = toggles(cx);
        let n = yard.asked("DeclineAsk").len();
        list(&format!("declined, asked {n} [{t}] idle {}", idle(&view, cx)), refused.clone(), &mut out, cx);
    }
    // By the wheel to the end.
    for _ in 0..200 {
        let pane = view.read_with(cx, |v, _| v.decision.bounds());
        cx.simulate_event(gpui::ScrollEvent {
            position: gpui::point(pane.right() - px(6.), pane.top() + px(20.)),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-90.))),
            ..Default::default()
        });
    }
    frames(cx);
    let ends = match parked {
        true => vec![format!("decide move {of} 1"), format!("pinned decide move {of} 1")],
        false => vec![format!("send {of}"), format!("send decline {of}"), format!("pinned send {of}"), format!("give {of}"), format!("defer {of}"), format!("keep {of}")],
    };
    list("wheeled", ends, &mut out, cx);
    out.join("\n")
}

/// The wheel in a long field on a card with mail under it.
fn inner_over_mail(cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let said: Vec<String> = ["one".to_string(), "ask 3 waits for you".to_string()].into_iter()
        .chain((0..20).map(|n| format!("mail {n}. {}", LONG.repeat(3)))).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    cx.simulate_keystrokes("f6 i");
    frames(cx);
    let field = "words bead-a 3";
    let mut out = vec!["== inner over mail".to_string()];
    for n in 0..20 {
        cx.simulate_input(&format!("line {n} of it"));
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
        frames(cx);
    }
    let x = f32::from(bounds_of(cx, field).center().x);
    out.push(at(&view, field, cx).say());
    for _ in 0..12 {
        let a = at(&view, field, cx);
        let (top, end) = (a.field.0.max(a.pane.0), a.field.1.min(a.pane.1));
        if end <= top {
            out.push("the field is out of view GONE".into());
            break;
        }
        wheel_at((top + end) / 2., x, 30., cx);
        out.push(format!("wheel at {:.0}: {}", (top + end) / 2., at(&view, field, cx).say()));
    }
    // The caret taken to the top, and everything taken from there.
    out.join("\n")
}

/// Everything taken with the caret in the first line of a long note.
fn all_from_top(kind: &'static str, window: (f32, f32), size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, field, cx) = open(kind, &yard, &file, window, size, cx);
    let mut out = vec![format!("== all from top {kind} {window:?} {size}")];
    for n in 0..20 {
        cx.simulate_input(&format!("line {n} of it"));
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
    }
    frames(cx);
    let tell = |what: &str, out: &mut Vec<String>, cx: &mut VisualTestContext| {
        let a = at(&view, field, cx);
        let seen = a.field.1.min(a.pane.1) - a.field.0.max(a.pane.0);
        let (sel, all) = view.update_in(cx, |v, window, cx| {
            let inline = v.inline_cards.values().filter_map(|c| c.words.clone())
                .find(|f| f.focus_handle(cx).is_focused(window));
            let line = inline.unwrap_or_else(|| v.line.clone());
            let state = line.read(cx);
            (state.selected_range(), state.value().len())
        });
        out.push(format!("{what}: field seen {seen:.0} of {:.0}{} {} sel {}..{} of {all}",
            a.field.1 - a.field.0, if seen < 30. { " GONE" } else { "" }, a.say(), sel.start, sel.end));
    };
    tell("typed 20", &mut out, cx);
    for n in 0..3 {
        cx.simulate_keystrokes("shift-up");
        frames(cx);
        if n == 2 { tell("shift-up 3", &mut out, cx); }
    }
    cx.simulate_keystrokes("secondary-a");
    frames(cx);
    tell("all after shift-up", &mut out, cx);
    cx.simulate_keystrokes("right");
    frames(cx);
    tell("right", &mut out, cx);
    for _ in 0..22 {
        cx.simulate_keystrokes("up");
        frames(cx);
    }
    tell("at the top", &mut out, cx);
    cx.simulate_keystrokes("secondary-a");
    frames(cx);
    tell("all from top", &mut out, cx);
    out.join("\n")
}

/// Where exactly a typed line stands, and whether larger text leaves it in view.
fn edge(kind: &'static str, size: u8, up: bool, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, field, cx) = open(kind, &yard, &file, MID, size, cx);
    let mut out = vec![format!("== edge {kind} {size} one line back {up}")];
    for n in 0..5 {
        cx.simulate_input(&format!("line {n} of it"));
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
        frames(cx);
    }
    if up {
        cx.simulate_keystrokes("up");
        frames(cx);
    }
    let tell = |what: &str, out: &mut Vec<String>, cx: &mut VisualTestContext| {
        let a = at(&view, field, cx);
        out.push(format!("{what}: {} | under it {:?}", a.say(), a.caret.map(|c| a.pane.1 - c.1)));
    };
    tell("typed", &mut out, cx);
    cx.simulate_resize(gpui::size(px(960.), px(560.)));
    cx.run_until_parked();
    frames(cx);
    tell("lower by 80", &mut out, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    cx.run_until_parked();
    frames(cx);
    tell("back", &mut out, cx);
    text(&view, size + 3, cx);
    tell("larger by 3", &mut out, cx);
    out.join("\n")
}

/// A draft in a plain conversation, and mail that arrives while a card's words are typed.
fn composer(cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let said: Vec<String> = ["one".to_string(), "ask 3 waits for you".to_string()].into_iter()
        .chain((0..20).map(|n| format!("mail {n}. {}", LONG.repeat(3)))).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    let mut out = vec!["== composer".to_string()];
    let place = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| {
        let top = v.mail.logical_scroll_top();
        (top.item_ix, f32::from(top.offset_in_item), f32::from(v.decision.offset().y))
    });
    view.update(cx, |v, cx| { v.mail.scroll_by(px(-900.)); cx.notify(); });
    frames(cx);
    focus_the_line(&view, cx);
    frames(cx);
    out.push(format!("before {:?}", place(cx)));
    for n in 0..12 {
        cx.simulate_input(&format!("line {n}"));
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
        frames(cx);
    }
    out.push(format!("typed 12 {:?}", place(cx)));
    for _ in 0..12 { cx.simulate_keystrokes("up"); frames(cx); }
    out.push(format!("up 12 {:?}", place(cx)));
    cx.simulate_keystrokes("secondary-a");
    frames(cx);
    out.push(format!("all {:?} idle {}", place(cx), idle(&view, cx)));
    out.join("\n")
}

/// Mail that arrives while the words of the last card are typed.
fn arriving(cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let said = ["one", "ask 3 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    cx.simulate_keystrokes("f6 i");
    frames(cx);
    let field = "words bead-a 3";
    let mut out = vec!["== arriving".to_string()];
    cx.simulate_input("not this week");
    frames(cx);
    out.push(format!("typed {}", at(&view, field, cx).say()));
    for n in 0..5 {
        yard.emit(&json!({"seq": 40 + n, "kind": "mail", "actor": "yardmaster",
            "data": {"to": "jo", "to_user": true, "text": format!("news {n}. {}", LONG.repeat(4))},
            "at": "2026-10-08T09:41:00Z"}).to_string());
        for _ in 0..30 {
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        frames(cx);
        out.push(format!("mail {n}: {}", at(&view, field, cx).say()));
    }
    out.join("\n")
}

/// From one card to the next while typing, and back.
fn switching(size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, _, cx) = open("question", &yard, &file, LOW, size, cx);
    let mut out = vec![format!("== switching {size}")];
    let place = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| f32::from(v.decision.offset().y));
    cx.simulate_input("words for one");
    frames(cx);
    out.push(format!("one {}", at(&view, "words yd-p1js 31590", cx).say()));
    view.update(cx, |v, cx| v.step_decide(1, cx));
    let mut said = vec![];
    for _ in 0..8 { next_frame(cx); cx.run_until_parked(); said.push(place(cx)); }
    out.push(format!("next: {said:?}"));
    view.update(cx, |v, cx| v.step_decide(-1, cx));
    let mut said = vec![];
    for _ in 0..8 { next_frame(cx); cx.run_until_parked(); said.push(place(cx)); }
    out.push(format!("back: {said:?} words {:?}", typed(&view, cx)));
    cx.simulate_input("x");
    frames(cx);
    out.push(format!("typed {} idle {}", at(&view, "words yd-p1js 31590", cx).say(), idle(&view, cx)));
    out.join("\n")
}


/// A parked bead's move the yard refuses in `why`, by the keys alone.
fn move_refused(bead: &'static str, moves: usize, size: u8, window: (f32, f32), why: &str, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    match moves {
        2 => a_yard_with_parked_beads(&yard),
        _ => a_yard_with_long_moves(&yard),
    }
    yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
    let mut full: Value = serde_json::from_str(&bead_parked(bead, "Release the autumn timetable")).unwrap();
    full["result"]["body"] = json!(LONG.repeat(25).trim());
    yard.answer_for("Bead", "bead", bead, &full.to_string());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    to_decisions(&view, cx);
    open_band(&view, cx, bead);
    wait(cx, "the bead", |cx| has_bead(&view, cx, bead));
    cx.simulate_resize(gpui::size(px(window.0), px(window.1)));
    text(&view, size, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    view.update(cx, |v, cx| { v.decision.set_offset(gpui::Point::default()); cx.notify(); });
    frames(cx);
    let mut out = vec![format!("== a move of {bead} ({moves} moves) refused, {window:?} text {size}")];
    let said = json!({"error": {"code": "error", "message": why}}).to_string();
    yard.answer("MoveBead", &said);
    let list = |of: [String; 2], cx: &mut VisualTestContext| {
        of.iter().map(|s| format!("{s} {}", shown(&view, s, cx))).collect::<Vec<_>>().join(", ")
    };
    out.push(format!("opened: foot [{}]", toggles(cx)));
    cx.simulate_keystrokes("1");
    frames(cx);
    out.push(format!("1 pressed: {}", list([format!("pinned decide move {bead} 1"), format!("decide move {bead} 1")], cx)));
    cx.simulate_keystrokes("enter");
    let start = std::time::Instant::now();
    while view.read_with(cx, |v, _| v.refused.is_empty()) && start.elapsed().as_secs() < 5 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let one = toggles(cx);
    let asked = yard.asked("MoveBead").len();
    let words = view.read_with(cx, |v, _| v.refused.values().cloned().collect::<Vec<_>>());
    out.push(format!("enter: asked {asked}, refused {words:?}, foot by frame [{one}]"));
    out.push(format!("then: {}; toast {:?}, scrolled {:?}",
        list([format!("pinned refused {bead} 0"), format!("waiting refused {bead}")], cx),
        notice(&view, cx), view.read_with(cx, |v, _| f32::from(v.decision.offset().y))));
    out.join("\n")
}

/// The press of `press`, and a letter typed after it.
fn press_types(kind: &'static str, window: (f32, f32), size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, field, cx) = open(kind, &yard, &file, window, size, cx);
    let mut out = vec![format!("== a press and a letter: {kind} {window:?} text {size}")];
    for n in 0..6 {
        cx.simulate_input(&format!("line {n} of it"));
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
    }
    cx.simulate_input("the end");
    frames(cx);
    let left = f32::from(bounds_of(cx, field).left());
    let right = f32::from(bounds_of(cx, field).right());
    // The wheel beside the field, until about half of it is in view.
    for _ in 0..200 {
        let a = at(&view, field, cx);
        if (a.field.0 + a.field.1) / 2. >= a.pane.1 { break; }
        wheel_at(a.pane.0 + 4., right + 4., 10., cx);
        if (at(&view, field, cx).offset - a.offset).abs() < 0.1 { break; }
    }
    let a = at(&view, field, cx);
    out.push(format!("scrolled: {}", a.say()));
    let y = a.pane.1.min(a.field.1) - 6.;
    let none = gpui::Modifiers::default();
    cx.simulate_mouse_down(gpui::point(px(left + 40.), px(y)), MouseButton::Left, none);
    frames(cx);
    cx.simulate_mouse_move(gpui::point(px(left + 41.), px(y)), MouseButton::Left, none);
    frames(cx);
    cx.simulate_mouse_up(gpui::point(px(left + 41.), px(y)), MouseButton::Left, none);
    frames(cx);
    out.push(format!("pressed: {}", at(&view, field, cx).say()));
    let value = |cx: &mut VisualTestContext| view.update_in(cx, |v, window, cx| {
        let inline = v.inline_cards.values().filter_map(|c| c.words.clone())
            .find(|f| f.focus_handle(cx).is_focused(window));
        let line = inline.unwrap_or_else(|| v.line.clone());
        let state = line.read(cx);
        state.value().to_string()
    });
    let before = value(cx);
    cx.simulate_input("Z");
    frames(cx);
    let after = value(cx);
    out.push(format!("before {before:?}"));
    out.push(format!("after  {after:?} ({} letters gone)", before.len() as i64 + 1 - after.len() as i64));
    out.join("\n")
}

/// Mail that arrives while the words of the last card are typed, and the next letter.
fn arriving_many(many: u64, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("UserAsks", &queue(&[queued(3)]));
    yard.answer("Bead", &bead_three());
    let said = ["one", "ask 3 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
    frames(cx);
    cx.simulate_keystrokes("f6 i");
    frames(cx);
    let field = "words bead-a 3";
    let mut out = vec![format!("== {many} mails arrive")];
    cx.simulate_input("not this week");
    frames(cx);
    out.push(format!("typed {}", at(&view, field, cx).say()));
    for n in 0..many {
        yard.emit(&json!({"seq": 40 + n, "kind": "mail", "actor": "yardmaster",
            "data": {"to": "jo", "to_user": true, "text": format!("news {n}. {}", LONG.repeat(4))},
            "at": "2026-10-08T09:41:00Z"}).to_string());
        for _ in 0..30 {
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        frames(cx);
    }
    out.push(format!("arrived: {} drawn {}", at(&view, field, cx).say(), drawn(cx, field)));
    for n in 0..3 {
        cx.simulate_input("x");
        frames(cx);
        out.push(format!("letter {n}: {} drawn {}", at(&view, field, cx).say(), drawn(cx, field)));
    }
    out.join("\n")
}

/// A mapping pick, its number and a refusal, by the keys.
fn mapped(size: u8, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
    unlock_as(&view, cx, false, false);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    text(&view, size, cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let mut out = vec![format!("== mapped {size}")];
    yard.answer("AnswerAsk", &json!({"error": {"code": "error", "message": "the sender was mapped to another person an hour ago"}}).to_string());
    cx.simulate_keystrokes("1 i");
    frames(cx);
    out.push(format!("number {} [{}]", shown(&view, "typeback bead-s 7", cx), toggles(cx)));
    cx.simulate_input("7");
    frames(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.simulate_keystrokes("enter");
    let start = std::time::Instant::now();
    while view.read_with(cx, |v, _| v.refused.is_empty()) && start.elapsed().as_secs() < 3 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let t = toggles(cx);
    out.push(format!("asked {} [{t}] pinned refused {} refused {} idle {}", yard.asked("AnswerAsk").len(),
        shown(&view, "pinned refused bead-s 7", cx), shown(&view, "refused bead-s 7", cx), idle(&view, cx)));
    out.join("\n")
}

macro_rules! told {
    ($($n:ident: $f:ident($($a:expr),*);)*) => {$(
        #[gpui::test]
        fn $n(cx: &mut TestAppContext) {
            let said = $f($($a,)* cx);
            panic!("\n{said}\n");
        }
    )*};
}

told! {
    zz_refused_2_16_short: move_refused("bead-p", 2, 16, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_2_16_long: move_refused("bead-p", 2, 16, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_2_18_short: move_refused("bead-p", 2, 18, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_2_18_long: move_refused("bead-p", 2, 18, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_2_20_short: move_refused("bead-p", 2, 20, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_2_20_long: move_refused("bead-p", 2, 20, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_6_12_short: move_refused("bead-s", 6, 12, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_6_12_long: move_refused("bead-s", 6, 12, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_6_14_short: move_refused("bead-s", 6, 14, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_6_14_long: move_refused("bead-s", 6, 14, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_6_16_short: move_refused("bead-s", 6, 16, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_6_16_long: move_refused("bead-s", 6, 16, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_6_18_short: move_refused("bead-s", 6, 18, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_6_18_long: move_refused("bead-s", 6, 18, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_6_20_short: move_refused("bead-s", 6, 20, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_6_20_long: move_refused("bead-s", 6, 20, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_7_16_short: move_refused("bead-o", 7, 16, LOW, "the bead was moved meanwhile: read it again");
    zz_refused_7_16_long: move_refused("bead-o", 7, 16, LOW, "the sender was mapped to another person an hour ago by the yardmaster, and this bead was moved by it since: read it again before you move it on");
    zz_refused_6_16_520: move_refused("bead-s", 6, 16, (720., 480.), "the bead was moved meanwhile: read it again");
    zz_ptype_question: press_types("question", MID, 16);
    zz_ptype_question_low: press_types("question", LOW, 16);
    zz_ptype_decline: press_types("decline", MID, 16);
    zz_ptype_decline_low: press_types("decline", LOW, 16);
    zz_ptype_inline: press_types("inline", MID, 16);
    zz_ptype_inline_low: press_types("inline", LOW, 16);
    zz_ptype_page: press_types("page", MID, 16);
    zz_ptype_page_low: press_types("page", LOW, 16);
    zz_ptype_aside: press_types("aside", MID, 16);
    zz_ptype_aside_low: press_types("aside", LOW, 16);
    zz_ptype_parked: press_types("parked", MID, 16);
    zz_ptype_parked_low: press_types("parked", LOW, 16);
    zz_ptype_moves: press_types("moves", MID, 16);
    zz_ptype_moves_low: press_types("moves", LOW, 16);
    zz_ptype_mapping: press_types("mapping", MID, 16);
    zz_ptype_mapping_low: press_types("mapping", LOW, 16);
    zz_arrive_4: arriving_many(4);
    zz_arrive_12: arriving_many(12);
    zz_mapped_16: mapped(16);
    zz_mapped_17: mapped(17);
    zz_mapped_18: mapped(18);
    zz_mapped_19: mapped(19);
    zz_mapped_20: mapped(20);
    zz_over_mail_30: pasted_over_mail(16, 30);
    zz_over_mail_20: pasted_over_mail(16, 20);
    zz_over_mail_16: pasted_over_mail(16, 16);
    zz_keys_question_low_16: keys("question", LOW, 16);
    zz_keys_question_low_20: keys("question", LOW, 20);
    zz_keys_question_mid_16: keys("question", MID, 16);
    zz_keys_decline_low_16: keys("decline", LOW, 16);
    zz_keys_decline_low_20: keys("decline", LOW, 20);
    zz_keys_decline_mid_16: keys("decline", MID, 16);
    zz_keys_inline_low_16: keys("inline", LOW, 16);
    zz_keys_inline_low_20: keys("inline", LOW, 20);
    zz_keys_inline_mid_16: keys("inline", MID, 16);
    zz_keys_page_low_16: keys("page", LOW, 16);
    zz_keys_page_low_20: keys("page", LOW, 20);
    zz_keys_page_mid_16: keys("page", MID, 16);
    zz_keys_aside_low_16: keys("aside", LOW, 16);
    zz_keys_aside_low_20: keys("aside", LOW, 20);
    zz_keys_aside_mid_16: keys("aside", MID, 16);
    zz_keys_parked_low_16: keys("parked", LOW, 16);
    zz_keys_parked_low_20: keys("parked", LOW, 20);
    zz_keys_parked_mid_16: keys("parked", MID, 16);
    zz_keys_moves_low_16: keys("moves", LOW, 16);
    zz_keys_moves_low_20: keys("moves", LOW, 20);
    zz_keys_moves_mid_16: keys("moves", MID, 16);
    zz_keys_mapping_low_16: keys("mapping", LOW, 16);
    zz_keys_mapping_low_20: keys("mapping", LOW, 20);
    zz_keys_mapping_mid_16: keys("mapping", MID, 16);
    zz_inner_question_low_16: inner("question", LOW, 16);
    zz_inner_question_low_20: inner("question", LOW, 20);
    zz_inner_question_mid_16: inner("question", MID, 16);
    zz_inner_decline_low_16: inner("decline", LOW, 16);
    zz_inner_decline_low_20: inner("decline", LOW, 20);
    zz_inner_decline_mid_16: inner("decline", MID, 16);
    zz_inner_inline_low_16: inner("inline", LOW, 16);
    zz_inner_inline_low_20: inner("inline", LOW, 20);
    zz_inner_inline_mid_16: inner("inline", MID, 16);
    zz_inner_page_low_16: inner("page", LOW, 16);
    zz_inner_page_low_20: inner("page", LOW, 20);
    zz_inner_page_mid_16: inner("page", MID, 16);
    zz_inner_aside_low_16: inner("aside", LOW, 16);
    zz_inner_aside_low_20: inner("aside", LOW, 20);
    zz_inner_aside_mid_16: inner("aside", MID, 16);
    zz_inner_parked_low_16: inner("parked", LOW, 16);
    zz_inner_parked_low_20: inner("parked", LOW, 20);
    zz_inner_parked_mid_16: inner("parked", MID, 16);
    zz_inner_moves_low_16: inner("moves", LOW, 16);
    zz_inner_moves_low_20: inner("moves", LOW, 20);
    zz_inner_moves_mid_16: inner("moves", MID, 16);
    zz_inner_mapping_low_16: inner("mapping", LOW, 16);
    zz_inner_mapping_low_20: inner("mapping", LOW, 20);
    zz_inner_mapping_mid_16: inner("mapping", MID, 16);
    zz_all_question_low_16: all("question", LOW, 16);
    zz_all_question_low_20: all("question", LOW, 20);
    zz_all_question_mid_16: all("question", MID, 16);
    zz_all_decline_low_16: all("decline", LOW, 16);
    zz_all_decline_low_20: all("decline", LOW, 20);
    zz_all_decline_mid_16: all("decline", MID, 16);
    zz_all_inline_low_16: all("inline", LOW, 16);
    zz_all_inline_low_20: all("inline", LOW, 20);
    zz_all_inline_mid_16: all("inline", MID, 16);
    zz_all_page_low_16: all("page", LOW, 16);
    zz_all_page_low_20: all("page", LOW, 20);
    zz_all_page_mid_16: all("page", MID, 16);
    zz_all_aside_low_16: all("aside", LOW, 16);
    zz_all_aside_low_20: all("aside", LOW, 20);
    zz_all_aside_mid_16: all("aside", MID, 16);
    zz_all_parked_low_16: all("parked", LOW, 16);
    zz_all_parked_low_20: all("parked", LOW, 20);
    zz_all_parked_mid_16: all("parked", MID, 16);
    zz_all_moves_low_16: all("moves", LOW, 16);
    zz_all_moves_low_20: all("moves", LOW, 20);
    zz_all_moves_mid_16: all("moves", MID, 16);
    zz_all_mapping_low_16: all("mapping", LOW, 16);
    zz_all_mapping_low_20: all("mapping", LOW, 20);
    zz_all_mapping_mid_16: all("mapping", MID, 16);
    zz_all_from_top_question_low_16: all_from_top("question", LOW, 16);
    zz_all_from_top_question_low_20: all_from_top("question", LOW, 20);
    zz_all_from_top_question_mid_16: all_from_top("question", MID, 16);
    zz_all_from_top_decline_low_16: all_from_top("decline", LOW, 16);
    zz_all_from_top_decline_low_20: all_from_top("decline", LOW, 20);
    zz_all_from_top_decline_mid_16: all_from_top("decline", MID, 16);
    zz_all_from_top_inline_low_16: all_from_top("inline", LOW, 16);
    zz_all_from_top_inline_low_20: all_from_top("inline", LOW, 20);
    zz_all_from_top_inline_mid_16: all_from_top("inline", MID, 16);
    zz_all_from_top_page_low_16: all_from_top("page", LOW, 16);
    zz_all_from_top_page_low_20: all_from_top("page", LOW, 20);
    zz_all_from_top_page_mid_16: all_from_top("page", MID, 16);
    zz_all_from_top_aside_low_16: all_from_top("aside", LOW, 16);
    zz_all_from_top_aside_low_20: all_from_top("aside", LOW, 20);
    zz_all_from_top_aside_mid_16: all_from_top("aside", MID, 16);
    zz_all_from_top_parked_low_16: all_from_top("parked", LOW, 16);
    zz_all_from_top_parked_low_20: all_from_top("parked", LOW, 20);
    zz_all_from_top_parked_mid_16: all_from_top("parked", MID, 16);
    zz_all_from_top_moves_low_16: all_from_top("moves", LOW, 16);
    zz_all_from_top_moves_low_20: all_from_top("moves", LOW, 20);
    zz_all_from_top_moves_mid_16: all_from_top("moves", MID, 16);
    zz_all_from_top_mapping_low_16: all_from_top("mapping", LOW, 16);
    zz_all_from_top_mapping_low_20: all_from_top("mapping", LOW, 20);
    zz_all_from_top_mapping_mid_16: all_from_top("mapping", MID, 16);
    zz_pushed_question_low_16: pushed("question", LOW, 16);
    zz_pushed_question_low_20: pushed("question", LOW, 20);
    zz_pushed_question_mid_16: pushed("question", MID, 16);
    zz_pushed_decline_low_16: pushed("decline", LOW, 16);
    zz_pushed_decline_low_20: pushed("decline", LOW, 20);
    zz_pushed_decline_mid_16: pushed("decline", MID, 16);
    zz_pushed_inline_low_16: pushed("inline", LOW, 16);
    zz_pushed_inline_low_20: pushed("inline", LOW, 20);
    zz_pushed_inline_mid_16: pushed("inline", MID, 16);
    zz_pushed_page_low_16: pushed("page", LOW, 16);
    zz_pushed_page_low_20: pushed("page", LOW, 20);
    zz_pushed_page_mid_16: pushed("page", MID, 16);
    zz_pushed_aside_low_16: pushed("aside", LOW, 16);
    zz_pushed_aside_low_20: pushed("aside", LOW, 20);
    zz_pushed_aside_mid_16: pushed("aside", MID, 16);
    zz_pushed_parked_low_16: pushed("parked", LOW, 16);
    zz_pushed_parked_low_20: pushed("parked", LOW, 20);
    zz_pushed_parked_mid_16: pushed("parked", MID, 16);
    zz_pushed_moves_low_16: pushed("moves", LOW, 16);
    zz_pushed_moves_low_20: pushed("moves", LOW, 20);
    zz_pushed_moves_mid_16: pushed("moves", MID, 16);
    zz_pushed_mapping_low_16: pushed("mapping", LOW, 16);
    zz_pushed_mapping_low_20: pushed("mapping", LOW, 20);
    zz_pushed_mapping_mid_16: pushed("mapping", MID, 16);
    zz_press_question_low_16: press("question", LOW, 16);
    zz_press_question_low_20: press("question", LOW, 20);
    zz_press_question_mid_16: press("question", MID, 16);
    zz_press_decline_low_16: press("decline", LOW, 16);
    zz_press_decline_low_20: press("decline", LOW, 20);
    zz_press_decline_mid_16: press("decline", MID, 16);
    zz_press_inline_low_16: press("inline", LOW, 16);
    zz_press_inline_low_20: press("inline", LOW, 20);
    zz_press_inline_mid_16: press("inline", MID, 16);
    zz_press_page_low_16: press("page", LOW, 16);
    zz_press_page_low_20: press("page", LOW, 20);
    zz_press_page_mid_16: press("page", MID, 16);
    zz_press_aside_low_16: press("aside", LOW, 16);
    zz_press_aside_low_20: press("aside", LOW, 20);
    zz_press_aside_mid_16: press("aside", MID, 16);
    zz_press_parked_low_16: press("parked", LOW, 16);
    zz_press_parked_low_20: press("parked", LOW, 20);
    zz_press_parked_mid_16: press("parked", MID, 16);
    zz_press_moves_low_16: press("moves", LOW, 16);
    zz_press_moves_low_20: press("moves", LOW, 20);
    zz_press_moves_mid_16: press("moves", MID, 16);
    zz_press_mapping_low_16: press("mapping", LOW, 16);
    zz_press_mapping_low_20: press("mapping", LOW, 20);
    zz_press_mapping_mid_16: press("mapping", MID, 16);
    zz_inner_mail: inner_over_mail();
    zz_composer: composer();
}

