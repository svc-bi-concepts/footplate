//! Window tests of the providers' rings at the rail's foot.

use super::colours::fills;
use super::*;

/// The control, its fill and the panel it floats.
const RINGS: &str = "rail usage";

/// A provider's answer with one window, used to `percent`.
fn limits(provider: &str, percent: u32) -> Value {
    json!({"source": "aiquokka", "provider": provider, "login": "ambient",
        "at": in_minutes(-5), "plan": "Max", "unknown": "",
        "windows": [{"label": "5h", "used_percent": percent, "target_percent": 90,
                     "resets_at": in_minutes(120)}]})
}

/// A failed read as the yard words it, whose end alone is said in view.
const REFUSED: &str = "source aiquokka: limits command aiquokka claude --json: exit status 1; its stderr ended: 429 Too Many Requests";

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
/// One more than there are rings.
const FOUR: &[(&str, u32)] = &[("claude", 45), ("codex", 25), ("kimi", 78), ("grok", 3)];

/// The rings stand in every place, between the Yard and the settings, at one
/// spot, and take the room of none of the tiles.
#[gpui::test]
fn the_rings_stand_in_every_view_at_one_place(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    wait(cx, "the rings", |cx| drawn(cx, "rail usage ring 2"));
    let at = bounds_of(cx, RINGS);
    assert_eq!(at.top(), bounds_of(cx, "agents tile").bottom());
    assert_eq!(at.bottom(), bounds_of(cx, "settings").top());
    // One inside another, round one middle.
    let rings: Vec<_> = (0..3)
        .map(|n| bounds_of(cx, &format!("rail usage ring {n}")))
        .collect();
    assert_eq!(rings[0], bounds_of(cx, "rail usage rings"));
    for pair in rings.windows(2) {
        assert_eq!(pair[0].center(), pair[1].center());
        assert!(pair[1].size.width < pair[0].size.width);
    }

    for tile in [
        "home",
        "rail decisions",
        "rail timetable",
        "pages tile",
        "agents tile",
        "settings",
        "rail chat",
    ] {
        click_on(cx, tile);
        assert_eq!(bounds_of(cx, RINGS), at, "after {tile}");
        assert!(drawn(cx, "rail usage ring 2"), "after {tile}");
    }
    assert!(!view.read_with(cx, |v, _| v.sheet_open()));
}

/// A press floats the panel at the rail's right, whole in the narrowest
/// window; the control, Esc and a press outside each shut it, and leave what
/// it stood over; its link opens Providers.
#[gpui::test]
fn the_rings_float_the_usage_beside_the_rail(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    for (wide, high) in [(1280., 860.), (WINDOW_MIN, WINDOW_MIN_H)] {
        cx.simulate_resize(gpui::size(px(wide), px(high)));
        wait(cx, "the rings", |cx| drawn(cx, RINGS));
        click_on(cx, RINGS);
        wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
        let (panel, rail) = (bounds_of(cx, "usage panel"), bounds_of(cx, "rail"));
        assert!(panel.left() >= rail.right(), "{panel:?}");
        assert!(panel.top() >= px(8.) && panel.bottom() <= px(high - 8.));
        assert!(panel.right() <= px(wide), "{panel:?}");
        assert!(drawn(cx, "usage provider 2") && drawn(cx, "usage window 0 0 reset"));
        click_on(cx, RINGS);
        assert!(!drawn(cx, "usage panel"), "its own press shuts it");
    }

    // Esc shuts the panel and not the settings under it.
    click_on(cx, "settings");
    click_on(cx, RINGS);
    wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "usage panel"));
    assert!(view.read_with(cx, |v, _| v.settings_open));

    // A press outside it does what it does, and the panel is gone.
    click_on(cx, RINGS);
    wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
    click_on(cx, "rail chat");
    assert!(!drawn(cx, "usage panel"));
    assert!(!view.read_with(cx, |v, _| v.settings_open));

    click_on(cx, RINGS);
    wait(cx, "the link", |cx| drawn(cx, "usage providers"));
    click_on(cx, "usage providers");
    assert!(drawn(cx, "agents content") && !drawn(cx, "usage panel"));
    view.read_with(cx, |v, _| {
        assert_eq!(
            (v.usage_open, v.agents_entry),
            (false, YardEntry::Providers)
        )
    });
}

/// In a window at its floor every tile of the foot is whole and every ring
/// stands, and what is under the pointer says whose each of them is.
#[gpui::test]
fn a_low_window_keeps_every_ring(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, FOUR);
    let (_, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    wait(cx, "the rings", |cx| drawn(cx, "rail usage ring 2"));
    assert!(!drawn(cx, "rail usage ring 3"));
    let said = ui::key_tip_given(RINGS).unwrap();
    // From the outermost in; the one used least has no ring and is counted.
    let at = |words: &str| said.find(words).unwrap_or_else(|| panic!("{said}"));
    assert!(at("Outer: ") < at("5h 45%") && at("5h 45%") < at("Middle: "));
    assert!(at("Middle: ") < at("5h 25%") && at("5h 25%") < at("Inner: "));
    assert!(at("Inner: ") < at("5h 78%"));
    assert!(
        !said.contains("5h 3%") && said.ends_with("And 1 more"),
        "{said}"
    );
    assert!(bounds_of(cx, "settings").bottom() <= px(WINDOW_MIN_H));
    // As high as each tile beside them, which is lower here.
    let tile = bounds_of(cx, "agents tile").size;
    assert_eq!(bounds_of(cx, RINGS).size, tile);
    assert_eq!(tile.height, px(metrics::RAIL_TILE_LOW));
    // No tile has given way to them, nor has to be scrolled to.
    assert!(bounds_of(cx, "home").top() >= px(metrics::PANE_HEAD));
    assert!(bounds_of(cx, "pages tile").bottom() <= bounds_of(cx, "agents tile").top());
}

/// The bars in the panel are quiet, whether their provider has a ring or not,
/// and a window that is used up is in the warning's colour.
#[gpui::test]
fn the_bars_are_quiet_until_one_is_used_up(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(
        &yard,
        &[("claude", 45), ("codex", 100), ("kimi", 78), ("grok", 3)],
    );
    let (_, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    click_on(cx, RINGS);
    wait(cx, "the panel", |cx| drawn(cx, "usage window 3 0 bar"));
    let palette = palette(cx);
    for (row, color) in [
        (0, palette.faint),
        (1, palette.warn),
        (2, palette.faint),
        (3, palette.faint),
    ] {
        let at = bounds_of(cx, &format!("usage window {row} 0 filled"));
        let drawn = cx.update(|window, _| {
            let at = at.scale(window.scale_factor());
            let near = |a: gpui::ScaledPixels, b: gpui::ScaledPixels| (a.0 - b.0).abs() <= 1.;
            let quads = window.painted_quads().into_iter();
            quads
                .filter(|quad| {
                    near(quad.bounds.left(), at.left())
                        && near(quad.bounds.top(), at.top())
                        && near(quad.bounds.right(), at.right())
                        && near(quad.bounds.bottom(), at.bottom())
                })
                .map(|quad| quad.background)
                .collect::<Vec<_>>()
        });
        // One that is used up lies over the whole of its track.
        assert_eq!(drawn.last(), Some(&color.into()), "{row}");
    }
}

/// A yard that goes away leaves what it last told, dimmed, and says of when
/// it is.
#[gpui::test]
fn a_yard_that_is_away_keeps_its_last_rings(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the rings", |cx| drawn(cx, "rail usage ring 0"));
    let tip = |cx: &mut VisualTestContext| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        ui::key_tip_given(RINGS).unwrap()
    };
    let live = tip(cx);
    assert!(
        live.contains("5h 45%, resets ") && !live.contains("changed"),
        "{live}"
    );
    let at = bounds_of(cx, RINGS);
    yard.stop();
    wait(cx, "that the yard is away", |cx| {
        view.read_with(cx, |v, _| v.reconnecting())
    });
    assert_eq!(bounds_of(cx, RINGS), at);
    let away = tip(cx);
    assert!(away.contains("changed 5m ago"), "{away}");
    // The rest is in the panel, which it still opens.
    click_on(cx, RINGS);
    wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
    let palette = palette(cx);
    assert_eq!(fills(cx, "rail usage fill"), [palette.open.into()]);
}

/// Nothing stands there where the yard tells no percent, and where the
/// window is not the operator's.
#[gpui::test]
fn a_yard_that_tells_no_limits_has_no_rings(cx: &mut TestAppContext) {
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
    assert!(!drawn(cx, RINGS));
    assert_eq!(
        bounds_of(cx, "agents tile").bottom(),
        bounds_of(cx, "settings").top()
    );
}

/// The rings are the open yard's: another yard's never stand for it, and
/// they are back with their yard.
// Unix: the second yard is one of this machine's, by its socket.
#[cfg(unix)]
#[gpui::test]
fn the_rings_are_the_open_yard_s_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let near = Yard::start();
    a_yard_that_tells(&near, THREE);
    let second = Yard::start();
    a_second_yard_of_jo(&second);
    let far = Yard::start_tcp();
    a_far_yard_of_jo(&far);
    let file = three_yards(dir.path(), &second, &far);
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    cx.simulate_keystrokes("secondary-2");
    wait(cx, "the second home's yard", |cx| {
        texts(&view, cx) == ["From the second home."]
    });
    assert!(!drawn(cx, RINGS));
    cx.simulate_keystrokes("secondary-1");
    wait(cx, "the first yard's again", |cx| drawn(cx, RINGS));
}

/// The panel stands over the page beside the Pages' list, where the system's
/// web view would cover it: the page gives way while the panel is open, and
/// is back when it is shut.
#[gpui::test]
fn a_page_gives_way_to_the_usage_panel(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let page = fetch::sha256(PAGE_HTML);
    let (file, image) = ("12".repeat(32), fetch::sha256(&png()));
    yard.blob(&page, PAGE_HTML);
    yard.blob(&image, &png());
    yard.answer("Pages", &page_rows());
    yard.answer_for(
        "Bead",
        "bead",
        "pg-new",
        &page_bead(&page, &image, &file, &[]),
    );
    let (web, seen) = proved_web();
    let (_, cx) = pages_drawn_by(&yard, web, cx);
    wait(cx, "the page and the rings", |cx| {
        drawn(cx, "page web") && drawn(cx, RINGS)
    });
    assert!(!seen.hidden.get());
    click_on(cx, RINGS);
    wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
    assert!(bounds_of(cx, "usage panel").right() > bounds_of(cx, "page web").left());
    assert!(seen.hidden.get(), "the page is not over the panel");
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "usage panel") && drawn(cx, "page web"));
    assert!(!seen.hidden.get());
    assert_eq!(seen.dropped.get(), 0);
}

/// At the largest text the panel is as much wider as its words are, and
/// whole in the narrowest window.
#[gpui::test]
fn the_panel_grows_with_the_text(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, THREE);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    let wide = |cx: &mut VisualTestContext| {
        click_on(cx, RINGS);
        wait(cx, "the panel", |cx| drawn(cx, "usage panel"));
        let panel = bounds_of(cx, "usage panel");
        assert!(panel.right() <= px(WINDOW_MIN) && panel.top() >= px(0.));
        assert!(panel.bottom() <= px(WINDOW_MIN_H), "{panel:?}");
        click_on(cx, RINGS);
        f32::from(panel.size.width)
    };
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    let usual = wide(cx);
    view.update(cx, |v, cx| {
        v.settings.text = 20;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(wide(cx) > usual * 1.4);
}

/// What a card's lines say, as they are drawn.
fn cards(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Vec<usage::UsageOf> {
    view.read_with(cx, |v, _| {
        let m = v.model.as_ref().unwrap();
        let now = chrono::Local::now();
        usage::usage_rows(
            m.provider_status().unwrap(),
            m.providers(),
            &m.step_cards(),
            &now,
        )
    })
}

/// The store's numbers are the ones the panel opens on, and the provider's
/// own take their place: it is asked as the panel opens, and not again while
/// what it said is new.
#[gpui::test]
fn the_panel_shows_what_the_providers_say_now(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, &[("claude", 47)]);
    let now = chrono::Utc::now().to_rfc3339();
    yard.answer(
        "Limits",
        &json!({"result": {"limits": [{"provider": "claude", "limits": {
            "source": "aiquokka", "asked_at": now, "plan": "Max",
            "windows": [{"label": "5h", "used_percent": 61, "target_percent": 44,
                         "resets_at": in_minutes(120)}]}}]}})
        .to_string(),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    // Not while the window is behind another.
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    assert!(yard.asked("Limits").is_empty());
    cx.update(|window, _| window.activate_window());
    wait(cx, "the provider's own", |cx| {
        cards(&view, cx)
            .first()
            .is_some_and(|row| row.windows[0].percent == Some(61))
    });
    assert_eq!(yard.asked("Limits"), [json!({})]);
    click_on(cx, RINGS);
    wait(cx, "the panel", |cx| drawn(cx, "usage login 0"));
    assert_eq!(yard.asked("Limits").len(), 1);
    assert_eq!(cards(&view, cx)[0].age, "as of now");
}

/// A login whose newer read failed keeps its numbers, and says so with why, in
/// the panel and on the page, beside another login of the provider that was
/// read. The next read that answers takes their place, also where it says less.
#[gpui::test]
fn a_kept_number_says_so_until_a_newer_one_is_read(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, &[("claude", 47)]);
    let own = |used: u32| {
        let mut own = limits("claude", used);
        own["login"] = json!("env:4f1c");
        own
    };
    let yesterday = |mut told: Value| {
        told["at"] = json!(in_minutes(-60 * 24));
        told
    };
    yard.answer(
        "ProviderStatus",
        &status_answer(
            json!([yesterday(limits("claude", 47)), yesterday(own(12))]),
            json!([{"kind": "claude", "source": "aiquokka", "provider": "claude",
                    "unknown": ""}]),
            json!([]),
            json!([]),
        ),
    );
    yard.answer(
        "Groups",
        &json!({"result": [{"name": "reviewers", "runner": "herdr", "limit": 1,
            "config": {"kind": "claude", "env_file": "/y/own.env"}}]})
        .to_string(),
    );
    let said = |minutes: i64, used: u32| {
        json!({"source": "aiquokka", "asked_at": in_minutes(minutes), "plan": "Max",
               "windows": [{"label": "5h", "used_percent": used}]})
    };
    let whole = |claude: Value| {
        let mut entry = json!({"provider": "claude"});
        entry
            .as_object_mut()
            .unwrap()
            .extend(claude.as_object().unwrap().clone());
        json!({"result": {"limits": [entry]}}).to_string()
    };
    yard.answer("Limits", &whole(json!({"limits": said(-180, 53)})));
    yard.answer_for(
        "Limits",
        "group",
        "reviewers",
        &json!({"result": {"limits": [{"group": "reviewers", "limits": said(0, 18)}]}}).to_string(),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    cx.update(|window, _| window.activate_window());
    let shows = |cx: &mut VisualTestContext, used: u32, kept: bool| {
        wait(cx, "the yard's login", |cx| {
            let rows = cards(&view, cx);
            rows.len() == 2
                && (rows[0].windows[0].percent, rows[0].kept) == (Some(used), kept)
                && (rows[1].windows[0].percent, rows[1].kept) == (Some(18), false)
        })
    };
    let again = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| v.ask_limits_again(cx));
        cx.run_until_parked();
    };
    shows(cx, 53, false);

    yard.answer("Limits", &whole(json!({"limits_unknown": REFUSED})));
    again(cx);
    shows(cx, 53, true);
    click_on(cx, RINGS);
    wait(cx, "the panel", |cx| drawn(cx, "usage unread 0"));
    assert_eq!(
        measured_text("usage unread 0 words").0,
        "Kept, newer read failed: 429 Too Many Requests"
    );
    // The yard's words stand whole under the pointer.
    assert_eq!(
        ui::key_tip_given("usage unread 0").as_deref(),
        Some(REFUSED)
    );
    assert!(drawn(cx, "usage age 0") && !drawn(cx, "usage unread 1"));
    assert_eq!(cards(&view, cx)[0].age, "as of 3h ago");
    let tip = ui::key_tip_given(RINGS).unwrap();
    assert!(tip.contains("5h 53%, kept, as of 3h ago"), "{tip}");

    // On the page each login has its own block, its name first.
    click_on(cx, "usage providers");
    wait(cx, "the page", |cx| drawn(cx, "providers age claude 0"));
    let words = |of: &str| measured_text(&format!("providers {of} words")).0;
    assert_eq!(words("login claude 0"), "The yard's login · Max");
    assert_eq!(
        words("login claude 1"),
        "A group's own login (reviewers) · Max"
    );
    assert_eq!(
        words("age claude 0"),
        "Kept, as of 3h ago, newer read failed: 429 Too Many Requests"
    );
    assert_eq!(
        ui::key_tip_given("providers age claude 0").as_deref(),
        Some(REFUSED)
    );
    assert!(!drawn(cx, "providers age claude 1") && !drawn(cx, "providers unknown claude 0"));
    let order = [
        "login claude 0",
        "window claude 0 0",
        "age claude 0",
        "login claude 1",
        "window claude 1 0",
    ]
    .map(|of| bounds_of(cx, &format!("providers {of}")));
    for pair in order.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top(), "{order:?}");
    }

    yard.answer("Limits", &whole(json!({"limits": said(0, 1)})));
    again(cx);
    shows(cx, 1, false);
    wait(cx, "no word of its age", |cx| {
        !drawn(cx, "providers age claude 0")
    });
}

/// A login that never answered stands beside one whose numbers were kept: it
/// says that it was not read and why, and has neither a number nor an age of
/// the other's.
#[gpui::test]
fn a_login_that_never_answered_stands_beside_a_kept_one(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, &[("claude", 53)]);
    let mut never = limits("claude", 0);
    never["login"] = json!("env:4f1c");
    never["windows"] = json!([]);
    never["unknown"] = json!("timed out");
    yard.answer(
        "ProviderStatus",
        &status_answer(
            json!([limits("claude", 53), never]),
            json!([{"kind": "claude", "source": "aiquokka", "provider": "claude",
                    "unknown": ""}]),
            json!([]),
            json!([]),
        ),
    );
    yard.answer(
        "Groups",
        &json!({"result": [{"name": "reviewers", "runner": "herdr", "limit": 1,
            "config": {"kind": "claude", "env_file": "/y/own.env"}}]})
        .to_string(),
    );
    let refused = |of: Value| json!({"result": {"limits": [of]}}).to_string();
    yard.answer(
        "Limits",
        &refused(json!({"provider": "claude", "limits_unknown": REFUSED})),
    );
    yard.answer_for(
        "Limits",
        "group",
        "reviewers",
        &refused(json!({"group": "reviewers", "limits_unknown": "timed out after 20s"})),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    cx.update(|window, _| window.activate_window());
    click_on(cx, RINGS);
    wait(cx, "both reads", |cx| {
        let rows = cards(&view, cx);
        rows.len() == 2 && rows[0].kept && rows[1].unread == "timed out after 20s"
    });
    let rows = cards(&view, cx);
    assert_eq!(rows[0].windows[0].percent, Some(53));
    assert!(rows[1].windows.is_empty() && !rows[1].kept && rows[1].age.is_empty());
    assert_eq!(
        [0, 1].map(|at| measured_text(&format!("usage unread {at} words")).0),
        [
            "Kept, newer read failed: 429 Too Many Requests",
            "Usage not read: timed out after 20s",
        ]
    );
    assert!(drawn(cx, "usage window 0 0") && !drawn(cx, "usage window 1 0"));

    click_on(cx, "usage providers");
    wait(cx, "the page", |cx| drawn(cx, "providers age claude 0"));
    assert!(drawn(cx, "providers unknown claude 1") && !drawn(cx, "providers age claude 1"));
    assert_eq!(
        ui::key_tip_given("providers unknown claude 1").as_deref(),
        Some("timed out after 20s")
    );
}

/// A card signs the yard in to its provider: the press has the yard file its
/// card, which opens in Decide, and the panel is gone. A refusal stands at
/// the card, in the yard's words.
#[gpui::test]
fn a_card_signs_in_to_its_provider(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, &[("claude", 47)]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the rings", |cx| {
        drawn(cx, RINGS)
            && view.read_with(cx, |v, _| v.model.as_ref().unwrap().providers().is_some())
    });
    click_on(cx, RINGS);
    wait(cx, "the button", |cx| drawn(cx, "usage sign in 0"));
    yard.answer_once_status(
        "ProviderStep",
        200,
        r#"{"error": {"code": "error", "message": "Claude Code has no login way here"}}"#,
    );
    click_on(cx, "usage sign in 0");
    wait(cx, "the refusal", |cx| drawn(cx, "usage refused 0"));
    assert!(drawn(cx, "usage panel"));
    assert_eq!(
        yard.asked("ProviderStep"),
        [json!({"kind": "claude", "step": "sign_in", "actor": "jo", "weighed": false})]
    );

    yard.file_step("claude", "yard-providers", 100);
    yard.answer("UserAsks", &journal_asks(&[99, 100]));
    click_on(cx, "usage sign in 0");
    let current = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().current_ask())
    };
    wait(cx, "the card open in Decide", |cx| {
        current(cx) == Some(("yard-providers".into(), 100))
    });
    assert!(!drawn(cx, "usage panel"));
    // It was not asked for from the Providers page, which leads back there.
    assert_eq!(view.read_with(cx, |v, _| v.filed_from.clone()), None);

    // While the card waits, the provider's button opens it.
    click_on(cx, "rail chat");
    click_on(cx, RINGS);
    wait(cx, "the button", |cx| drawn(cx, "usage sign in 0"));
    assert!(cards(&view, cx)[0].sign_in.as_ref().unwrap().card.is_some());
    click_on(cx, "usage sign in 0");
    assert!(!drawn(cx, "usage panel"));
    assert_eq!(current(cx), Some(("yard-providers".into(), 100)));
    assert_eq!(yard.asked("ProviderStep").len(), 2);
}

/// A sign-in that is asked for, with the panel shut before the yard has filed
/// its card, opens nothing over what the person went on to.
#[gpui::test]
fn a_sign_in_that_was_left_opens_nothing(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, &[("claude", 47)]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    click_on(cx, RINGS);
    wait(cx, "the button", |cx| drawn(cx, "usage sign in 0"));
    yard.file_step("claude", "yard-providers", 100);
    yard.answer("UserAsks", &journal_asks(&[100]));
    let before = view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned());
    // Left before the yard has answered.
    view.update(cx, |v, cx| {
        v.sign_in_from_usage("claude", ProviderStep::SignIn, cx);
        v.usage_open = false;
        cx.notify();
    });
    wait(cx, "the step answered", |cx| {
        view.read_with(cx, |v, _| {
            let m = v.model.as_ref().unwrap();
            m.provider_step_out().is_none() && !m.step_cards().is_empty()
        })
    });
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().cloned()),
        before
    );
}

/// The yard names the question that stands and asks no other, also where it
/// was put aside: the press opens it from there, though the open asks do not
/// hold it and the history was not read since.
#[gpui::test]
fn a_sign_in_that_was_put_aside_opens_again(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, &[("claude", 47)]);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    click_on(cx, RINGS);
    wait(cx, "the button", |cx| drawn(cx, "usage sign in 0"));
    yard.file_step("claude", "yard-providers", 100);
    yard.answer(
        "UserAsks",
        &json!({"result": {"open": [], "decided": [
            {"bead": "yard-providers", "bead_title": "Provider steps", "topic": "",
             "ask": 100, "question": "How should Claude Code sign in?", "asker": "yard",
             "since": "2026-12-02T10:00:00Z", "state": "put aside",
             "return_at": "2099-10-13T09:30:00Z"}]}})
        .to_string(),
    );
    click_on(cx, "usage sign in 0");
    wait(cx, "the question that was put aside", |cx| {
        view.read_with(cx, |v, _| {
            v.model.as_ref().unwrap().selected().cloned()
                == Some(Selected::Decided("yard-providers".into(), 100))
        })
    });
    assert!(!drawn(cx, "usage panel"));
}

/// A provider the agents use that is not signed in has a card and rings,
/// though it told of no usage.
#[gpui::test]
fn a_provider_that_is_not_signed_in_has_a_card(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_that_tells(&yard, &[]);
    yard.answer(
        "Providers",
        &steps_answer(json!({})).replace(r#""signed_in":"#, r#""was_signed_in":"#),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the rings", |cx| drawn(cx, RINGS));
    assert!(ui::key_tip_given(RINGS).unwrap().contains("not signed in"));
    click_on(cx, RINGS);
    wait(cx, "the button", |cx| drawn(cx, "usage sign in 0"));
    let rows = cards(&view, cx);
    assert_eq!(
        (rows[0].name.as_str(), rows[0].windows.len()),
        ("Anthropic", 0)
    );
    let way = rows[0].sign_in.as_ref().unwrap();
    assert_eq!(
        (way.step, way.needed),
        (ProviderStep::SignIn, "Not signed in")
    );
}
