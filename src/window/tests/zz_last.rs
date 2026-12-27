//! Throwaway: breaks b16.
use super::*;

use super::answer_in_place::{queue, queued};
use super::decide_cards::let_go;
use super::decide_list::next_frame;
use super::read_first::{frames, noted};

const WORDS: &str = "words bead-a 3";

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }
}

fn long(n: usize) -> String {
    "The link was made in the spring and has carried little. ".repeat(n)
}

fn bead_with(ask3: usize, ask4: usize) -> String {
    let mut more: Value = serde_json::from_str(&bead_three()).unwrap();
    more["result"]["asks"][0]["context"] = json!(vec![long(2); ask3]);
    more["result"]["asks"][1]["context"] = json!(vec![long(2); ask4]);
    more.to_string()
}

/// `over` mails over the card of ask 3, and `under` under it, ask 4 at `four`.
fn letters(over: u64, under: u64, four: bool) -> Vec<Value> {
    let mut out = Vec::new();
    let total = over + 1 + under;
    for seq in 1..=total {
        let text = if seq == over + 1 {
            "ask 3 waits for you".to_string()
        } else if four && seq == over + 2 {
            "ask 4 waits for you".to_string()
        } else {
            long((seq % 7) as usize + 1)
        };
        out.push(json!({"seq": seq, "at": mailed(seq), "from": "yardmaster", "to": "jo",
            "text": text, "read": true}));
    }
    out
}

fn setup(yard: &Yard, over: u64, under: u64, four: bool) {
    a_yard_of_jo(yard);
    let asks = match four {
        true => vec![queued(3), queued(4)],
        false => vec![queued(3)],
    };
    yard.answer("UserAsks", &queue(&asks));
    yard.answer("Bead", &bead_with(2, 1));
    yard.converse("yardmaster", letters(over, under, four));
}

fn open_talk<'a>(
    yard: &Yard,
    size: (f32, f32),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        crate::theme::kit_ensure(cx);
        cx.set_reduce_motion(true);
        bind_keys(cx);
    });
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            let view = Footplate::new(yard.client(), "jo".into(), window, cx);
            window.focus(&view.line.focus_handle(cx), cx);
            view
        });
        built = Some(view.clone());
        gpui_kit::base::Root::new(view, window, cx)
    });
    let view = built.unwrap();
    wait(cx, "the talk", |cx| !texts(&view, cx).is_empty());
    cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    settle(cx);
    (view, cx)
}

fn settle(cx: &mut VisualTestContext) {
    frames(cx);
    cx.update(|window, _| window.refresh());
    frames(cx);
}

fn mail_arrives(yard: &Yard, seq: u64, n: usize) {
    let data = json!({"to": "jo", "to_user": true, "text": format!("{seq} {}", long(n))});
    let mail = json!({"seq": seq, "kind": "mail", "actor": "yardmaster",
        "data": data, "at": "2026-10-08T09:41:00Z"});
    yard.emit(&mail.to_string());
}

fn arrives(yard: &Yard, seq: u64, n: usize, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    mail_arrives(yard, seq, n);
    let head = format!("{seq} ");
    wait(cx, "the mail", |cx| {
        texts(view, cx).last().is_some_and(|t| t.starts_with(&head))
    });
}

fn stands(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> (bool, usize) {
    view.read_with(cx, |v, _| (v.at_bottom(), v.new_below))
}

fn on_card(view: &Entity<Footplate>, ask: u64, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| {
        let card = v.inline_cards.get(&("bead-a".to_string(), ask));
        match card {
            Some(card) => card
                .words
                .as_ref()
                .map(|w| w.read(cx).value().to_string())
                .unwrap_or("<no field>".into()),
            None => "<no card>".into(),
        }
    })
}

fn field_of(ask: u64) -> &'static str {
    match ask {
        3 => WORDS,
        _ => "words bead-a 4",
    }
}

/// Where the field stands relative to the pane, with no frame drawn for it.
fn field_now(
    view: &Entity<Footplate>,
    ask: u64,
    cx: &mut VisualTestContext,
) -> Option<(f32, f32, f32, f32)> {
    let pane = view.read_with(cx, |v, _| v.mail.viewport_bounds());
    let at = cx.debug_bounds(field_of(ask))?;
    Some((
        f32::from(at.top()),
        f32::from(at.bottom()),
        f32::from(pane.top()),
        f32::from(pane.bottom()),
    ))
}

fn whole(at: Option<(f32, f32, f32, f32)>) -> bool {
    at.is_some_and(|(top, bottom, from, to)| top >= from - 1. && bottom <= to + 1.)
}

fn focus_field(view: &Entity<Footplate>, ask: u64, cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.simulate_keystrokes("f6");
        let_go(cx, "f6");
        frames(cx);
        let at = view.update_in(cx, |v, window, cx| v.inline_focused_at(window, cx));
        if at == Some(("bead-a".to_string(), ask)) {
            break;
        }
    }
    cx.simulate_keystrokes("i");
    let_go(cx, "i");
    frames(cx);
}

fn set_text(view: &Entity<Footplate>, text: u8, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        let settings = v.settings.clone();
        v.set(Settings { text, ..settings }, cx)
    });
}

fn settle_if_gone(view: &Entity<Footplate>, log: &mut Vec<String>, cx: &mut VisualTestContext) -> bool {
    settle(cx);
    if view.read_with(cx, |v, _| v.mail_open()) {
        return false;
    }
    log.push("gone and back".into());
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    set_text(view, 16, cx);
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.mail_open()), "{log:?}");
    settle(cx);
    true
}

/// How the conversation stands.
fn say(view: &Entity<Footplate>, ask: u64, cx: &mut VisualTestContext) -> String {
    let at = field_now(view, ask, cx);
    view.read_with(cx, |v, _| {
        let top = v.mail.logical_scroll_top();
        format!(
            "field {at:?} top {} {:?} newest {} below {} frame {}{}",
            top.item_ix, top.offset_in_item, v.at_bottom(), v.new_below, v.frame, held_words(v)
        )
    })
}
//HEAD
fn held_words(v: &Footplate) -> String {
    format!(" held {:?} due {} caret {} stood {:?}", v.inline_held, v.card_due, v.caret_due.get(), v.stood)
}
//END
const LETTERS: &[&str] = &["a", "b", "d", "e", "x", "n", "1", "2", "i", "o"];

/// Random work with a card typed on.
fn fuzz_typed(seed: u64, build: bool, cx: &mut TestAppContext) -> Vec<String> {
    let mut bad = Vec::new();
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let yard = Yard::start();
    let four = rng.next(2) == 1;
    let (over, under) = (rng.next(90), rng.next(8) + four as u64);
    setup(&yard, over, under, four);
    if build {
        yard.answer("Flows", &panel_flows());
        yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    }
    let wide = if build { 1300. } else { 960. };
    let (view, cx) = open_talk(&yard, (wide, 700.), cx);
    if build {
        view.update_in(cx, |v, window, cx| {
            let flow = Selected::Flow("yardr".into(), "default".into(), String::new());
            v.select(flow, window, cx);
            v.set_flow_view(crate::model::FlowView::Build, cx);
        });
        wait(cx, "the card beside it", |cx| {
            drawn(cx, "build stage new") && view.read_with(cx, |v, _| v.mail_open())
        });
        view.update_in(cx, |v, window, cx| window.focus(&v.line.focus_handle(cx), cx));
        settle(cx);
    }
    let mut seq = over + 1 + under + 30;
    let mut log = vec![format!("seed {seed} over {over} under {under} four {four} build {build}")];
    let mut ask = 3;
    let mut words = [String::new(), String::new()];
    focus_field(&view, ask, cx);
    let at = view.update_in(cx, |v, window, cx| v.inline_focused_at(window, cx));
    if at != Some(("bead-a".to_string(), 3)) {
        bad.push(format!("{log:?}: no focus {at:?}"));
        return bad;
    }
    let mut over_it = false;
    for step in 0..36 {
        let op = rng.next(14);
        let fast = rng.next(3) == 0;
        match op {
            0..=3 if !over_it => {
                let key = LETTERS[rng.next(LETTERS.len() as u64) as usize];
                log.push(format!("type {key}"));
                cx.simulate_keystrokes(key);
                let_go(cx, key);
                words[(ask - 3) as usize].push_str(key);
            }
            4 => {
                if !over_it {
                    log.push("newline".into());
                    cx.simulate_keystrokes("shift-enter");
                    let_go(cx, "enter");
                    words[(ask - 3) as usize].push('\n');
                }
            }
            5 | 6 => {
                seq += 1;
                let n = rng.next(20) as usize + 1;
                log.push(format!("mail {n}"));
                arrives(&yard, seq, n, &view, cx);
            }
            7 => {
                let (a, b) = (rng.next(6) as usize, rng.next(8) as usize);
                log.push(format!("bead {a} {b}"));
                yard.answer("Bead", &bead_with(a, b));
                let reads = yard.asked("Bead").len();
                seq += 1;
                noted(&yard, seq, "bead-a");
                wait(cx, "read", |_| yard.asked("Bead").len() > reads);
                cx.run_until_parked();
            }
            8 => {
                let was = texts(&view, cx).len();
                let more = view.update(cx, |v, cx| {
                    let effects = v.model.as_mut().unwrap().older();
                    let more = !effects.is_empty();
                    v.run(effects, cx);
                    more
                });
                log.push(format!("older {more}"));
                if more {
                    wait(cx, "older", |cx| texts(&view, cx).len() > was);
                }
            }
            9 | 10 => {
                let high = 418. + rng.next(500) as f32;
                let w = match build {
                    true => 1200. + rng.next(400) as f32,
                    false => 624. + rng.next(700) as f32,
                };
                log.push(format!("size {w} {high}"));
                cx.simulate_resize(gpui::size(px(w), px(high)));
            }
            11 => {
                let text = 13 + rng.next(8) as u8;
                log.push(format!("text {text}"));
                set_text(&view, text, cx);
            }
            12 => {
                if over_it {
                    log.push("shut".into());
                    cx.simulate_keystrokes("escape");
                    let_go(cx, "escape");
                    over_it = false;
                } else {
                    let which = rng.next(3);
                    log.push(format!("over {which}"));
                    match which {
                        0 => cx.simulate_keystrokes("secondary-k"),
                        1 => view.update(cx, |v, cx| v.toggle_keys(cx)),
                        _ => view.update_in(cx, |v, window, cx| {
                            v.open_image("aa11".into(), 7, "shed.png".into(), window, cx)
                        }),
                    }
                    over_it = true;
                }
            }
            _ => {
                if four && !over_it {
                    ask = if ask == 3 { 4 } else { 3 };
                    log.push(format!("walk {ask}"));
                    cx.simulate_keystrokes("escape");
                    let_go(cx, "escape");
                    focus_field(&view, ask, cx);
                }
            }
        }
        // Beside Build the column goes where the window has no room for it.
        if build && settle_if_gone(&view, &mut log, cx) {
            let got = on_card(&view, ask, cx);
            if got != words[(ask - 3) as usize] {
                bad.push(format!("LOST GONE step {step} {got:?} want {words:?} {log:?}"));
                return bad;
            }
            if !over_it {
                focus_field(&view, ask, cx);
            }
            continue;
        }
        let mut trail = vec![say(&view, ask, cx)];
        if fast {
            next_frame(cx);
        } else {
            for _ in 0..8 {
                next_frame(cx);
                cx.run_until_parked();
                trail.push(say(&view, ask, cx));
            }
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            trail.push(say(&view, ask, cx));
            frames(cx);
        }
        if over_it {
            continue;
        }
        let got = [on_card(&view, 3, cx), on_card(&view, 4, cx)];
        let line = typed(&view, cx);
        if got[(ask - 3) as usize] != words[(ask - 3) as usize]
            || (four && got[(4 - ask) as usize] != words[(4 - ask) as usize])
            || !line.is_empty()
        {
            bad.push(format!("LOST step {step} {got:?} want {words:?} line {line:?} {log:?}"));
            return bad;
        }
        if !fast {
            let at = field_now(&view, ask, cx);
            let out = at.is_none_or(|(t, b, from, to)| b <= from + 8. || t >= to - 8.);
            if out {
                bad.push(format!("OUT step {step} {at:?} {log:?}\n   {}", trail.join("\n   ")));
                if at.is_none() || bad.len() > 2 {
                    return bad;
                }
            }
        }
    }
    bad
}

macro_rules! seeds {
    ($f:ident $build:literal $($name:ident $seed:literal)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let bad = $f($seed, $build, cx);
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        }
    )*};
}
seeds! { fuzz_typed false typed_1x 7001 typed_2x 7002 typed_3x 7003 typed_4x 7004 typed_5x 7005 typed_6x 7006 typed_7x 7007 typed_8x 7008 typed_9x 7009 typed_10x 7010 typed_11x 7011 typed_12x 7012 typed_13x 7013 typed_14x 7014 typed_15x 7015 typed_16x 7016 typed_17x 7017 typed_18x 7018 typed_19x 7019 typed_20x 7020 typed_21x 7021 typed_22x 7022 typed_23x 7023 typed_24x 7024 typed_25x 7025 typed_26x 7026 typed_27x 7027 typed_28x 7028 typed_29x 7029 typed_30x 7030 typed_31x 7031 typed_32x 7032 typed_33x 7033 typed_34x 7034 typed_35x 7035 typed_36x 7036 typed_37x 7037 typed_38x 7038 typed_39x 7039 typed_40x 7040 typed_41x 7041 typed_42x 7042 typed_43x 7043 typed_44x 7044 typed_45x 7045 typed_46x 7046 typed_47x 7047 typed_48x 7048 }
seeds! { fuzz_typed true typed_build_300x 7300 typed_build_301x 7301 typed_build_302x 7302 typed_build_303x 7303 typed_build_304x 7304 typed_build_305x 7305 typed_build_306x 7306 typed_build_307x 7307 typed_build_308x 7308 typed_build_309x 7309 typed_build_310x 7310 typed_build_311x 7311 typed_build_312x 7312 typed_build_313x 7313 typed_build_314x 7314 typed_build_315x 7315 typed_build_316x 7316 typed_build_317x 7317 typed_build_318x 7318 typed_build_319x 7319 typed_build_320x 7320 typed_build_321x 7321 typed_build_322x 7322 typed_build_323x 7323 }

/// Nobody types on a card: the newest is followed.
fn fuzz_follow(seed: u64, build: bool, cx: &mut TestAppContext) -> Vec<String> {
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let yard = Yard::start();
    let four = rng.next(2) == 1;
    let (over, under) = (rng.next(60), rng.next(8) + four as u64);
    setup(&yard, over, under, four);
    if build {
        yard.answer("Flows", &panel_flows());
        yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    }
    let wide = if build { 1300. } else { 960. };
    let (view, cx) = open_talk(&yard, (wide, 700.), cx);
    if build {
        view.update_in(cx, |v, window, cx| {
            let flow = Selected::Flow("yardr".into(), "default".into(), String::new());
            v.select(flow, window, cx);
            v.set_flow_view(crate::model::FlowView::Build, cx);
        });
        wait(cx, "the line", |cx| {
            drawn(cx, "build stage new") && view.read_with(cx, |v, _| v.mail_open())
        });
        view.update_in(cx, |v, window, cx| window.focus(&v.line.focus_handle(cx), cx));
        settle(cx);
    }
    let mut seq = over + 1 + under + 30;
    let mut log = vec![format!("seed {seed} over {over} under {under} four {four} build {build}")];
    // Some begin with a card that was walked to and left.
    if rng.next(2) == 1 {
        log.push("f6 i esc esc end".into());
        cx.simulate_keystrokes("f6 i");
        cx.simulate_input("so");
        frames(cx);
        cx.simulate_keystrokes("escape");
        let_go(cx, "escape");
        frames(cx);
        cx.simulate_keystrokes("escape");
        let_go(cx, "escape");
        frames(cx);
        cx.simulate_keystrokes("secondary-end");
        settle(cx);
    }
    let mut over_it = false;
    for step in 0..30 {
        match rng.next(9) {
            0..=2 => {
                seq += 1;
                let n = rng.next(20) as usize + 1;
                log.push(format!("mail {n}"));
                arrives(&yard, seq, n, &view, cx);
            }
            3 => {
                let (a, b) = (rng.next(6) as usize, rng.next(8) as usize);
                log.push(format!("bead {a} {b}"));
                yard.answer("Bead", &bead_with(a, b));
                let reads = yard.asked("Bead").len();
                seq += 1;
                noted(&yard, seq, "bead-a");
                wait(cx, "read", |_| yard.asked("Bead").len() > reads);
                cx.run_until_parked();
            }
            4 | 5 => {
                let high = 418. + rng.next(500) as f32;
                let w = match build {
                    true => 1200. + rng.next(400) as f32,
                    false => 624. + rng.next(700) as f32,
                };
                log.push(format!("size {w} {high}"));
                cx.simulate_resize(gpui::size(px(w), px(high)));
            }
            6 => {
                if over_it {
                    log.push("shut".into());
                    cx.simulate_keystrokes("escape");
                    let_go(cx, "escape");
                    over_it = false;
                } else {
                    let which = rng.next(4);
                    log.push(format!("over {which}"));
                    match which {
                        0 => cx.simulate_keystrokes("secondary-k"),
                        1 => view.update(cx, |v, cx| v.toggle_keys(cx)),
                        2 => view.update_in(cx, |v, window, cx| {
                            v.open_image("aa11".into(), 7, "shed.png".into(), window, cx)
                        }),
                        _ => {
                            view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
                            settle(cx);
                            seq += 1;
                            arrives(&yard, seq, 9, &view, cx);
                            view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
                        }
                    }
                    over_it = which < 3;
                }
            }
            7 => {
                log.push("type in the line".into());
                if !over_it {
                    cx.simulate_input("z");
                    if seed % 2 == 0 {
                        cx.simulate_keystrokes("shift-enter");
                    }
                }
            }
            _ => {
                let was = texts(&view, cx).len();
                let more = view.update(cx, |v, cx| {
                    let effects = v.model.as_mut().unwrap().older();
                    let more = !effects.is_empty();
                    v.run(effects, cx);
                    more
                });
                log.push(format!("older {more}"));
                if more {
                    wait(cx, "older", |cx| texts(&view, cx).len() > was);
                }
            }
        }
        if build && settle_if_gone(&view, &mut log, cx) {
            continue;
        }
        settle(cx);
        let jump = view.read_with(cx, |v, _| v.shows_jump());
        if stands(&view, cx) != (true, 0) || jump {
            return vec![format!("OFF step {step} {:?} jump {jump} {log:?}", stands(&view, cx))];
        }
    }
    Vec::new()
}

seeds! { fuzz_follow false follow_1x 7001 follow_2x 7002 follow_3x 7003 follow_4x 7004 follow_5x 7005 follow_6x 7006 follow_7x 7007 follow_8x 7008 follow_9x 7009 follow_10x 7010 follow_11x 7011 follow_12x 7012 follow_13x 7013 follow_14x 7014 follow_15x 7015 follow_16x 7016 follow_17x 7017 follow_18x 7018 follow_19x 7019 follow_20x 7020 follow_21x 7021 follow_22x 7022 follow_23x 7023 follow_24x 7024 follow_25x 7025 follow_26x 7026 follow_27x 7027 follow_28x 7028 follow_29x 7029 follow_30x 7030 follow_31x 7031 follow_32x 7032 }
seeds! { fuzz_follow true follow_build_50x 7050 follow_build_51x 7051 follow_build_52x 7052 follow_build_53x 7053 follow_build_54x 7054 follow_build_55x 7055 follow_build_56x 7056 follow_build_57x 7057 follow_build_58x 7058 follow_build_59x 7059 follow_build_60x 7060 follow_build_61x 7061 follow_build_62x 7062 follow_build_63x 7063 follow_build_64x 7064 follow_build_65x 7065 }

/// Small steps lower and higher, a letter typed in each frame.
fn steps(under: u64, wide: bool, cx: &mut TestAppContext) -> Vec<String> {
    let yard = Yard::start();
    setup(&yard, 5, under, false);
    let (view, cx) = open_talk(&yard, (960., 640.), cx);
    focus_field(&view, 3, cx);
    let mut want = String::new();
    let mut bad = Vec::new();
    let mut trail = Vec::new();
    for step in 0..40i32 {
        let by = if step < 20 { step + 1 } else { 39 - step } as f32 * 7.;
        let size = match wide {
            true => gpui::size(px(960. - by), px(640. - by)),
            false => gpui::size(px(960.), px(640. - by)),
        };
        cx.simulate_resize(size);
        for frame in 0..4 {
            let at = field_now(&view, 3, cx);
            trail.push(format!("{step}.{frame} {:?}", at.map(|at| at.0)));
            if at.is_none() {
                bad.push(format!("not drawn at {step}.{frame} under {under}"));
            }
            if frame == 3 && !whole(at) {
                bad.push(format!("not whole at {step}.{frame} {at:?} under {under}"));
            }
            cx.simulate_keystrokes("x");
            let_go(cx, "x");
            want.push('x');
            if on_card(&view, 3, cx) != want {
                bad.push(format!("lost at {step}.{frame} under {under}"));
                return bad;
            }
            // Its own line only.
            if want.len() % 12 == 0 {
                cx.simulate_keystrokes("secondary-a backspace");
                want.clear();
            }
            next_frame(cx);
        }
    }
    if !bad.is_empty() {
        bad.push(trail.join(" "));
    }
    bad
}

#[gpui::test]
fn small_steps(cx: &mut TestAppContext) {
    let mut bad = Vec::new();
    for under in [0, 1, 2, 5] {
        bad.extend(steps(under, false, cx));
        bad.extend(steps(under, true, cx));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// No loop of frames with a card held.
#[gpui::test]
fn idle(cx: &mut TestAppContext) {
    let mut said = Vec::new();
    for (under, size) in [(0, (960., 640.)), (3, (960., 640.)), (3, (624., 418.)), (0, (624., 418.))] {
        let yard = Yard::start();
        setup(&yard, 5, under, false);
        let (view, cx) = open_talk(&yard, size, cx);
        focus_field(&view, 3, cx);
        cx.simulate_input("not this");
        cx.simulate_resize(gpui::size(px(size.0), px(size.1 + 40.)));
        settle(cx);
        cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
        settle(cx);
        arrives(&yard, 60, 5, &view, cx);
        settle(cx);
        let from = view.read_with(cx, |v, _| v.frame);
        for _ in 0..30 {
            next_frame(cx);
            cx.run_until_parked();
        }
        let to = view.read_with(cx, |v, _| v.frame);
        said.push((under, size, to - from));
    }
    assert!(said.iter().all(|s| s.2 <= 2), "{said:?}");
}

// ---- moves ----

fn picked(view: &Entity<Footplate>, bead: &str, cx: &mut VisualTestContext) -> Option<usize> {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().picked_move(bead))
}

fn seen_whole(view: &Entity<Footplate>, what: &str, cx: &mut VisualTestContext) -> bool {
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    let floor = match drawn(cx, "decide pinned") {
        true => bounds_of(cx, "decide pinned").top(),
        false => pane.bottom(),
    };
    let at: &'static str = Box::leak(what.to_string().into_boxed_str());
    drawn(cx, at) && {
        let at = bounds_of(cx, at);
        at.top() >= pane.top() - px(0.5) && at.bottom() <= floor + px(0.5)
    }
}

fn parked_in<'a>(
    yard: &Yard,
    bead: &'static str,
    page: bool,
    text: u8,
    size: (f32, f32),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_with_long_moves(yard);
    yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
    let mut full: Value =
        serde_json::from_str(&bead_parked(bead, "Release the autumn timetable")).unwrap();
    full["result"]["body"] = json!("The link was made in the spring. ".repeat(40).trim());
    yard.answer_for("Bead", "bead", bead, &full.to_string());
    let board: Value = serde_json::from_str(&parked_board_long()).unwrap();
    for row in board["result"].as_array().unwrap() {
        let id = row["bead"].as_str().unwrap();
        yard.answer_for("BeadMoves", "bead", id, &json!({ "result": row }).to_string());
    }
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    if page {
        view.update_in(cx, |v, window, cx| {
            v.select(Selected::Bead(bead.into()), window, cx)
        });
        wait(cx, "the moves", |cx| {
            drawn(cx, "bead page")
                && view.read_with(cx, |v, _| v.model.as_ref().unwrap().has_moves(bead))
        });
    } else {
        to_decisions(&view, cx);
        open_band(&view, cx, bead);
    }
    wait(cx, "the bead", |cx| has_bead(&view, cx, bead));
    cx.simulate_resize(gpui::size(px(size.0), px(size.1)));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    settle(cx);
    set_text(&view, text, cx);
    settle(cx);
    (view, cx)
}

fn moves(bead: &'static str, page: bool, text: u8, size: (f32, f32), cx: &mut TestAppContext) -> Vec<String> {
    let yard = Yard::start();
    let (view, cx) = parked_in(&yard, bead, page, text, size, cx);
    let of = format!("{bead} page {page} text {text} {size:?}");
    let mut out = Vec::new();
    let sel = |n: usize| match page {
        true => format!("waiting move {bead} {n}"),
        false => format!("decide move {bead} {n}"),
    };
    let scrolled = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.decision.offset().y);
    let to = |y: gpui::Pixels, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.decision.set_offset(gpui::point(px(0.), y));
            cx.notify();
        });
        settle(cx);
    };
    // Folded first: a number unfolds.
    if view.read_with(cx, |v, _| v.model.as_ref().unwrap().moves_folded(bead)) {
        cx.simulate_keystrokes("3");
        let_go(cx, "3");
        settle(cx);
        let folded = view.read_with(cx, |v, _| v.model.as_ref().unwrap().moves_folded(bead));
        let shows: Vec<usize> = (1..=8).filter(|n| seen_whole(&view, &sel(*n), cx)).collect();
        out.push(format!("  unfolded {of}: folded {folded} picked {:?} at {:?} whole {shows:?}", picked(&view, bead, cx), scrolled(cx)));
    }
    let end = view.read_with(cx, |v, _| v.decision.max_offset().y);
    let keys: &[&'static str] = match page {
        true => &["1", "2", "3", "4", "5", "6", "7", "8", "9", "down", "up", "down", "down"],
        false => &["1", "2", "3", "4", "5", "6", "7", "8", "9"],
    };
    for back in [0., 20., 60., 110., 170., 10_000.] {
        let from = (px(back) - end).min(px(0.));
        for key in keys {
            to(from, cx);
            let was_at = scrolled(cx);
            let before: Vec<usize> = (1..=8).filter(|n| seen_whole(&view, &sel(*n), cx)).collect();
            let was = picked(&view, bead, cx);
            let pinned_was = drawn(cx, "decide pinned");
            cx.simulate_keystrokes(key);
            let_go(cx, key);
            settle(cx);
            let now = picked(&view, bead, cx);
            let at = scrolled(cx);
            let pinned = drawn(cx, "decide pinned");
            let Some(n) = now else {
                if at != was_at {
                    out.push(format!("BAD {of} back {back} {key}: none picked, moved {was_at:?} {at:?}"));
                }
                continue;
            };
            let digit = key.parse::<usize>().ok();
            if digit.is_some_and(|d| d != n) {
                // Past the last: nothing may move.
                if at != was_at && before.contains(&n) {
                    out.push(format!("BAD {of} back {back} {key}: past the last, {n} stands, moved {was_at:?} {at:?}"));
                } else if at != was_at {
                    out.push(format!("  (past the last {of} back {back} {key}: {n} stands out of view, moved {was_at:?} {at:?})"));
                }
                continue;
            }
            let whole = seen_whole(&view, &sel(n), cx) || (pinned && drawn(cx, &format!("pinned {}", sel(n))));
            let was_whole = before.contains(&n) || (pinned_was && drawn(cx, &format!("pinned {}", sel(n))));
            if !whole {
                out.push(format!("BAD {of} back {back} {key}: picked {n} (was {was:?}) not whole in view, moved {was_at:?} {at:?} pinned {pinned} before {before:?} high {:?} pane {:?}", cx.debug_bounds(Box::leak(sel(n).into_boxed_str())), view.read_with(cx, |v, _| v.decision.bounds())));
            }
            if was_whole && at != was_at {
                out.push(format!("BAD {of} back {back} {key}: {n} was whole in view, moved {was_at:?} {at:?} pinned {pinned_was} {pinned}"));
            }
        }
    }
    // A refusal.
    let said = json!({"error": {"code": "error", "message": "the bead was moved meanwhile"}});
    yard.answer("MoveBead", &said.to_string());
    for back in [0., 60., 170., 10_000.] {
        view.update(cx, |v, _| v.refused.clear());
        cx.simulate_keystrokes("1");
        let_go(cx, "1");
        settle(cx);
        let end = view.read_with(cx, |v, _| v.decision.max_offset().y);
        to((px(back) - end).min(px(0.)), cx);
        cx.simulate_keystrokes("enter");
        let_go(cx, "enter");
        wait(cx, "the refusal", |cx| view.read_with(cx, |v, _| !v.refused.is_empty()));
        settle(cx);
        let says = format!("waiting refused {bead}");
        let pinned = drawn(cx, "decide pinned");
        let whole = seen_whole(&view, &says, cx) || (pinned && drawn(cx, &format!("pinned refused {bead} 0")));
        if !whole {
            out.push(format!("BAD {of} back {back}: refusal not in view pinned {pinned}"));
        }
        // With the refusal standing another pick.
        let at = scrolled(cx);
        for key in ["2", "3", "9"] {
            cx.simulate_keystrokes(key);
            let_go(cx, key);
            settle(cx);
            let now = scrolled(cx);
            if now != at {
                out.push(format!("  (refusal stands {of} back {back} {key}: moved {at:?} {now:?} whole move {} refusal {})",
                    seen_whole(&view, &sel(picked(&view, bead, cx).unwrap_or(1)), cx), seen_whole(&view, &says, cx)));
            }
        }
    }
    out
}

macro_rules! moves_at {
    ($($name:ident $bead:literal $page:literal $text:expr, $size:expr;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let out = moves($bead, $page, $text, $size, cx);
            assert!(!out.iter().any(|l| l.starts_with("BAD")), "\n{}", out.join("\n"));
        }
    )*};
}
moves_at! {
    moves_s_page_16_low "bead-s" true 16, (624., 418.);
    moves_s_page_max_low "bead-s" true settings::TEXT_MAX, (624., 418.);
    moves_s_page_16 "bead-s" true 16, (960., 640.);
    moves_s_page_max "bead-s" true settings::TEXT_MAX, (960., 640.);
    moves_m_page_16_low "bead-m" true 16, (624., 418.);
    moves_m_page_max_low "bead-m" true settings::TEXT_MAX, (624., 418.);
    moves_m_page_16 "bead-m" true 16, (960., 640.);
    moves_m_page_max "bead-m" true settings::TEXT_MAX, (960., 640.);
    moves_s_card_16_low "bead-s" false 16, (624., 418.);
    moves_s_card_max_low "bead-s" false settings::TEXT_MAX, (624., 418.);
    moves_s_card_16 "bead-s" false 16, (960., 640.);
    moves_s_card_max "bead-s" false settings::TEXT_MAX, (960., 640.);
    moves_m_card_16_low "bead-m" false 16, (624., 418.);
    moves_m_card_max_low "bead-m" false settings::TEXT_MAX, (624., 418.);
    moves_m_card_16 "bead-m" false 16, (960., 640.);
    moves_m_card_max "bead-m" false settings::TEXT_MAX, (960., 640.);
}

// ---- sends, seams ----

fn beside_build(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    cx.simulate_resize(gpui::size(px(1300.), px(700.)));
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), String::new());
        v.select(flow, window, cx);
        v.set_flow_view(crate::model::FlowView::Build, cx);
    });
    wait(cx, "the line", |cx| {
        drawn(cx, "build stage new") && view.read_with(cx, |v, _| v.mail_open())
    });
    view.update_in(cx, |v, window, cx| window.focus(&v.line.focus_handle(cx), cx));
    settle(cx);
}

/// A message sent from above the newest.
fn sends(build: bool, fails: bool, cx: &mut TestAppContext) {
    let yard = Yard::start();
    setup(&yard, 40, 6, false);
    yard.answer("Flows", &panel_flows());
    yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    let (view, cx) = open_talk(&yard, (960., 640.), cx);
    if build {
        beside_build(&view, cx);
    }
    for _ in 0..5 {
        scroll_up(&view, cx);
    }
    arrives(&yard, 90, 4, &view, cx);
    settle(cx);
    assert_eq!(stands(&view, cx), (false, 1));
    // Refused before it goes: nothing is typed.
    let at = view.read_with(cx, |v, _| {
        let top = v.mail.logical_scroll_top();
        (top.item_ix, top.offset_in_item)
    });
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    settle(cx);
    assert_eq!(stands(&view, cx), (false, 1), "an empty line moved it");
    let now = view.read_with(cx, |v, _| {
        let top = v.mail.logical_scroll_top();
        (top.item_ix, top.offset_in_item)
    });
    assert_eq!(at, now);
    yard.answer("Mail", if fails { r#"{"error": "no room"}"# } else { "{}" });
    cx.simulate_input("What of it?");
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    settle(cx);
    assert_eq!(stands(&view, cx), (true, 0), "sent");
    wait(cx, "the call", |_| !yard.asked("Mail").is_empty());
    settle(cx);
    let line = typed(&view, cx);
    assert_eq!(line, if fails { "What of it?" } else { "" });
    assert_eq!(stands(&view, cx), (true, 0), "answered");
    arrives(&yard, 91, 4, &view, cx);
    settle(cx);
    assert_eq!(stands(&view, cx), (true, 0), "mail after");
}
#[gpui::test]
fn send_talk(cx: &mut TestAppContext) {
    sends(false, false, cx);
}
#[gpui::test]
fn send_talk_fails(cx: &mut TestAppContext) {
    sends(false, true, cx);
}
#[gpui::test]
fn send_build(cx: &mut TestAppContext) {
    sends(true, false, cx);
}
#[gpui::test]
fn send_build_fails(cx: &mut TestAppContext) {
    sends(true, true, cx);
}

/// The settings over a card that has the keys, mail under them, and back.
#[gpui::test]
fn settings_over_a_card(cx: &mut TestAppContext) {
    let mut out = Vec::new();
    for words in ["", "not this"] {
        let yard = Yard::start();
        setup(&yard, 10, 0, false);
        let (view, cx) = open_talk(&yard, (960., 640.), cx);
        focus_field(&view, 3, cx);
        cx.simulate_input(words);
        settle(cx);
        view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
        settle(cx);
        for seq in 60..64 {
            arrives(&yard, seq, 9, &view, cx);
        }
        settle(cx);
        view.update_in(cx, |v, window, cx| v.toggle_settings(window, cx));
        settle(cx);
        let line = line_focused(&view, cx);
        let first = stands(&view, cx);
        arrives(&yard, 64, 9, &view, cx);
        settle(cx);
        out.push(format!("{words:?}: line has the keys {line} {first:?} then {:?} card {:?}", stands(&view, cx), on_card(&view, 3, cx)));
    }
    panic!("SAID {}", out.join("\n"));
}

/// Lost and found with long cards, letters typed after. With `twice` the yard
/// goes away again over the read of the conversation.
#[cfg(unix)]
fn found(ask3: usize, over: u64, under: u64, twice: bool, cx: &mut TestAppContext) -> String {
    let dir = tempfile::tempdir().unwrap();
    let start = |dies: bool| {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        setup(&yard, over, under, false);
        yard.answer("Bead", &bead_with(ask3, 1));
        if dies {
            yard.answer_nothing("Conversation");
        }
        yard
    };
    let yard = start(false);
    let (view, cx) = super::seams::watched(&dir, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    settle(cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not this");
    settle(cx);
    let was = field_now(&view, 3, cx);
    let mut yard = super::seams::lost_and_found(yard, || start(twice), &view, cx);
    settle(cx);
    if twice {
        yard = super::seams::lost_and_found(yard, || start(false), &view, cx);
    }
    wait(cx, "the talk again", |cx| !texts(&view, cx).is_empty());
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    settle(cx);
    let at = field_now(&view, 3, cx);
    for letter in ["space", "w", "e", "e", "k"] {
        cx.simulate_keystrokes(letter);
        let_go(cx, letter);
        frames(cx);
    }
    let after = field_now(&view, 3, cx);
    let (card, line) = (on_card(&view, 3, cx), typed(&view, cx));
    drop(yard);
    let ok = card == "not this week" && line.is_empty() && whole(after);
    format!("{} ask3 {ask3} over {over} under {under} twice {twice}: field {was:?} found {at:?} then {after:?} card {card:?} line {line:?} {}", if ok { "ok" } else { "BAD" }, say(&view, 3, cx))
}
#[cfg(unix)]
macro_rules! founds {
    ($($name:ident $a:literal $o:literal $u:literal $t:literal;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let said = found($a, $o, $u, $t, cx);
            assert!(said.starts_with("ok"), "SAID {said}");
        }
    )*};
}
#[cfg(unix)]
founds! {
    found_a 2 10 6 false;
    found_b 2 30 1 false;
    found_c 12 10 6 false;
    found_d 12 60 0 false;
    found_e 2 10 6 true;
    found_f 12 60 6 true;
    found_g 2 0 0 true;
    found_h 2 0 1 true;
}

// ---- small ones ----

/// A pick on a bead's page: where the page stood, where it stands, and whether
/// the picked move was and is whole in view.
fn page_pick(
    bead: &'static str,
    text: u8,
    size: (f32, f32),
    back: f32,
    key: &'static str,
    n: usize,
    cx: &mut TestAppContext,
) -> (gpui::Pixels, gpui::Pixels, bool, bool, String) {
    let yard = Yard::start();
    let (view, cx) = parked_in(&yard, bead, true, text, size, cx);
    if view.read_with(cx, |v, _| v.model.as_ref().unwrap().moves_folded(bead)) {
        cx.simulate_keystrokes("m");
        let_go(cx, "m");
        view.update(cx, |v, cx| v.expand_moves(bead.to_string(), cx));
        settle(cx);
    }
    let end = view.read_with(cx, |v, _| v.decision.max_offset().y);
    view.update(cx, |v, cx| {
        v.decision.set_offset(gpui::point(px(0.), px(back) - end));
        cx.notify();
    });
    settle(cx);
    let name = format!("waiting move {bead} {n}");
    let was = view.read_with(cx, |v, _| v.decision.offset().y);
    let (seen, at) = (seen_whole(&view, &name, cx), bounds_of(cx, Box::leak(name.clone().into_boxed_str())));
    cx.simulate_keystrokes(key);
    let_go(cx, key);
    settle(cx);
    let now = view.read_with(cx, |v, _| v.decision.offset().y);
    let after = bounds_of(cx, Box::leak(name.clone().into_boxed_str()));
    let pane = view.read_with(cx, |v, _| v.decision.bounds());
    let say = format!(
        "{bead} text {text} {size:?} back {back} key {key}: picked {:?}, page {was:?} to {now:?}, move {n} at {:?}..{:?} to {:?}..{:?}, pane {:?}..{:?}",
        picked(&view, bead, cx), at.top(), at.bottom(), after.top(), after.bottom(), pane.top(), pane.bottom()
    );
    (was, now, seen, seen_whole(&view, &name, cx), say)
}
#[gpui::test]
fn min_page_in_view_moves(cx: &mut TestAppContext) {
    let (was, now, seen, _, say) = page_pick("bead-s", 16, (960., 640.), 110., "1", 1, cx);
    assert!(seen, "{say}");
    assert_eq!(was, now, "MIN {say}");
}
#[gpui::test]
fn min_page_put_out_16(cx: &mut TestAppContext) {
    let (_, _, seen, sees, say) = page_pick("bead-m", 16, (624., 418.), 0., "8", 8, cx);
    assert!(seen, "{say}");
    assert!(sees, "MIN {say}");
}
#[gpui::test]
fn min_page_put_out_20(cx: &mut TestAppContext) {
    let (_, _, seen, sees, say) = page_pick("bead-m", 20, (624., 418.), 0., "8", 8, cx);
    assert!(seen, "{say}");
    assert!(sees, "MIN {say}");
}

/// Keys that come faster than frames, the window made lower before.
fn burst(by: f32, under: u64, ask3: usize, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    setup(&yard, 10, under, false);
    yard.answer("Bead", &bead_with(ask3, 1));
    let (view, cx) = open_talk(&yard, (960., 800.), cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not");
    settle(cx);
    let was = field_now(&view, 3, cx);
    cx.simulate_resize(gpui::size(px(960.), px(800. - by)));
    let mut trail = vec![say(&view, 3, cx)];
    for key in ["x", "y", "z"] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        trail.push(say(&view, 3, cx));
    }
    for _ in 0..6 {
        next_frame(cx);
        trail.push(say(&view, 3, cx));
    }
    let now = field_now(&view, 3, cx);
    let word = on_card(&view, 3, cx);
    let ok = whole(now) && word == "notxyz";
    format!("{} by {by} under {under} ask3 {ask3}: field {was:?} then {now:?} card {word:?}\n   {}", if ok { "ok" } else { "BAD" }, trail.join("\n   "))
}
macro_rules! bursts {
    ($($name:ident $by:literal $under:literal $a:literal;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let said = burst($by, $under, $a, cx);
            assert!(said.starts_with("ok"), "SAID {said}");
        }
    )*};
}
bursts! {
    burst_a 300. 0 2;
    burst_b 300. 3 2;
    burst_c 200. 6 2;
    burst_d 380. 6 2;
    burst_e 380. 0 12;
    burst_f 100. 6 2;
}

/// A decision or a page over a conversation, mail meanwhile, and back.
fn away_and_back(page: bool, up: bool, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    setup(&yard, 40, 6, false);
    let (view, cx) = open_talk(&yard, (960., 640.), cx);
    if up {
        for _ in 0..5 {
            scroll_up(&view, cx);
        }
        arrives(&yard, 80, 2, &view, cx);
        settle(cx);
    }
    let was = (stands(&view, cx), view.read_with(cx, |v, _| v.mail.logical_scroll_top().item_ix));
    let row = view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned()).unwrap();
    let to = match page {
        true => Selected::Bead("bead-a".into()),
        false => Selected::Decision(("bead-a".to_string(), 3).0),
    };
    view.update_in(cx, |v, window, cx| v.select(to, window, cx));
    settle(cx);
    let n = |view: &Entity<Footplate>, cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.model.as_ref().unwrap().mails_after(0));
    let had = n(&view, cx);
    for seq in 81..84 {
        mail_arrives(&yard, seq, 3);
    }
    wait(cx, "the mails", |cx| n(&view, cx) >= had + 3 || !view.read_with(cx, |v, _| v.mail_open()) && yard.events_sent() >= 3);
    settle(cx);
    view.update_in(cx, |v, window, cx| v.select(row, window, cx));
    settle(cx);
    wait(cx, "the mails", |cx| texts(&view, cx).last().is_some_and(|t| t.starts_with("83 ")));
    settle(cx);
    let now = (stands(&view, cx), view.read_with(cx, |v, _| v.mail.logical_scroll_top().item_ix));
    let ok = match up {
        true => now.0 == (false, 4) && now.1 == was.1,
        false => now.0 == (true, 0),
    };
    format!("{} page {page} up {up} was {was:?} now {now:?}", if ok { "ok" } else { "BAD" })
}
macro_rules! aways {
    ($($name:ident $page:literal $up:literal;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let said = away_and_back($page, $up, cx);
            assert!(said.starts_with("ok"), "SAID {said}");
        }
    )*};
}
aways! {
    away_page_up true true;
    away_page_down true false;
    away_card_up false true;
    away_card_down false false;
}

/// A card with words that is out of view holds nothing where the person read
/// on, down to the newest.
#[gpui::test]
fn out_of_view_follows(cx: &mut TestAppContext) {
    let yard = Yard::start();
    setup(&yard, 10, 12, false);
    let (view, cx) = open_talk(&yard, (960., 640.), cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not this");
    settle(cx);
    view.update(cx, |v, cx| {
        v.scroll_to_newest();
        cx.notify();
    });
    settle(cx);
    let at = field_now(&view, 3, cx);
    let mut said = vec![format!("{:?} {at:?}", stands(&view, cx))];
    for seq in 60..64 {
        arrives(&yard, seq, 9, &view, cx);
        settle(cx);
        said.push(format!("mail {:?}", stands(&view, cx)));
    }
    for high in [500., 700., 418., 640.] {
        cx.simulate_resize(gpui::size(px(960.), px(high)));
        settle(cx);
        said.push(format!("high {high} {:?}", stands(&view, cx)));
    }
    yard.answer("Bead", &bead_with(6, 1));
    let reads = yard.asked("Bead").len();
    noted(&yard, 90, "bead-a");
    wait(cx, "read", |_| yard.asked("Bead").len() > reads);
    settle(cx);
    said.push(format!("bead {:?}", stands(&view, cx)));
    let bad = said.iter().any(|s| !s.contains("(true, 0)"));
    assert!(!bad, "SAID {said:?}");
}

/// The card that is typed on is dealt with elsewhere.
fn dealt(under: u64, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    setup(&yard, 10, under, false);
    let (view, cx) = open_talk(&yard, (960., 640.), cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not this");
    settle(cx);
    let mut done = queued(3);
    done["state"] = json!("answered");
    done["answer"] = json!({"by": "sam", "option": 1, "text": "Ship it", "at": "2026-10-08T09:50:00Z"});
    let both = json!({"result": {"open": [], "decided": [done]}});
    yard.answer("UserAsks", &both.to_string());
    yard.answer("UserOpenAsks", r#"{"result": {"open": []}}"#);
    let mut more: Value = serde_json::from_str(&bead_with(2, 1)).unwrap();
    more["result"]["asks"][0]["state"] = json!("answered");
    yard.answer("Bead", &more.to_string());
    let reads = yard.asked("Bead").len();
    noted(&yard, 60, "bead-a");
    wait(cx, "read", |_| yard.asked("Bead").len() > reads);
    settle(cx);
    let first = (on_card(&view, 3, cx), stands(&view, cx));
    for key in ["x", "y"] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        settle(cx);
    }
    let kept = view.read_with(cx, |v, _| format!("{:?} notice {:?}", v.ask_words, v.model.as_ref().unwrap().notice.text));
    let line = typed(&view, cx);
    format!("under {under}: {first:?} then card {:?} line {line:?} kept {kept}", on_card(&view, 3, cx))
}
#[gpui::test]
fn dealt_elsewhere(cx: &mut TestAppContext) {
    let said = [dealt(6, cx), dealt(0, cx)];
    panic!("SAID {}", said.join("\n"));
}

/// Text made bigger or smaller by keys that come faster than frames, then two
/// letters.
fn zoomed(key: &str, times: usize, ask3: usize, under: u64, size: (f32, f32), cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    setup(&yard, 10, under, false);
    yard.answer("Bead", &bead_with(ask3, 1));
    let (view, cx) = open_talk(&yard, size, cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not");
    settle(cx);
    let was = field_now(&view, 3, cx);
    let mut trail = vec![say(&view, 3, cx)];
    for _ in 0..times {
        cx.simulate_keystrokes(key);
        let_go(cx, "+");
    }
    trail.push(say(&view, 3, cx));
    for _ in 0..8 {
        next_frame(cx);
        cx.run_until_parked();
        trail.push(say(&view, 3, cx));
    }
    let now = field_now(&view, 3, cx);
    let text = view.read_with(cx, |v, _| v.settings.text);
    for key in ["x", "y"] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        frames(cx);
    }
    let word = on_card(&view, 3, cx);
    let last = field_now(&view, 3, cx);
    let ok = whole(now) && word == "notxy";
    format!("{} {key} x{times} text {text} ask3 {ask3} under {under} {size:?}: field {was:?} then {now:?} card {word:?} after {last:?}\n   {}", if ok { "ok" } else { "BAD" }, trail.join("\n   "))
}
macro_rules! zooms {
    ($($name:ident $key:literal $times:literal $a:literal $under:literal $size:expr;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let said = zoomed($key, $times, $a, $under, $size, cx);
            assert!(said.starts_with("ok"), "SAID {said}");
        }
    )*};
}
zooms! {
    zoom_a "secondary-+" 1 2 20 (960., 640.);
    zoom_b "secondary-+" 2 2 20 (960., 640.);
    zoom_c "secondary-+" 3 2 20 (960., 640.);
    zoom_d "secondary-+" 1 14 20 (960., 640.);
    zoom_e "secondary-+" 2 14 20 (960., 640.);
    zoom_f "secondary-+" 3 14 20 (960., 640.);
    zoom_g "secondary-+" 4 14 20 (700., 440.);
    zoom_h "secondary-+" 4 5 20 (700., 440.);
    zoom_i "secondary--" 2 14 20 (700., 440.);
    zoom_j "secondary--" 3 14 20 (960., 640.);
}

/// The window made narrower, a frame, and letters that come faster than the
/// next one.
fn narrowed(from: f32, to: f32, high: f32, ask3: usize, letters: usize, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    setup(&yard, 10, 20, false);
    yard.answer("Bead", &bead_with(ask3, 1));
    let (view, cx) = open_talk(&yard, (from, high), cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not");
    settle(cx);
    let was = field_now(&view, 3, cx);
    cx.simulate_resize(gpui::size(px(to), px(high)));
    let mut want = "not".to_string();
    let mut trail = vec![say(&view, 3, cx)];
    for key in ["x", "y", "z", "u", "v", "w"].into_iter().take(letters) {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        want.push_str(key);
    }
    trail.push(say(&view, 3, cx));
    for _ in 0..4 {
        next_frame(cx);
        cx.run_until_parked();
        trail.push(say(&view, 3, cx));
    }
    let now = field_now(&view, 3, cx);
    for key in ["1", "2", "3"] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        frames(cx);
        want.push_str(key);
    }
    let word = on_card(&view, 3, cx);
    let ok = whole(now) && word == want;
    format!("{} from {from} to {to} high {high} ask3 {ask3} letters {letters}: field {was:?} then {now:?} card {word:?} want {want:?}\n   {}", if ok { "ok" } else { "BAD" }, trail.join("\n   "))
}
macro_rules! narrows {
    ($($name:ident $from:literal $to:literal $high:literal $a:literal $n:literal;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let said = narrowed($from, $to, $high, $a, $n, cx);
            assert!(said.starts_with("ok"), "SAID {said}");
        }
    )*};
}
narrows! {
    narrow_a 1200. 700. 500. 14 1;
    narrow_b 1200. 700. 500. 14 2;
    narrow_c 1200. 700. 500. 14 3;
    narrow_d 1200. 700. 440. 24 1;
    narrow_e 1200. 700. 440. 24 2;
    narrow_f 1200. 700. 440. 24 3;
    narrow_g 1200. 640. 440. 6 2;
    narrow_h 1000. 640. 440. 6 3;
}
zooms! {
    zoom_k "secondary-+" 2 28 20 (700., 440.);
    zoom_l "secondary-+" 2 40 20 (700., 440.);
    zoom_m "secondary-+" 3 14 20 (700., 440.);
    zoom_n "secondary-+" 1 60 20 (700., 440.);
}

/// What stands over the conversation while a card is typed on: mail, its bead
/// longer, the window lower; then Esc, and letters.
fn under_a(what: &'static str, wide: f32, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    setup(&yard, 10, 3, false);
    if what == "usage" {
        yard.answer("Settings", r#"{"result": {"operator": "jo", "shell_cards": "false"}}"#);
        yard.answer("Providers", &steps_answer(json!({})));
        yard.answer(
            "ProviderStatus",
            &status_answer(
                json!([claude_limits(46)]),
                status_kinds(),
                json!([{"group": "builders", "kind": "claude"}]),
                json!([]),
            ),
        );
    }
    let (view, cx) = open_talk(&yard, (wide, 700.), cx);
    view.update(cx, |v, cx| {
        v.means.apple = false;
        cx.notify();
    });
    settle(cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not");
    settle(cx);
    match what {
        "usage" => view.update(cx, |v, cx| {
            v.usage_open = true;
            cx.notify();
        }),
        "menu" => cx.dispatch_action(OpenAppMenu),
        "keys" => cx.dispatch_action(Shortcuts),
        "about" => cx.dispatch_action(OpenAbout),
        "feedback" => cx.dispatch_action(SendFeedback),
        "adding" => cx.dispatch_action(NewYard),
        "switcher" => cx.dispatch_action(SwitchYards),
        "go to" => cx.dispatch_action(GoTo),
        "settings" => cx.dispatch_action(OpenSettings),
        "yard" => cx.dispatch_action(OpenYard),
        "image" => view.update_in(cx, |v, window, cx| {
            v.open_image("0".repeat(64), 100, "fence.png".into(), window, cx)
        }),
        _ => unreachable!(),
    }
    settle(cx);
    let stood = view.read_with(cx, |v, _| v.layer_over().is_some());
    for seq in 60..63 {
        arrives(&yard, seq, 9, &view, cx);
        settle(cx);
    }
    yard.answer("Bead", &bead_with(7, 3));
    let reads = yard.asked("Bead").len();
    noted(&yard, 70, "bead-a");
    wait(cx, "read", |_| yard.asked("Bead").len() > reads);
    settle(cx);
    cx.simulate_resize(gpui::size(px(wide), px(480.)));
    settle(cx);
    cx.simulate_keystrokes("escape");
    let_go(cx, "escape");
    settle(cx);
    if matches!(what, "settings" | "yard") && !view.read_with(cx, |v, _| v.mail_open()) {
        cx.simulate_keystrokes("escape");
        let_go(cx, "escape");
        settle(cx);
    }
    let at = field_now(&view, 3, cx);
    let has = view.update_in(cx, |v, window, cx| v.inline_focused_at(window, cx).is_some());
    for key in ["x", "y"] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        frames(cx);
    }
    let word = on_card(&view, 3, cx);
    let line = typed(&view, cx);
    let after = field_now(&view, 3, cx);
    let ok = word == "notxy" && whole(at) && whole(after);
    format!("{} {what} stood {stood} wide {wide}: keys back {has} field {at:?} then {after:?} card {word:?} line {line:?} {}", if ok { "ok" } else { "BAD" }, say(&view, 3, cx))
}
macro_rules! unders {
    ($($name:ident $what:literal;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let said = under_a($what, 960., cx);
            assert!(said.starts_with("ok"), "SAID {said}");
        }
    )*};
}
unders! {
    under_usage "usage"; under_menu "menu"; under_keys "keys"; under_about "about";
    under_feedback "feedback"; under_adding "adding"; under_switcher "switcher";
    under_go_to "go to"; under_settings "settings"; under_yard "yard"; under_image "image";
}

/// Many seeds with no text size in it, each step one frame.
macro_rules! many {
    ($($name:ident $from:literal $build:literal;)*) => {$(
        #[gpui::test]
        fn $name(cx: &mut TestAppContext) {
            let mut bad = Vec::new();
            for seed in $from..$from + 12 {
                bad.extend(fuzz_fast(seed, $build, cx));
            }
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        }
    )*};
}
many! {
    many_a 1000 false; many_b 1100 false; many_c 1200 false; many_d 1300 false;
    many_e 1400 false; many_f 1500 false; many_g 1600 false; many_h 1700 false;
    many_i 1800 true; many_j 1900 true; many_k 2000 true; many_l 2100 true;
}

/// Each step is followed by one frame as gpui makes them: its callbacks, and
/// then what they changed is drawn. No step waits for the window to stand.
fn fuzz_fast(seed: u64, build: bool, cx: &mut TestAppContext) -> Vec<String> {
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let yard = Yard::start();
    let (over, under) = (rng.next(40), rng.next(8));
    setup(&yard, over, under, false);
    if build {
        yard.answer("Flows", &panel_flows());
        yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    }
    let (view, cx) = open_talk(&yard, (1300., 700.), cx);
    if build {
        beside_build(&view, cx);
    }
    focus_field(&view, 3, cx);
    let mut log = vec![format!("seed {seed} over {over} under {under} build {build}")];
    let mut words = String::new();
    let mut seq = over + under + 30;
    let mut sent = seq;
    for step in 0..60 {
        match rng.next(9) {
            0..=2 => {
                let key = LETTERS[rng.next(LETTERS.len() as u64) as usize];
                log.push(key.to_string());
                cx.simulate_keystrokes(key);
                next_frame(cx);
                let_go(cx, key);
                words.push_str(key);
            }
            3 | 4 => {
                seq += 1;
                let n = rng.next(12) as usize + 1;
                log.push(format!("mail {n}"));
                mail_arrives(&yard, seq, n);
                sent = seq;
                std::thread::sleep(std::time::Duration::from_millis(rng.next(4)));
            }
            5 => {
                let (a, b) = (rng.next(8) as usize, rng.next(8) as usize);
                log.push(format!("bead {a} {b}"));
                yard.answer("Bead", &bead_with(a, b));
                seq += 1;
                noted(&yard, seq, "bead-a");
                std::thread::sleep(std::time::Duration::from_millis(rng.next(6)));
            }
            6 | 7 => {
                let high = 418. + rng.next(400) as f32;
                let w = match build {
                    true => 1250. + rng.next(400) as f32,
                    false => 624. + rng.next(700) as f32,
                };
                log.push(format!("size {w} {high}"));
                cx.simulate_resize(gpui::size(px(w), px(high)));
            }
            _ => {
                let more = view.update(cx, |v, cx| {
                    let effects = v.model.as_mut().unwrap().older();
                    let more = !effects.is_empty();
                    v.run(effects, cx);
                    more
                });
                log.push(format!("older {more}"));
            }
        }
        next_frame(cx);
        let got = on_card(&view, 3, cx);
        if got != words || !typed(&view, cx).is_empty() {
            return vec![format!("LOST step {step} card {got:?} want {words:?} line {:?} {log:?}", typed(&view, cx))];
        }
    }
    let head = format!("{sent} ");
    let _ = head;
    settle(cx);
    cx.simulate_keystrokes("q");
    let_go(cx, "q");
    words.push('q');
    settle(cx);
    let at = field_now(&view, 3, cx);
    let got = on_card(&view, 3, cx);
    let gone = !view.read_with(cx, |v, _| v.mail_open());
    if !gone && (got != words || !at.is_some_and(|(t, b, f, e)| b > f + 8. && t < e - 8.)) {
        return vec![format!("END {got:?} want {words:?} {at:?} {log:?}")];
    }
    Vec::new()
}

/// Sent while the yard reconnects: nothing goes and nothing scrolls.
#[cfg(unix)]
#[gpui::test]
fn send_while_away(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start_at(&dir.path().join("yard.sock"));
    setup(&yard, 40, 6, false);
    let (view, cx) = super::seams::watched(&dir, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    settle(cx);
    for _ in 0..5 {
        scroll_up(&view, cx);
    }
    arrives(&yard, 90, 4, &view, cx);
    settle(cx);
    view.update_in(cx, |v, window, cx| window.focus(&v.line.focus_handle(cx), cx));
    cx.simulate_input("What of it?");
    settle(cx);
    let top = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| {
        let top = v.mail.logical_scroll_top();
        (top.item_ix, top.offset_in_item, v.new_below)
    });
    yard.stop();
    wait(cx, "that the yard reconnects", |cx| view.read_with(cx, |v, _| v.reconnecting()));
    settle(cx);
    let was = top(cx);
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    settle(cx);
    assert_eq!(was, top(cx), "moved");
    assert_eq!(typed(&view, cx), "What of it?");
}

/// The rest of a sentence and its Enter, as the ask is dealt with elsewhere.
fn dealt_then_enter(wait_first: bool, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    setup(&yard, 10, 6, false);
    let (view, cx) = open_talk(&yard, (960., 640.), cx);
    let clock = super::decide_cards::hold_cards(&view, cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not this");
    settle(cx);
    let mut done = queued(3);
    done["state"] = json!("answered");
    done["answer"] = json!({"by": "sam", "option": 1, "text": "Ship it", "at": "2026-10-08T09:50:00Z"});
    let both = json!({"result": {"open": [], "decided": [done]}});
    yard.answer("UserAsks", &both.to_string());
    yard.answer("UserOpenAsks", r#"{"result": {"open": []}}"#);
    yard.answer("Mail", "{}");
    let mut more: Value = serde_json::from_str(&bead_with(2, 1)).unwrap();
    more["result"]["asks"][0]["state"] = json!("answered");
    yard.answer("Bead", &more.to_string());
    let reads = yard.asked("Bead").len();
    noted(&yard, 60, "bead-a");
    wait(cx, "read", |_| yard.asked("Bead").len() > reads);
    settle(cx);
    if wait_first {
        super::decide_cards::later(&clock, 5000);
    }
    cx.simulate_input(" week");
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    settle(cx);
    format!("waited {wait_first}: line {:?} card {:?} mails {:?} notes {:?} answers {:?}", typed(&view, cx), on_card(&view, 3, cx), yard.asked("Mail"), yard.asked("AddNote"), yard.asked("Answer"))
}
#[gpui::test]
fn dealt_enter(cx: &mut TestAppContext) {
    let said = [dealt_then_enter(false, cx), dealt_then_enter(true, cx)];
    panic!("SAID {}", said.join("\n"));
}

/// A refusal stands on a bead's page, and another move is picked that is out
/// of view.
#[gpui::test]
fn refused_then_pick(cx: &mut TestAppContext) {
    let mut out = Vec::new();
    let yard = Yard::start();
    let (view, cx) = parked_in(&yard, "bead-s", true, 20, (624., 418.), cx);
    yard.answer("MoveBead", r#"{"error": {"code": "error", "message": "the bead was moved meanwhile"}}"#);
    cx.simulate_keystrokes("1");
    let_go(cx, "1");
    settle(cx);
    cx.simulate_keystrokes("enter");
    let_go(cx, "enter");
    wait(cx, "the refusal", |cx| view.read_with(cx, |v, _| !v.refused.is_empty()));
    settle(cx);
    out.push(format!("refusal whole {} at {:?}", seen_whole(&view, "waiting refused bead-s", cx), view.read_with(cx, |v, _| v.decision.offset().y)));
    for (key, n) in [("1", 1), ("2", 2), ("3", 3), ("4", 4), ("5", 5), ("6", 6)] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        settle(cx);
        let name = format!("waiting move bead-s {n}");
        out.push(format!("{key}: picked {:?} whole {} refusal whole {} refused {} at {:?}", picked(&view, "bead-s", cx), seen_whole(&view, &name, cx), seen_whole(&view, "waiting refused bead-s", cx), view.read_with(cx, |v, _| v.refused.len()), view.read_with(cx, |v, _| v.decision.offset().y)));
    }
    panic!("SAID {}", out.join("\n   "));
}

/// The window tiled by keys: another size, and the keys' release before the
/// next frame. gpui draws a window that is to be drawn as a key event comes.
fn tiled(from: (f32, f32), to: (f32, f32), ask3: usize, under: u64, build: bool, cx: &mut TestAppContext) -> String {
    let yard = Yard::start();
    setup(&yard, 10, under, false);
    yard.answer("Bead", &bead_with(ask3, 1));
    if build {
        yard.answer("Flows", &panel_flows());
        yard.answer("Line", &panel_line(&numbered("the check", 12)).to_string());
    }
    let (view, cx) = open_talk(&yard, from, cx);
    if build {
        beside_build(&view, cx);
        cx.simulate_resize(gpui::size(px(from.0), px(from.1)));
        settle(cx);
    }
    focus_field(&view, 3, cx);
    cx.simulate_input("not");
    settle(cx);
    let was = field_now(&view, 3, cx);
    let mut trail = Vec::new();
    cx.simulate_resize(gpui::size(px(to.0), px(to.1)));
    trail.push(say(&view, 3, cx));
    next_frame(cx);
    trail.push(say(&view, 3, cx));
    for _ in 0..4 {
        cx.update(|window, _| window.refresh());
        trail.push(say(&view, 3, cx));
        next_frame(cx);
        trail.push(say(&view, 3, cx));
    }
    let now = field_now(&view, 3, cx);
    for key in ["1", "2", "3"] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        frames(cx);
    }
    let word = on_card(&view, 3, cx);
    let ok = now.is_some_and(|(t, b, f, e)| t >= f && b <= e) && word == "not123";
    format!("{} {from:?} to {to:?} ask3 {ask3} under {under} build {build}: field {was:?} then {now:?} card {word:?}\n   {}", if ok { "ok" } else { "BAD" }, trail.join("\n   "))
}
#[gpui::test]
fn tiles(cx: &mut TestAppContext) {
    let mut out = Vec::new();
    for ask3 in [2, 5, 9, 14] {
        for under in [1, 20] {
            for (from, to, build) in [
                ((1200., 800.), (640., 800.), false),
                ((1200., 800.), (640., 440.), false),
                ((640., 800.), (1200., 800.), false),
                ((1300., 800.), (1300., 440.), false),
                ((1600., 900.), (1300., 480.), true),
                ((1300., 480.), (1600., 900.), true),
                ((1600., 900.), (1600., 450.), true),
            ] {
                out.push(tiled(from, to, ask3, under, build, cx));
            }
        }
    }
    let bad: Vec<_> = out.iter().filter(|s| s.starts_with("BAD")).cloned().collect();
    assert!(bad.is_empty(), "{} of {}\n{}", bad.len(), out.len(), bad.join("\n"));
}

/// The yard lost and found while Go to… stands over the card, then Esc and
/// letters.
#[cfg(unix)]
#[gpui::test]
fn found_under_go_to(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let yard = Yard::start_at(&dir.path().join("yard.sock"));
        setup(&yard, 10, 6, false);
        yard.answer("Bead", &bead_with(9, 1));
        yard
    };
    let yard = start();
    let (view, cx) = super::seams::watched(&dir, cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    settle(cx);
    focus_field(&view, 3, cx);
    cx.simulate_input("not");
    settle(cx);
    cx.dispatch_action(GoTo);
    settle(cx);
    let _yard = super::seams::lost_and_found(yard, start, &view, cx);
    wait(cx, "the talk again", |cx| !texts(&view, cx).is_empty());
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    settle(cx);
    cx.simulate_keystrokes("escape");
    let_go(cx, "escape");
    settle(cx);
    let at = field_now(&view, 3, cx);
    for key in ["x", "y"] {
        cx.simulate_keystrokes(key);
        let_go(cx, key);
        frames(cx);
    }
    let (word, line) = (on_card(&view, 3, cx), typed(&view, cx));
    assert!(word == "notxy" && whole(field_now(&view, 3, cx)), "SAID {at:?} {word:?} {line:?} {}", say(&view, 3, cx));
}
