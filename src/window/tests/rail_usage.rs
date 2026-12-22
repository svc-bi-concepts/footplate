//! Window tests of the providers' dials at the rail's foot.

use super::colours::fills;
use super::*;

/// The control, its fill and the panel it floats.
const DIALS: &str = "rail usage";

/// A provider's answer with one window, used to `percent`.
fn limits(provider: &str, percent: u32) -> Value {
    json!({"source": "aiquokka", "provider": provider, "login": "ambient",
        "at": in_minutes(-5), "plan": "Max", "unknown": "",
        "windows": [{"label": "5h", "used_percent": percent, "target_percent": 90,
                     "resets_at": in_minutes(120)}]})
}

/// jo's yard, which tells how far each of `used` is used.
fn a_yard_that_tells(yard: &Yard, used: &[(&str, u32)]) {
    a_yard_of_jo(yard);
    yard.answer("Providers", &steps_answer(json!({})));
    let told: Vec<Value> = used
        .iter()
        .map(|(word, used)| limits(word, *used))
        .collect();
    yard.answer(
        "ProviderStatus",
        &status_answer(json!(told), json!([]), json!([]), json!([])),
    );
}

const THREE: &[(&str, u32)] = &[("claude", 45), ("codex", 25), ("kimi", 78)];

/// The dials stand in every place, between the Yard and the settings, at one
/// spot, and take the room of none of the tiles.
#[gpui::test]
fn the_dials_stand_in_every_view_at_one_place(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the dials", |cx| drawn(cx, "rail usage meter 2"));
    let at = bounds_of(cx, DIALS);
    assert_eq!(at.top(), bounds_of(cx, "agents tile").bottom());
    assert_eq!(at.bottom(), bounds_of(cx, "settings").top());
    assert!(!drawn(cx, "rail usage more"));

    for tile in [
        "rail decisions",
        "rail timetable",
        "pages tile",
        "agents tile",
        "settings",
        "rail chat",
    ] {
        click_on(cx, tile);
        assert_eq!(bounds_of(cx, DIALS), at, "after {tile}");
        assert!(drawn(cx, "rail usage meter 2"), "after {tile}");
    }
    assert!(!view.read_with(cx, |v, _| v.sheet_open()));
}

/// A press floats the panel at the rail's right, whole in the narrowest
/// window; the control, Esc and a press outside each shut it, and leave what
/// it stood over; its link opens Providers.
#[gpui::test]
fn the_dials_float_the_usage_beside_the_rail(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    for (wide, high) in [(1280., 860.), (WINDOW_MIN, WINDOW_MIN_H)] {
        cx.simulate_resize(gpui::size(px(wide), px(high)));
        wait(cx, "the dials", |cx| drawn(cx, DIALS));
        click_on(cx, DIALS);
        wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
        let (panel, rail) = (bounds_of(cx, "usage panel"), bounds_of(cx, "rail"));
        assert!(panel.left() >= rail.right(), "{panel:?}");
        assert!(panel.top() >= px(8.) && panel.bottom() <= px(high - 8.));
        assert!(panel.right() <= px(wide), "{panel:?}");
        assert!(drawn(cx, "usage provider 2") && drawn(cx, "usage window 0 0 reset"));
        click_on(cx, DIALS);
        assert!(!drawn(cx, "usage panel"), "its own press shuts it");
    }

    // Esc shuts the panel and not the settings under it.
    click_on(cx, "settings");
    click_on(cx, DIALS);
    wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "usage panel"));
    assert!(view.read_with(cx, |v, _| v.settings_open));

    // A press outside it does what it does, and the panel is gone.
    click_on(cx, DIALS);
    wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
    click_on(cx, "rail chat");
    assert!(!drawn(cx, "usage panel"));
    assert!(!view.read_with(cx, |v, _| v.settings_open));

    click_on(cx, DIALS);
    wait(cx, "the link", |cx| drawn(cx, "usage providers"));
    click_on(cx, "usage providers");
    assert!(drawn(cx, "agents content") && !drawn(cx, "usage panel"));
    view.read_with(cx, |v, _| {
        assert_eq!((v.usage_open, v.agents_entry), (None, YardEntry::Providers))
    });
}

/// In Lines the head's chip and the rail's dials each float the panel from
/// themselves, and never two at once.
#[gpui::test]
fn the_panel_hangs_from_the_dials_that_were_pressed(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    yard.answer("Flows", &panel_flows());
    yard.answer_for(
        "Line",
        "depot",
        "yardr",
        &panel_line(&numbered("the check", 12)).to_string(),
    );
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    wait(cx, "both", |cx| drawn(cx, "usage chip") && drawn(cx, DIALS));
    let from = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.usage_open);
    click_on(cx, "usage chip");
    wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
    let head = bounds_of(cx, "usage panel");
    assert_eq!(from(cx), Some(usage::UsageFrom::Head));
    click_on(cx, DIALS);
    assert_eq!(from(cx), Some(usage::UsageFrom::Rail));
    assert!(bounds_of(cx, "usage panel").left() < head.left());
    click_on(cx, "usage chip");
    assert_eq!(from(cx), Some(usage::UsageFrom::Head));
    click_on(cx, "usage chip");
    assert_eq!(from(cx), None);
}

/// In a low window every tile of the foot is whole and one dial stands, the
/// one used furthest, over the count of the rest.
#[gpui::test]
fn a_low_window_keeps_the_dial_used_furthest(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let (_, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    wait(cx, "the dial", |cx| drawn(cx, "rail usage more"));
    assert!(!drawn(cx, "rail usage meter 1"));
    let said = ui::key_tip_given("rail usage meter 0").unwrap();
    assert!(said.contains("5h 78%"), "{said}");
    assert!(bounds_of(cx, "settings").bottom() <= px(WINDOW_MIN_H));
    // Nothing of the four views has given way to it.
    assert!(bounds_of(cx, "pages tile").bottom() <= bounds_of(cx, "agents tile").top());
}

/// A yard that goes away leaves what it last told, dimmed, and says of when
/// it is.
#[gpui::test]
fn a_yard_that_is_away_keeps_its_last_dials(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the dials", |cx| drawn(cx, "rail usage meter 0"));
    let tip = |cx: &mut VisualTestContext| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        ui::key_tip_given("rail usage meter 0").unwrap()
    };
    let live = tip(cx);
    assert!(
        live.contains("5h 45%") && live.contains("Max, resets ") && !live.contains("as of"),
        "{live}"
    );
    let at = bounds_of(cx, DIALS);
    yard.stop();
    wait(cx, "that the yard is away", |cx| {
        view.read_with(cx, |v, _| v.reconnecting())
    });
    assert_eq!(bounds_of(cx, DIALS), at);
    let away = tip(cx);
    assert!(away.contains("as of 5m ago"), "{away}");
    // The rest is in the panel, which it still opens.
    click_on(cx, DIALS);
    wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
    let palette = palette(cx);
    assert_eq!(fills(cx, "rail usage fill"), [palette.open.into()]);
}

/// Nothing stands there where the yard tells no percent, and where the
/// window is not the operator's.
#[gpui::test]
fn a_yard_that_tells_no_limits_has_no_dials(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, &[]);
    let mut unread = limits("claude", 0);
    unread["windows"] = json!([]);
    unread["unknown"] = json!("exit status 1");
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([unread]), json!([]), json!([]), json!([])),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the status", |cx| status_of(&view, cx).is_some());
    assert!(!drawn(cx, DIALS));
    assert_eq!(
        bounds_of(cx, "agents tile").bottom(),
        bounds_of(cx, "settings").top()
    );
}

/// The dials are the open yard's: another yard's never stand for it, and
/// they are back with their yard.
// Unix: the second yard is one of this machine's, by its socket.
#[cfg(unix)]
#[gpui::test]
fn the_dials_are_the_open_yard_s_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let near = Yard::start();
    a_yard_that_tells(&near, THREE);
    let second = Yard::start();
    a_second_yard_of_jo(&second);
    let far = Yard::start_tcp();
    a_far_yard_of_jo(&far);
    let file = three_yards(dir.path(), &second, &far);
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "the dials", |cx| drawn(cx, DIALS));
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the second home's yard", |cx| {
        texts(&view, cx) == ["From the second home."]
    });
    assert!(!drawn(cx, DIALS));
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "the first yard's again", |cx| drawn(cx, DIALS));
}
