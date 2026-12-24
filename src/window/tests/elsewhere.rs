//! Tests of what stands in another yard: the asks that wait there, and the
//! beads this yard sent there.

use super::*;

use crate::setup::BeadOut;
use crate::window::elsewhere::{Stand, heard_words, stop_time, waits_words, way};

fn named(yards: &[(&str, usize)]) -> Option<String> {
    let yards: Vec<_> = (yards.iter())
        .map(|(yard, count)| (yard.to_string(), *count))
        .collect();
    waits_words(&yards)
}

/// The yards that wait are named in the order they are gone to, and past the
/// third they are a number.
#[test]
fn the_yards_that_wait_are_named_and_past_three_counted() {
    assert_eq!(named(&[]), None);
    let words = |yards: &[(&str, usize)]| named(yards).unwrap();
    assert_eq!(words(&[("web", 1)]), "1 waits in web.");
    assert_eq!(
        words(&[("web", 2), ("shop", 1)]),
        "2 wait in web, 1 in shop."
    );
    let five = [("a", 1), ("b", 2), ("c", 3), ("d", 4), ("e", 5)];
    assert_eq!(words(&five[..3]), "1 waits in a, 2 in b, 3 in c.");
    assert_eq!(
        words(&five[..4]),
        "1 waits in a, 2 in b, 3 in c, and more in 1 other yard."
    );
    assert_eq!(
        words(&five),
        "1 waits in a, 2 in b, 3 in c, and more in 2 other yards."
    );
}

fn stay(peer: Value) -> Option<BeadOut> {
    BeadOut::of(&json!({"id": "yd-7", "peer": peer})).unwrap()
}

/// Of what yardr says of a bead's stays the one that lasts is read, a sending
/// on of a bead that came among them. One that ended, that never left or that
/// came to stay is none.
#[test]
fn only_a_stay_that_lasts_is_read() {
    let out = json!({"peer": "shop", "direction": "out", "bead": "sh-2",
        "at": "2026-10-08T08:00:00Z", "there_stage": "review", "there_held": true,
        "said_at": "2026-10-08T09:00:00Z", "wake": 3});
    let read = stay(out.clone()).unwrap();
    assert_eq!((read.peer.as_str(), read.bead.as_str()), ("shop", "sh-2"));
    assert_eq!(read.there_stage, "review");
    assert!(read.there_held);

    let with = |key: &str, value: Value| {
        let mut out = out.clone();
        out[key] = value;
        stay(out)
    };
    assert_eq!(with("returned_at", json!("2026-10-08T09:30:00Z")), None);
    assert_eq!(with("unsent", json!(true)), None);
    assert_eq!(with("direction", json!("in")), None);
    let came = json!({"peer": "web", "direction": "in", "bead": "we-1", "onward": out});
    assert_eq!(stay(came).unwrap().peer, "shop");
    assert_eq!(BeadOut::of(&json!({"id": "yd-7"})).unwrap(), None);
    assert_eq!(stay(Value::Null), None);
    assert!(BeadOut::of(&json!({"peer": "shop"})).is_err());
}

/// The way of an away bead ends back here, and says the stage it is in there
/// only once that yard has.
#[test]
fn the_way_of_an_away_bead_goes_as_far_as_it_is_known() {
    use Stand::{Ahead, Here, Past};
    let of = |delivered: Option<&str>, stage: &str, said: Option<&str>| {
        stay(
            json!({"peer": "shop", "direction": "out", "at": "a", "delivered_at": delivered,
            "there_stage": stage, "said_at": said}),
        )
        .unwrap()
    };
    let stops = |out: &BeadOut| -> Vec<(String, String, Stand)> {
        (way(out).into_iter())
            .map(|(name, at, stand)| (name, at.to_string(), stand))
            .collect()
    };
    let stop = |name: &str, at: &str, stand| (name.to_string(), at.to_string(), stand);
    assert_eq!(
        stops(&of(None, "", None)),
        [
            stop("Sent", "a", Here),
            stop("Taken", "", Ahead),
            stop("Back Here", "", Ahead)
        ]
    );
    assert_eq!(
        stops(&of(Some("b"), "", None)),
        [
            stop("Sent", "a", Past),
            stop("Taken", "b", Here),
            stop("Back Here", "", Ahead)
        ]
    );
    assert_eq!(
        stops(&of(Some("b"), "review", Some("c"))),
        [
            stop("Sent", "a", Past),
            stop("Taken", "b", Past),
            stop("Review", "c", Here),
            stop("Back Here", "", Ahead)
        ]
    );
}

/// When a yard was last heard from is said as an age, and when a stop was
/// reached as the time of today or else the day.
#[test]
fn an_away_bead_s_times_are_short() {
    let now = chrono::Local::now();
    // A time of the same day, whatever the clock says as this runs.
    let noon = now
        .date_naive()
        .and_hms_opt(12, 0, 0)
        .unwrap()
        .and_local_timezone(chrono::Local)
        .unwrap();
    let ago = |minutes: i64| (noon - chrono::Duration::minutes(minutes)).to_rfc3339();
    assert_eq!(heard_words(None, &noon), "Not heard from yet");
    assert_eq!(heard_words(Some(&ago(0)), &noon), "Heard just now");
    assert_eq!(heard_words(Some(&ago(2)), &noon), "Heard 2m ago");
    assert_eq!(stop_time(&ago(75), &noon), "10:45");
    let before = noon - chrono::Duration::days(3);
    assert_eq!(
        stop_time(&before.to_rfc3339(), &noon),
        before.format("%-d %b").to_string()
    );
    assert_eq!(stop_time("", &noon), "");
}

/// A bead is away while the yard's peer runner works it.
#[test]
fn a_bead_the_peer_runner_works_is_away() {
    let of = |worker: &str, working: bool| FlowBead {
        worker: worker.into(),
        working,
        ..FlowBead::default()
    };
    assert!(of("peer", true).is_away());
    assert!(!of("peer", false).is_away());
    assert!(!of("herdr peer", true).is_away());
    assert!(!of("peerless", true).is_away());
    assert!(!of("", false).is_away());
}

/// The one ask that waits in a yard.
fn one_ask(bead: &str) -> String {
    json!({"result": {"open": [{"ask": 41, "to": "jo", "asker": "yardmaster",
        "since": "2026-10-08T09:00:00Z", "question": "Go ahead?", "context": [],
        "options": [{"key": "a", "label": "Yes"}, {"key": "b", "label": "No"}],
        "state": "open", "bead": bead, "bead_title": "A thing"}], "decided": []}})
    .to_string()
}

const NONE_WAITS: &str = r#"{"result": {"open": [], "decided": []}}"#;

/// The window on this machine's yard, with a second yard here and a far one,
/// each with an ask that waits where `asks` says so.
fn on_three<'a>(
    dir: &std::path::Path,
    (near, second, far): (&Yard, &Yard, &Yard),
    asks: (bool, bool, bool),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(near);
    a_second_yard_of_jo(second);
    a_far_yard_of_jo(far);
    for (yard, asks, bead) in [
        (near, asks.0, "yd-1"),
        (second, asks.1, "sh-1"),
        (far, asks.2, "fa-1"),
    ] {
        let asked = one_ask(bead);
        yard.answer("UserAsks", if asks { &asked } else { NONE_WAITS });
    }
    let file = three_yards(dir, second, far);
    let (view, cx) = opened_at(env_on(near, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the yards that answer", |cx| {
        let waits = |yard: &str, asks: bool, cx: &mut VisualTestContext| {
            state_of(&view, cx, yard).contains("decision") == asks
        };
        texts(&view, cx) == ["Shall I land it?"]
            && state_of(&view, cx, "second home").contains("2 mail")
            && state_of(&view, cx, "far").contains("1 mail")
            && waits("second home", asks.1, cx)
            && waits("far", asks.2, cx)
    });
    (view, cx)
}

fn next_now(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Vec<(String, usize)> {
    view.read_with(cx, |v, _| v.waits_elsewhere())
}

/// With nothing left in Decide the pane says where something waits and leads
/// there, by its button and by its key, one yard after the other and round to
/// the first. Each opens on what waits in it.
#[gpui::test]
fn decide_leads_on_to_the_next_yard_that_waits(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, cx) = on_three(dir.path(), (&near, &second, &far), (false, true, true), cx);
    to_decisions(&view, cx);
    wait(cx, "the way on", |cx| drawn(cx, "decide elsewhere"));
    assert_eq!(
        next_now(&view, cx),
        [("second home".to_string(), 1), ("far".to_string(), 1)]
    );
    assert!(!drawn(cx, "decide clear"));

    click_on(cx, "decide next yard");
    assert_eq!(open_yard(&view, cx), "second home");
    assert_eq!(rail_mode(&view, cx), Mode::Decisions);
    wait(cx, "its card", |cx| drawn(cx, "decide row sh-1 41"));
    assert!(!drawn(cx, "decide elsewhere"), "its own card is open");
    assert_eq!(next_now(&view, cx), [("far".to_string(), 1)]);

    // The key goes on from a yard where something still waits, and from
    // wherever the window is.
    cx.simulate_keystrokes("secondary-[");
    cx.simulate_keystrokes("secondary-j");
    assert_eq!(open_yard(&view, cx), "far");
    assert_eq!(rail_mode(&view, cx), Mode::Decisions);
    wait(cx, "its card", |cx| drawn(cx, "decide row fa-1 41"));
    cx.simulate_keystrokes("secondary-j");
    assert_eq!(open_yard(&view, cx), "second home", "round to the first");
}

/// Where no other yard waits the pane says that nothing does, and the key does
/// nothing.
#[gpui::test]
fn decide_says_nothing_waits_where_no_yard_does(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, cx) = on_three(
        dir.path(),
        (&near, &second, &far),
        (false, false, false),
        cx,
    );
    to_decisions(&view, cx);
    cx.run_until_parked();
    assert_eq!(next_now(&view, cx), []);
    assert!(!drawn(cx, "decide elsewhere") && !drawn(cx, "decide next yard"));
    cx.simulate_keystrokes("secondary-j");
    assert_eq!(open_yard(&view, cx), "this machine");
}

/// A bead of this machine's yard that its group `to-second` sent on.
fn sent(stage: &str) -> String {
    json!({"result": {"travelling": 2, "depots": [{"name": "yardr", "flows": [
        {"name": "default", "type": "", "stages": [
            {"stage": stage, "group": "to-second", "human": false, "lamp": "none", "beads": [
                {"bead": "yd-7", "title": "Sent away", "working": true, "worker": "peer",
                 "group": "to-second", "expected": "", "remark": "", "tone": "none"},
                {"bead": "yd-8", "title": "At home", "working": true,
                 "worker": "herdr yd-8-new", "group": "builders", "expected": "",
                 "remark": "", "tone": "none"}]}]}]}]}})
    .to_string()
}

fn groups() -> String {
    json!({"result": [
        {"name": "builders", "runner": "herdr", "limit": 3, "config": {"kind": "claude"}},
        {"name": "to-second", "runner": "peer", "limit": 5, "config": {"peer": "second home"}}]})
    .to_string()
}

/// What `yardr bead show` says of `yd-7`, which `stage` of the second home has.
#[cfg(unix)]
fn shown(stage: &str) -> Value {
    json!({"id": "yd-7", "title": "Sent away", "peer": {"peer": "second home",
        "direction": "out", "bead": "sh-2", "at": "2026-10-08T08:00:00Z",
        "delivered_at": "2026-10-08T08:01:00Z", "heard_at": "2026-10-08T09:00:00Z",
        "there_stage": stage, "said_at": "2026-10-08T08:30:00Z"}})
}

/// The window on the flow of this machine's yard that `yd-7` was sent from.
fn on_sent<'a>(
    dir: &std::path::Path,
    (near, second, far): (&Yard, &Yard, &Yard),
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(near);
    near.answer("Flows", &sent("build"));
    near.answer("Groups", &groups());
    for bead in ["yd-7", "yd-8"] {
        let read = json!({"result": {"id": bead, "title": "Sent away", "stage": "build"}});
        near.answer_for("Bead", "bead", bead, &read.to_string());
    }
    a_second_yard_of_jo(second);
    second.answer(
        "Flows",
        r#"{"result": {"travelling": 1, "depots": [{"name": "shop", "flows": [
            {"name": "default", "type": "", "stages": [
                {"stage": "review", "beads": [{"bead": "sh-2", "title": "Sent away"}]}]}]}]}}"#,
    );
    a_far_yard_of_jo(far);
    let file = three_yards(dir, second, far);
    let (view, cx) = opened_at(env_on(near, &file), &file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the yards that answer", |cx| {
        texts(&view, cx) == ["Shall I land it?"]
            && state_of(&view, cx, "second home") == "2 mail"
            && groups_of(&view, cx).is_some()
    });
    to_timetable(&view, cx);
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), String::new());
        v.select(flow, window, cx);
    });
    wait(cx, "the flow", |cx| drawn(cx, "flow strip default"));
    (view, cx)
}

/// A bead another yard has says where it is in the sidebar, with no word of a
/// session that works it here; where yardr of this machine cannot be asked
/// that is all of it.
#[gpui::test]
fn a_bead_at_another_yard_says_which(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, cx) = on_sent(dir.path(), (&near, &second, &far), cx);
    click_on(cx, "flow row yd-7");
    wait(cx, "where it is", |cx| drawn(cx, "bead away yd-7"));
    assert_eq!(measured_text("bead away at yd-7").0, "At second home");
    assert!(!drawn(cx, "bead away stop 0 yd-7"));
    assert!(!drawn(cx, "bead open there yd-7"));
    let watched = |view: &Entity<Footplate>, cx: &mut VisualTestContext, bead: &str| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().screen_for_bead(bead).is_some()
        })
    };
    assert!(
        !watched(&view, cx, "yd-7"),
        "no session of this yard has it"
    );
    assert!(watched(&view, cx, "yd-8"));
    // Its key goes nowhere, and a bead that is here has no such line.
    cx.simulate_keystrokes("alt-t");
    assert_eq!(open_yard(&view, cx), "this machine");
    click_on(cx, "flow row yd-8");
    wait(cx, "the other bead", |cx| !drawn(cx, "bead away yd-7"));
    assert!(!drawn(cx, "bead away yd-8"));
}

/// The yardr of this machine says how far an away bead is: the sidebar and the
/// bead's own page have its way and lead there. It is read again as the yard
/// tells of another, and a read that failed says so and leaves what was known.
#[cfg(unix)]
#[gpui::test]
fn an_away_bead_s_way_is_read_and_leads_there(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, cx) = on_sent(dir.path(), (&near, &second, &far), cx);
    let program = standin::make(&dir.path().join("fetched"));
    standin::answers(&program, "bead-show", 0, &shown(""));
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    let reads = |program: &std::path::Path| {
        (standin::calls(program).iter())
            .filter(|call| call.starts_with("[bead] [show]") && call.ends_with("[yd-7]"))
            .count()
    };
    click_on(cx, "flow row yd-7");
    wait(cx, "its way", |cx| drawn(cx, "bead away stop 2 yd-7"));
    assert!(
        !drawn(cx, "bead away stop 3 yd-7"),
        "no stage was said there"
    );
    assert_eq!(reads(&program), 1);
    cx.run_until_parked();
    assert_eq!(reads(&program), 1, "it is read once");

    // Shut and opened again within the minute it is read anew, and once more
    // as that minute is over.
    for (bead, there) in [("yd-8", false), ("yd-7", true)] {
        click_on(cx, &format!("flow row {bead}"));
        wait(cx, "the bead", |cx| {
            drawn(cx, "bead away stop 2 yd-7") == there
        });
    }
    assert_eq!(reads(&program), 2);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(61));
    wait(cx, "the next minute's read", |_| reads(&program) >= 3);
    cx.run_until_parked();
    assert_eq!(reads(&program), 3, "one timer is left of the two");

    // The other yard says where it stands.
    standin::answers(&program, "bead-show", 0, &shown("review"));
    near.emit(
        r#"{"seq": 21, "kind": "peer_bead_event", "actor": "second home", "at": "2026-10-08T09:30:00Z", "data": {"peer": "second home"}}"#,
    );
    wait(cx, "the stage there", |cx| {
        drawn(cx, "bead away stop 3 yd-7")
    });
    assert_eq!(reads(&program), 4);

    standin::answers(&program, "bead-show", 1, &json!({"error": "no answer"}));
    near.emit(
        r#"{"seq": 22, "kind": "peer_bead_event", "actor": "second home", "at": "2026-10-08T09:31:00Z", "data": {"peer": "second home"}}"#,
    );
    wait(cx, "the failure", |cx| drawn(cx, "bead away fault yd-7"));
    assert!(drawn(cx, "bead away stop 3 yd-7"), "what was read stays");
    standin::answers(&program, "bead-show", 0, &shown("review"));
    near.emit(
        r#"{"seq": 23, "kind": "peer_bead_event", "actor": "second home", "at": "2026-10-08T09:32:00Z", "data": {"peer": "second home"}}"#,
    );
    wait(cx, "the next read", |cx| !drawn(cx, "bead away fault yd-7"));

    click_on(cx, "bead open there yd-7");
    assert_eq!(open_yard(&view, cx), "second home");
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("sh-2".into())));

    // The bead's own page has it too, and its key.
    cx.simulate_keystrokes("secondary-1");
    assert_eq!(open_yard(&view, cx), "this machine");
    view.update_in(cx, |v, window, cx| {
        v.select(Selected::Bead("yd-7".into()), window, cx);
        window.focus(&v.focus, cx);
    });
    wait(cx, "the way on its page", |cx| {
        drawn(cx, "bead open there yd-7")
    });
    cx.simulate_keystrokes("alt-t");
    assert_eq!(open_yard(&view, cx), "second home");
    assert_eq!(open_row(&view, cx), Some(Selected::Bead("sh-2".into())));
}

/// A bead that is at a yard this window has not in its list has its way and no
/// button, and neither has one the other yard has not named yet.
#[cfg(unix)]
#[gpui::test]
fn an_away_bead_leads_only_where_the_window_can_go(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let dir = tempfile::tempdir().unwrap();
    let (near, second, far) = (Yard::start(), Yard::start(), Yard::start_tcp());
    let (view, cx) = on_sent(dir.path(), (&near, &second, &far), cx);
    let program = standin::make(&dir.path().join("fetched"));
    let mut unnamed = shown("");
    unnamed["peer"]["bead"] = json!("");
    unnamed["peer"]["delivered_at"] = Value::Null;
    standin::answers(&program, "bead-show", 0, &unnamed);
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    click_on(cx, "flow row yd-7");
    wait(cx, "its way", |cx| drawn(cx, "bead away stop 0 yd-7"));
    assert!(!drawn(cx, "bead open there yd-7"));

    let mut strange = shown("review");
    strange["peer"]["peer"] = json!("nowhere");
    standin::answers(&program, "bead-show", 0, &strange);
    near.emit(
        r#"{"seq": 21, "kind": "peer_bead_event", "actor": "second home", "at": "2026-10-08T09:30:00Z", "data": {"peer": "nowhere"}}"#,
    );
    wait(cx, "the stage there", |cx| {
        drawn(cx, "bead away stop 3 yd-7")
    });
    assert!(!drawn(cx, "bead open there yd-7"));
}
