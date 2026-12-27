//! Throwaway.
use super::*;
use super::answer_in_place::{APPROVES, SHOWS, queue, queued, to_page};
use super::decide_cards::{hold_cards, later, let_go};
use super::decide_list::next_frame;

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        next_frame(cx);
        cx.run_until_parked();
    }
}
fn nothing_read_yet(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.commands_read.borrow_mut().clear();//NEW
        cx.notify();
    });
    cx.run_until_parked();
}
fn approves(cx: &mut VisualTestContext) -> bool {
    drawn(cx, "pinned approve bead-s 7") || drawn(cx, APPROVES)
}
fn command_of(args: usize) -> String {
    let args: Vec<String> = (0..args).map(|n| format!("--crew=builder-{n}")).collect();
    format!("yardr source grant {}", args.join(" "))
}
fn asks_for(yard: &Yard, command: &str, told: &[&str]) {
    let mut row = queued_run("", false);
    row["run"]["command"] = json!(command);
    yard.answer("UserAsks", &queue(&[row]));
    let bead = bead_run_about("Take more mail from airy?", told);
    let mut bead: Value = serde_json::from_str(&bead).unwrap();
    bead["result"]["asks"][0]["run"]["command"] = json!(command);
    yard.answer("Bead", &bead.to_string());
}

/// Ends this process after a while, and a run of mine that was left behind.
fn watch() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let me = std::process::id();
        for at in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Ok(pid) = at.file_name().to_string_lossy().parse::<u32>() else { continue };
            let Ok(line) = std::fs::read(at.path().join("cmdline")) else { continue };
            let line = String::from_utf8_lossy(&line).replace('\0', " ");
            let cwd = std::fs::read_link(at.path().join("cwd")).unwrap_or_default();
            if pid != me && cwd.ends_with("footplate-build/trees/b14") && line.contains("deps/footplate-") | line.contains("out/footplate-") && line.contains("zz_break") && !line.starts_with("cargo") {
                eprintln!("ends my own left run {pid}: {line}");
                let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
            }
        }
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(100));
            eprintln!("WATCH: ended");
            std::process::exit(3);
        });
    });
}

fn top_of(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    });
}

fn floor(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> gpui::Pixels {
    match drawn(cx, "decide pinned") {
        true => bounds_of(cx, "decide pinned").top(),
        false => view.read_with(cx, |v, _| v.decision.bounds().bottom()),
    }
}


fn sized(view: &Entity<Footplate>, size: u8, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        let settings = v.settings.clone();
        v.set(Settings { text: size, ..settings }, cx)
    });
    frames(cx);
}

/// Two commands on one bead in a conversation, both read to the end by one jump.
//ONLYNEW
/// Two commands in view that a read of the queue words anew at once.
#[gpui::test]
fn zz_two_reworded(cx: &mut TestAppContext) { watch();
    let mut told = Vec::new();
    for n in 0..10 { let sent = two_reworded(cx); told.push(format!("{n}: approved 100 ms after its words changed: {sent}")); }
    panic!("{told:#?}");
}
fn two_reworded(cx: &mut TestAppContext) -> bool {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let ask_for = |word: &str| {
        let command = |n: u64| json!(format!("yardr source {word} crm-{n}"));
        let mut one = queued_run("", false);
        one["run"]["command"] = command(7);
        let mut two = queued_run_about("And take mail from north?", "", false);
        two["ask"] = json!(8);
        two["run"]["command"] = command(8);
        yard.answer("UserAsks", &queue(&[one, two]));
        let mut bead: Value =
            serde_json::from_str(&bead_run_about("Take more mail from airy?", &["It asks."])).unwrap();
        bead["result"]["asks"][0]["run"]["command"] = command(7);
        let mut second = bead["result"]["asks"][0].clone();
        second["ask"] = json!(8);
        second["question"] = json!("And take mail from north?");
        second["run"]["command"] = command(8);
        bead["result"]["asks"].as_array_mut().unwrap().push(second);
        yard.answer("Bead", &bead.to_string());
    };
    ask_for("grant");
    yard.answer("ApproveAsk", r#"{"error": {"code": "error", "message": "not now"}}"#);
    let said = ["ask 7 waits for you", "ask 8 waits for you"];
    mails(&yard, &said);
    let (view, cx) = opened(&yard, &said, cx);
    cx.simulate_resize(gpui::size(px(1200.), px(1400.)));
    wait(cx, "the card", |cx| has_bead(&view, cx, "bead-s"));
    frames(cx);
    let clock = hold_cards(&view, cx);
    later(&clock, 5_000);
    assert!(drawn(cx, APPROVES) && drawn(cx, "approve bead-s 8"));
    ask_for("purge");
    yard.emit(
        &json!({"seq": 21, "kind": "noted", "actor": "yardmaster", "bead": "bead-s",
            "data": {"note": 21}, "at": "2026-10-10T12:00:00Z"})
        .to_string(),
    );
    wait(cx, "the other command", |cx| {
        view.read_with(cx, |v, _| {
            let run = v.model.as_ref().unwrap().run("bead-s", 7);
            run.is_some_and(|run| run.line().contains("purge"))
        })
    });
    frames(cx);
    later(&clock, 100);
    assert!(drawn(cx, APPROVES));
    click_on(cx, APPROVES);
    cx.run_until_parked();
    frames(cx);
    !yard.asked("ApproveAsk").is_empty()
}
//ENDNEW

/// The heading of a command's block was in view, the command was not.
#[gpui::test]
fn zz_heading_is_no_command(cx: &mut TestAppContext) { watch();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(300), &["airy asks for it."; 4]);
    yard.answer("ApproveAsk", "{}");
    let (view, cx) = opened_on_the_ask(env_on(&yard, &file), &file, cx);
    let mut told = Vec::new();
    for high in (420..640).step_by(6) {
        cx.simulate_resize(gpui::size(px(960.), px(high as f32)));
        top_of(&view, cx);
        frames(cx);
        nothing_read_yet(&view, cx);
        frames(cx);
        let floor = floor(&view, cx);
        let (run, command) = (bounds_of(cx, "run bead-s 7"), bounds_of(cx, "run command bead-s 7"));
        if command.top() < floor || run.top() > floor { continue; }
        cx.simulate_keystrokes("secondary-end");
        frames(cx);
        if approves(cx) {
            cx.simulate_keystrokes("secondary-enter");
            cx.run_until_parked();
            told.push(format!("{high}: block {:?} command {:?} floor {floor:?} sent {}", run.top(), command.top(), yard.asked("ApproveAsk").len()));
            break;
        }
    }
    panic!("{told:#?}");
}

/// Words with a pick on a card in place, with line breaks.
#[gpui::test]
fn zz_inline_words_grow(cx: &mut TestAppContext) { watch();
    let mut told = Vec::new();
    for page in [false, true] {
        let yard = Yard::start();
        a_yard_of_jo(&yard);
        yard.answer("UserAsks", &queue(&[queued(3)]));
        yard.answer("Bead", &bead_three());
        let said = ["one", "ask 3 waits for you"];
        mails(&yard, &said);
        let (view, cx) = opened(&yard, &said, cx);
        cx.simulate_resize(gpui::size(px(960.), px(640.)));
        wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
        if page { to_page(&view, "bead-a", cx); }
        frames(cx);
        cx.simulate_keystrokes("f6 i");
        frames(cx);
        for line in 0..8 {
            cx.simulate_input("not this week");
            cx.simulate_keystrokes("shift-enter");
            frames(cx);
            let pane = view.read_with(cx, |v, _| match page {
                true => v.decision.bounds(),
                false => v.mail.viewport_bounds(),
            });
            let words = bounds_of(cx, "words bead-a 3");
            told.push(format!("page {page} line {line}: words {:?} pane {:?}", words.bottom(), pane.bottom()));
        }
    }
    panic!("{told:#?}");
}

fn place(view: &Entity<Footplate>, field: &str, cx: &mut VisualTestContext) -> (bool, String) {
    let floor = floor(view, cx);
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    let words = bounds_of(cx, field);
    let bad = words.bottom() > floor + px(1.) || words.bottom() < pane.top() + px(20.);
    (bad, format!("words {:?}..{:?} pane {:?}..{:?} floor {floor:?}", words.top(), words.bottom(), pane.top(), pane.bottom()))
}

/// A decline the yard refused in a long sentence, typed on.
fn refused_then_typed(size: u8, (wide, high): (f32, f32), door: &'static str, cx: &mut TestAppContext) {
    let question = door != "run";
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let why = "airy is no peer of this yard any more, so that nothing it asked for can be declined to it: the peer was removed by the yardmaster an hour ago with every card it had filed, and this one is kept for the record alone until the next sweep of the store takes it away";
    let said = json!({"error": {"code": "error", "message": why}}).to_string();
    a_yard_of_jo(&yard);
    let (view, cx) = match question {
        true => {
            yard.answer("UserAsks", &queue(&[queued(3), queued(4)]));
            yard.answer("Bead", &bead_three());
            let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
            to_decisions(&view, cx);
            wait(cx, "the card", |cx| has_bead(&view, cx, "bead-a"));
            (view, cx)
        }
        false => {
            asks_for(&yard, &command_of(20), &["airy asks for it."; 3]);
            opened_on_the_ask(env_on(&yard, &file), &file, cx)
        }
    };
    // A decline whose answer was lost, or an answer the yard refused.
    yard.answer("DeclineAsk", r#"{"error": "gone"}"#);
    yard.answer("AnswerAsk", &said);
    cx.simulate_resize(gpui::size(px(wide), px(high)));
    sized(&view, size, cx);
    let (bead, ask) = view.read_with(cx, |v, _| v.model.as_ref().unwrap().current_ask()).unwrap();
    let field = format!("words {bead} {ask}");
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let key = if door == "answer" { "i" } else { "d" };
    cx.simulate_keystrokes(key);
    let_go(cx, key);
    frames(cx);
    let mut told = Vec::new();
    cx.simulate_input("not this week");
    frames(cx);
    cx.simulate_keystrokes("enter");
    for _ in 0..200 {
        cx.run_until_parked();
        if !refused_of(&view, cx, &bead, ask).is_empty() { break; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let has = refused_of(&view, cx, &bead, ask);
    if has.is_empty() {
        let all = view.read_with(cx, |v, cx| (v.refused.clone(), v.declines(&bead, ask), v.line.read(cx).value().to_string()));
        panic!("NO REFUSAL asked {:?} notice {:?} {all:?}", yard.asked("DeclineAsk"), notice(&view, cx));
    }
    let_go(cx, "enter");
    frames(cx);
    for line in 0..7 {
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
        cx.simulate_input("nor next week");
        frames(cx);
        let (bad, at) = place(&view, &field, cx);
        let state = view.update_in(cx, |v, window, cx| (v.line.focus_handle(cx).is_focused(window), v.focus.is_focused(window), v.line.read(cx).value().to_string(), v.decision.offset().y));
        told.push(format!("{size} {wide}x{high} {door} line {line}: {} {at} {state:?}", if bad { "HIDDEN" } else { "ok" }));
    }
    panic!("REFUSED {size} {wide}x{high} {door}: {told:#?}");
}
macro_rules! refused {
    ($($name:ident $size:expr, $wide:expr, $high:expr, $question:expr;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) { watch(); refused_then_typed($size, ($wide, $high), $question, cx) }
    )*};
}
refused! {
    zz_refused_0 14, 960., 640., "run";
    zz_refused_1 14, 960., 640., "decline";
    zz_refused_2 14, 960., 640., "answer";
    zz_refused_3 16, 960., 640., "run";
    zz_refused_4 16, 960., 640., "decline";
    zz_refused_5 16, 960., 640., "answer";
    zz_refused_6 14, 624., 418., "run";
    zz_refused_7 14, 624., 418., "decline";
    zz_refused_8 14, 624., 418., "answer";
    zz_refused_9 16, 624., 418., "run";
    zz_refused_10 16, 624., 418., "decline";
    zz_refused_11 16, 624., 418., "answer";
    zz_refused_12 18, 624., 418., "run";
    zz_refused_13 18, 624., 418., "decline";
    zz_refused_14 18, 624., 418., "answer";
    zz_refused_15 20, 624., 418., "run";
    zz_refused_16 20, 624., 418., "decline";
    zz_refused_17 20, 624., 418., "answer";
    zz_refused_18 14, 800., 560., "run";
    zz_refused_19 14, 800., 560., "decline";
    zz_refused_20 14, 800., 560., "answer";
    zz_refused_21 18, 800., 560., "run";
    zz_refused_22 18, 800., 560., "decline";
    zz_refused_23 18, 800., 560., "answer";
    zz_refused_24 20, 1280., 800., "run";
    zz_refused_25 20, 1280., 800., "decline";
    zz_refused_26 20, 1280., 800., "answer";
}

/// A weighty pick that takes its number back, answered with words or declined,
/// refused, and typed on.
fn weighty_typed_on(size: u8, (wide, high): (f32, f32), door: &'static str, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_mapping_ask(&yard, &file, cx);
    unlock_as(&view, cx, false, false);
    let why = "the sender was mapped to another person an hour ago by the yardmaster, and this ask is closed for good: ask the crew to file it again if it is still wanted";
    yard.answer("DeclineAsk", r#"{"error": "gone"}"#);
    yard.answer("AnswerAsk", &json!({"error": {"code": "error", "message": why}}).to_string());
    cx.simulate_resize(gpui::size(px(wide), px(high)));
    sized(&view, size, cx);
    let field = "words bead-s 7";
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let mut told = Vec::new();
    if door == "decline" {
        cx.simulate_keystrokes("d");
        let_go(cx, "d");
        frames(cx);
        cx.simulate_input("not this week");
        for _ in 0..3 {
            cx.simulate_keystrokes("shift-enter");
            let_go(cx, "enter");
            cx.simulate_input("nor next week");
            frames(cx);
        }
    } else {
        cx.simulate_keystrokes("1");
        super::declines::focus_the_line(&view, cx);
        cx.simulate_input("she is new here");
        frames(cx);
        view.update_in(cx, |v, window, cx| window.focus(&v.typeback.focus_handle(cx), cx));
        cx.simulate_input("7");
        frames(cx);
        click_on(cx, "decide pane");
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    }
    cx.simulate_keystrokes("enter");
    for _ in 0..200 {
        cx.run_until_parked();
        if !refused_of(&view, cx, "bead-s", 7).is_empty() { break; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let_go(cx, "enter");
    frames(cx);
    let refused = refused_of(&view, cx, "bead-s", 7);
    super::declines::focus_the_line(&view, cx);
    frames(cx);
    for line in 0..7 {
        cx.simulate_keystrokes("shift-enter");
        let_go(cx, "enter");
        cx.simulate_input("nor next week");
        frames(cx);
        let (bad, at) = place(&view, field, cx);
        told.push(format!("line {line}: {} {at}", if bad { "HIDDEN" } else { "ok" }));
    }
    panic!("WEIGHTY {size} {wide}x{high} {door} refused {:?} asked {}: {told:#?}", refused.len(), yard.asked("AnswerAsk").len() + yard.asked("DeclineAsk").len());
}
macro_rules! weighty {
    ($($name:ident $size:expr, $wide:expr, $high:expr, $door:expr;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) { watch(); weighty_typed_on($size, ($wide, $high), $door, cx) }
    )*};
}
weighty! {
    zz_weighty_0_decline 14, 624., 418., "decline";
    zz_weighty_0_answer 14, 624., 418., "answer";
    zz_weighty_1_decline 16, 624., 418., "decline";
    zz_weighty_1_answer 16, 624., 418., "answer";
    zz_weighty_2_decline 18, 624., 418., "decline";
    zz_weighty_2_answer 18, 624., 418., "answer";
    zz_weighty_3_decline 20, 624., 418., "decline";
    zz_weighty_3_answer 20, 624., 418., "answer";
    zz_weighty_4_decline 14, 800., 560., "decline";
    zz_weighty_4_answer 14, 800., 560., "answer";
    zz_weighty_5_decline 16, 800., 560., "decline";
    zz_weighty_5_answer 16, 800., 560., "answer";
    zz_weighty_6_decline 20, 800., 560., "decline";
    zz_weighty_6_answer 20, 800., 560., "answer";
    zz_weighty_7_decline 14, 960., 640., "decline";
    zz_weighty_7_answer 14, 960., 640., "answer";
    zz_weighty_8_decline 16, 960., 640., "decline";
    zz_weighty_8_answer 16, 960., 640., "answer";
    zz_weighty_9_decline 20, 960., 640., "decline";
    zz_weighty_9_answer 20, 960., 640., "answer";
}

/// The caret in the first line of a long decline, a line put in there.
fn caret_first(size: u8, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(60), &["airy asks for it."; 8]);
    let (view, cx) = opened_on_the_ask(env_on(&yard, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    sized(&view, size, cx);
    let field = "words bead-s 7";
    cx.simulate_keystrokes("d");
    let_go(cx, "d");
    frames(cx);
    cx.simulate_input("no");
    for _ in 0..6 {
        cx.simulate_keystrokes("shift-enter");
        cx.simulate_input("not this week");
        frames(cx);
    }
    for _ in 0..6 { cx.simulate_keystrokes("up"); }
    frames(cx);
    // The wheel brings the first line into view.
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    for _ in 0..20 {
        if bounds_of(cx, field).top() >= pane.top() + px(10.) { break; }
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: gpui::point(pane.right() - px(12.), pane.center().y),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(30.))),
            ..Default::default()
        });
        frames(cx);
    }
    let row = view.read_with(cx, |v, cx| v.line.read(cx).cursor_position().line);
    let before = bounds_of(cx, field);
    cx.simulate_keystrokes("shift-enter");
    frames(cx);
    let after = bounds_of(cx, field);
    let row_after = view.read_with(cx, |v, cx| v.line.read(cx).cursor_position().line);
    panic!("CARET {size}: line {row} -> {row_after}: field {before:?} -> {after:?}, pane {:?}..{:?}", pane.top(), pane.bottom());
}
#[gpui::test]
fn zz_caret_max(cx: &mut TestAppContext) { watch(); caret_first(20, cx) }
#[gpui::test]
fn zz_caret_16(cx: &mut TestAppContext) { watch(); caret_first(16, cx) }
#[gpui::test]
fn zz_caret_18(cx: &mut TestAppContext) { watch(); caret_first(18, cx) }

/// Scrolled away from a long decline by the wheel to read the command, the text is made
/// larger or the window narrower.
fn scrolled_away(what: &str, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    asks_for(&yard, &command_of(60), &["airy asks for it."; 8]);
    let (view, cx) = opened_on_the_ask(env_on(&yard, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    frames(cx);
    cx.simulate_keystrokes("d");
    let_go(cx, "d");
    frames(cx);
    cx.simulate_input("not this week since the crew is out of town and nobody reads what airy sends, so it waits until they are back on Monday morning at the earliest");
    frames(cx);
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    for _ in 0..40 {
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: gpui::point(pane.right() - px(12.), pane.center().y),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(60.))),
            ..Default::default()
        });
        frames(cx);
    }
    let at = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.decision.offset().y);
    let before = at(cx);
    match what {
        "larger" => cx.simulate_keystrokes("secondary-+"),
        "narrower" => cx.simulate_resize(gpui::size(px(700.), px(640.))),
        _ => (),
    }
    cx.run_until_parked();
    frames(cx);
    panic!("AWAY {what}: offset {before:?} -> {:?}", at(cx));
}
#[gpui::test]
fn zz_scrolled_larger(cx: &mut TestAppContext) { watch(); scrolled_away("larger", cx) }
#[gpui::test]
fn zz_scrolled_narrower(cx: &mut TestAppContext) { watch(); scrolled_away("narrower", cx) }
#[gpui::test]
fn zz_scrolled_nothing(cx: &mut TestAppContext) { watch(); scrolled_away("nothing", cx) }

//ONLYNEW2
/// The pinned row and the card in place are as high with Show Command as with Approve.
fn row_heights(size: u8, unlock: bool, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    let (view, cx) = opened_on_a_weighty_run_ask(&yard, &file, cx);
    unlock_as(&view, cx, unlock, false);
    sized(&view, size, cx);
    let mut told = Vec::new();
    let mut compared = 0;
    for wide in (624..1100).step_by(17) {
        for high in [418., 520.] {
            cx.simulate_resize(gpui::size(px(wide as f32), px(high)));
            top_of(&view, cx);
            frames(cx);
            nothing_read_yet(&view, cx);
            frames(cx);
            let high_of = |cx: &mut VisualTestContext| {
                let pinned = drawn(cx, "decide pinned").then(|| bounds_of(cx, "decide pinned").size.height);
                let band = view.read_with(cx, |v, _| v.decision.bounds_for_item(0).map(|b| b.size.height));
                (pinned, band)
            };
            let before = (approves(cx), high_of(cx));
            for _ in 0..12 {
                if approves(cx) { break; }
                cx.simulate_keystrokes("secondary-enter");
                let_go(cx, "enter");
                frames(cx);
            }
            top_of(&view, cx);
            frames(cx);
            let after = (approves(cx), high_of(cx));
            if before.0 || !after.0 { told.push(format!("{wide}x{high}: before {before:?} after {after:?} NOT COMPARED")); continue; }
            compared += 1;
            if before.1 != after.1 { told.push(format!("{wide}x{high}: {before:?} {after:?}")); }
        }
    }
    panic!("HEIGHTS {size} unlock {unlock} compared {compared}: {told:#?}");
}
#[gpui::test]
fn zz_heights_11(cx: &mut TestAppContext) { watch(); row_heights(11, true, cx) }
#[gpui::test]
fn zz_heights_14(cx: &mut TestAppContext) { watch(); row_heights(14, true, cx) }
#[gpui::test]
fn zz_heights_20(cx: &mut TestAppContext) { watch(); row_heights(20, true, cx) }
#[gpui::test]
fn zz_heights_20b(cx: &mut TestAppContext) { watch(); row_heights(20, false, cx) }
#[gpui::test]
fn zz_heights_17b(cx: &mut TestAppContext) { watch(); row_heights(17, false, cx) }
//ENDNEW2
