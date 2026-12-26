//! Window tests of the rail, the column heads, the one top line and the
//! sidebar.

use super::colours::fills;
use super::seams::window_has_keys;
use super::*;
use crate::settings::Over;
use crate::window::pages::Listed;

/// The list column hides and comes back, and the pane has its room. The tile
/// of the view that shows is the way back for a pointer, and which it is is
/// kept.
#[gpui::test]
fn the_list_hides_and_the_lit_tile_brings_it_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    let wide = |cx: &mut VisualTestContext| view.update_in(cx, |v, window, _| v.pane(window));
    let (shown, list) = (wide(cx), bounds_of(cx, "list band").size.width);
    assert!(drawn(cx, "rows"));

    view.update(cx, |v, cx| v.toggle_sidebar(cx));
    assert!(!drawn(cx, "rows"));
    assert!(Settings::read(&file).sidebar_hidden);
    let hidden = wide(cx);
    assert!(
        (hidden - shown - f32::from(list)).abs() < 1.5,
        "{hidden} {shown} {list:?}"
    );
    // The yard is still named on the window's top line, clear of the traffic
    // lights, and is still the way to another.
    assert!(bounds_of(cx, "yard head dot").left() >= px(titlebar::CLEAR));
    click_on(cx, "yard chip");
    assert!(switching(&view, cx).is_some());
    cx.simulate_keystrokes("escape");

    // A sheet's own list stands whatever the setting, and Decide opens with
    // its list hidden where it opens on a card.
    click_on(cx, "agents tile");
    assert!(drawn(cx, "agents rows"));
    click_on(cx, "rail chat");
    assert!(!view.read_with(cx, |v, _| v.sheet_open()));
    assert!(!drawn(cx, "rows"));

    // The tile of the view that shows brings the list back; another press on
    // it does nothing.
    for _ in 0..2 {
        click_on(cx, "rail chat");
        assert!(drawn(cx, "rows"));
        assert!(!Settings::read(&file).sidebar_hidden);
    }
    assert!((wide(cx) - shown).abs() < 1.);
}

/// With nothing open there is only the list to show, so it stands though it
/// is hidden.
#[gpui::test]
fn a_hidden_list_stands_while_nothing_is_open(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    view.update(cx, |v, cx| v.toggle_sidebar(cx));
    assert!(!drawn(cx, "rows"));
    to_decisions(&view, cx);
    assert!(view.read_with(cx, |v, _| v.model.as_ref().unwrap().selected().is_none()));
    assert!(drawn(cx, "rows"));
}

/// The open yard's name stands at the start of a pane's head where no list
/// column names it, and in one place alone.
#[gpui::test]
fn a_pane_s_head_names_the_yard_only_where_no_list_does(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let leads = |cx: &mut VisualTestContext| {
        let palette = palette(cx);
        view.update(cx, |v, cx| v.yard_lead(palette, cx).is_some())
    };
    assert!(!leads(cx));
    view.update(cx, |v, cx| v.toggle_sidebar(cx));
    assert!(leads(cx));
    click_on(cx, "agents tile");
    assert!(!leads(cx), "the Yard view's own list names it");
}

/// The window of the one yard the environment names has no other to switch
/// to: its name heads the list as a line, and a press on it does nothing.
#[gpui::test]
fn the_environment_s_yard_is_named_and_is_no_button(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let yard = Yard::start_tcp();
    a_yard_of_jo(&yard);
    let token = dir.path().join("mac.token");
    yard::keep_token(&token, crate::fake::TOKEN).unwrap();
    let env = Env {
        yard: Some(yard.address().to_string()),
        token_file: Some(token),
        socket: dir.path().join("yard.sock"),
    };
    let (view, cx) = watching_at(env, &dir.path().join("footplate/settings.json"), cx);
    wait(cx, "the environment's yard", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    assert!(drawn(cx, "yard head dot") && drawn(cx, "yard head name"));
    click_on(cx, "yard chip");
    assert!(switching(&view, cx).is_none() && !drawn(cx, "switcher"));
}

/// Work is the first stop of the keys that go along the rail and Pages the
/// last, with the views between them, and a step onto one never shuts it.
#[gpui::test]
fn the_keys_along_the_rail_stop_at_work_and_pages(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let at = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| (v.home_open, v.pages_shown(), v.mode()))
    };
    assert_eq!(at(cx), (false, false, Mode::Chat));
    cx.simulate_keystrokes("secondary-[");
    assert_eq!(at(cx), (true, false, Mode::Chat));
    cx.simulate_keystrokes("secondary-[");
    assert_eq!(at(cx), (false, true, Mode::Chat));
    cx.simulate_keystrokes("secondary-[");
    assert_eq!(at(cx), (false, false, Mode::Timetable));
    cx.simulate_keystrokes("secondary-]");
    assert_eq!(at(cx), (false, true, Mode::Timetable));
    cx.simulate_keystrokes("secondary-]");
    assert_eq!(at(cx), (true, false, Mode::Timetable));
    cx.simulate_keystrokes("secondary-]");
    assert_eq!(at(cx), (false, false, Mode::Chat));
}

/// The head of Work keeps the page's name whole at the window's floor with a
/// bead in the sidebar beside it.
#[gpui::test]
fn the_name_of_work_stays_whole_beside_its_sidebar(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1440.), px(900.)));
    cx.simulate_keystrokes("secondary-[");
    let whole = bounds_of(cx, "work title").size.width;
    view.update(cx, |v, cx| {
        v.drawer = Some("yd-1".into());
        cx.notify();
    });
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    assert_eq!(bounds_of(cx, "work title").size.width, whole);
}

/// While the yard is away the tiles that need its rows say so and take no
/// press; the Yard and the settings are live as ever, and no tile is lit.
#[gpui::test]
fn a_tile_with_nothing_behind_it_takes_no_press(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    let palette = palette(cx);
    for tile in [
        "rail chat",
        "rail decisions",
        "rail timetable",
        "pages tile",
    ] {
        let fill = &format!("{tile} fill");
        assert_eq!(fills(cx, fill), Vec::new(), "{tile} is lit");
        click_on(cx, tile);
        assert!(!view.read_with(cx, |v, _| v.sheet_open()), "{tile}");
        assert_eq!(fills(cx, fill), Vec::new(), "{tile} answers the pointer");
    }
    for tile in ["settings", "agents tile"] {
        click_on(cx, tile);
        assert!(view.read_with(cx, |v, _| v.sheet_open()), "{tile}");
        assert_eq!(
            fills(cx, &format!("{tile} fill")),
            [palette.open.into()],
            "{tile}"
        );
        click_on(cx, tile);
        assert!(!view.read_with(cx, |v, _| v.sheet_open()), "{tile}");
    }
}

/// Where the head runs across a whole pane, as over the screen of a
/// yard that is away, the yard's name is a button as wide as a list column and the rest of the line is
/// none: a click on a window's empty top opens nothing.
#[gpui::test]
fn the_empty_rest_of_the_top_line_is_no_button(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    // The settings' column has the yard's name, and their pane's head is none
    // of it.
    click_on(cx, "settings");
    let (column, pane) = (bounds_of(cx, "list band"), bounds_of(cx, "settings pane"));
    assert!(column.right() <= pane.left(), "{column:?} over {pane:?}");
    let head = gpui::point(pane.right() - px(40.), column.center().y);
    cx.simulate_click(head, gpui::Modifiers::default());
    assert!(switching(&view, cx).is_none());
    click_on(cx, "settings");
    view.update(cx, |v, cx| {
        (v.model, v.down) = (None, Some("the yard is gone".into()));
        cx.notify();
    });
    cx.run_until_parked();
    let (band, chip) = (bounds_of(cx, "list band"), bounds_of(cx, "yard chip"));
    assert!(band.right() > px(1200.), "{band:?} is not the whole pane's");
    assert!(chip.left() == band.left() && chip.size.width <= px(metrics::BUILD_COLUMN));
    let rest = gpui::point(band.right() - px(40.), band.center().y);
    cx.simulate_click(rest, gpui::Modifiers::default());
    assert!(switching(&view, cx).is_none());
    click_on(cx, "yard chip");
    assert!(switching(&view, cx).is_some());
}

/// The corner radius `selector` is painted with, in pixels: gpui paints the
/// inside of a rounded ground as a square of its own, so the largest found.
fn corner(cx: &mut VisualTestContext, selector: &str) -> f32 {
    let at = bounds_of(cx, selector);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let at = at.scale(scale);
        let near = |a: gpui::ScaledPixels, b: gpui::ScaledPixels| (a.0 - b.0).abs() < 0.5;
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                near(quad.bounds.left(), at.left())
                    && near(quad.bounds.top(), at.top())
                    && near(quad.bounds.right(), at.right())
                    && near(quad.bounds.bottom(), at.bottom())
                    && !quad.background.is_transparent()
            })
            .map(|quad| quad.corner_radii.top_left.0 / scale)
            .reduce(f32::max)
            .unwrap_or_else(|| panic!("{selector} paints nothing"))
    })
}

/// A yard's colour can be the accent's own, so its mark is square: only what
/// waits on the person is a round one in it. Open on a yard this device is not
/// paired with, both stand one under the other.
#[gpui::test]
fn a_yard_s_mark_is_not_the_one_of_what_needs_you(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let (yard, far) = (Yard::start(), Yard::start_tcp());
    a_yard_of_jo(&yard);
    let (view, cx) = opened_kept(&yard, &file, cx);
    view.update_in(cx, |v, window, cx| {
        let mut set = v.settings.clone();
        let (token, session) = ("yard-south.token", "yard-south.session");
        let south = settings::Yard::hosted("south", far.address(), token, session);
        set.yards.push(south);
        v.set(set, cx);
        v.switch_to("south", window, cx);
    });
    cx.simulate_keystrokes("secondary-,");
    wait(cx, "that it is not paired", |cx| {
        drawn(cx, "switch dot") && drawn(cx, "pair this")
    });
    let half = f32::from(bounds_of(cx, "switch dot").size.width) / 2.;
    assert_eq!(corner(cx, "switch dot"), half);
    assert_eq!(corner(cx, "yard head dot"), 2.);
    // In the list of yards each has the head's.
    click_on(cx, "yard chip");
    for name in ["this machine", "south"] {
        let mark = format!("switch dot {name}");
        assert_eq!(corner(cx, &mark), 2., "{name}");
    }
}

/// The rail's choice is the window's: another yard shows the place that is
/// open, whichever that is, and so does the next start. The window has the keys
/// there, and not a line that is not in view.
#[gpui::test]
fn another_yard_and_the_next_start_show_the_place_that_is_open(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    for yard in [&near, &second] {
        yard.answer("Arrivals", &arrivals_board());
        yard.answer("Pages", r#"{"result": []}"#);
    }
    let file = two_yards(dir.path(), &second);
    near.answer("Flows", &flows_board());
    let mut bare: serde_json::Value = serde_json::from_str(&flows_elsewhere()).unwrap();
    bare["result"]["depots"] = json!([]);
    bare["result"]["travelling"] = json!(2);
    second.answer("Flows", &bare.to_string());
    let views = tempfile::tempdir().unwrap();
    let installed = crate::plugins::tests::installed_fixture(views.path());
    let id = installed[0].id.clone();
    let mut again = cx.clone();
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    view.update(cx, |v, cx| {
        v.installed = installed.clone();
        cx.notify();
    });
    let shows = |cx: &mut VisualTestContext, yard: &str| {
        wait(cx, yard, |cx| {
            view.read_with(cx, |v, _| v.yard == yard && v.model.is_some())
        });
        cx.run_until_parked();
        view.read_with(cx, |v, _| (v.lit_tile(), v.mode()))
    };
    shows(cx, "this machine");
    let stops = format!("rail {id}");
    for (tile, over) in [
        ("home", Some(Over::Work)),
        ("rail chat", None),
        ("rail decisions", None),
        ("rail timetable", None),
        (stops.as_str(), Some(Over::View(id.clone()))),
        ("pages tile", Some(Over::Pages)),
        ("agents tile", Some(Over::Yard)),
    ] {
        click_on(cx, tile);
        let there = shows(cx, "this machine");
        assert!(there.0.is_some(), "{tile}");
        for (key, yard) in [
            ("secondary-2", "second home"),
            ("secondary-1", "this machine"),
        ] {
            cx.simulate_keystrokes(key);
            assert_eq!(shows(cx, yard), there, "{tile} in {yard}");
            let keys = window_has_keys(&view, cx);
            assert_eq!(keys, tile != "rail chat", "{tile} in {yard}");
            match over {
                None if tile == "rail timetable" && yard == "second home" => {
                    // Leave this yard on No Line. It has no depot for the
                    // installed view to pick when we return.
                    view.update_in(cx, |v, window, cx| v.select(Selected::NoLine, window, cx));
                    assert_eq!(open_row(&view, cx), Some(Selected::NoLine));
                }
                Some(Over::View(_)) if yard == "second home" => {
                    assert_eq!(open_row(&view, cx), Some(Selected::Arrivals));
                    assert!(drawn(cx, "line view status"));
                }
                Some(Over::View(_)) => view.read_with(cx, |v, _| {
                    let row = v.model.as_ref().unwrap().selected();
                    assert!(matches!(row, Some(Selected::Line(_) | Selected::Flow(..))));
                }),
                Some(Over::Pages) => wait(cx, "the yard's pages", |cx| {
                    view.read_with(cx, |v, _| matches!(v.pages.list, Listed::Rows(_)))
                }),
                _ => {}
            }
        }
        let kept = Settings::read(&file).rail;
        assert_eq!((kept.over, kept.mode), (over, there.1), "{tile}");
    }

    // The next start: the Yard view, over the mode it stood over. A view of
    // the lines is found by its id, and one that is not installed is Lines.
    let kept = Settings::read(&file).rail;
    let (view, cx) = opened_at(env_on(&near, &file), &file, &mut again);
    wait(cx, "the yard again", |cx| {
        view.read_with(cx, |v, _| v.model.is_some())
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.agents_shown()));
    assert!(window_has_keys(&view, cx));
    assert_eq!(view.read_with(cx, |v, _| v.settings.rail.clone()), kept);
    view.update(cx, |v, _| {
        v.settings.rail.over = Some(Over::View(id.clone()));
        v.installed = Vec::new();
        v.open_kept_rail();
        assert!(v.panel.plugin.is_none());
        v.installed = installed;
        v.open_kept_rail();
        let open = v.panel.plugin.as_ref().map(|plugin| plugin.id.clone());
        assert_eq!(open, Some(id));
    });
}

/// The Pages stand as Work does where the yard that is opened reconnects, and
/// not the row under them; its pages are read once it answers. Another tile
/// leaves them for good.
#[cfg(unix)]
#[gpui::test]
fn the_pages_stand_in_a_yard_that_reconnects(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (near, second) = (Yard::start(), Yard::start());
    a_yard_of_jo(&near);
    a_second_yard_of_jo(&second);
    for yard in [&near, &second] {
        yard.answer("Pages", r#"{"result": []}"#);
    }
    let file = two_yards(dir.path(), &second);
    let (view, cx) = opened_at(env_on(&near, &file), &file, cx);
    wait(cx, "both yards read", |cx| {
        view.read_with(cx, |v, _| {
            let held = v.held.get("second home");
            v.model.is_some() && held.is_some_and(|held| held.model.is_some())
        })
    });
    click_on(cx, "pages tile");
    second.stop();
    wait(cx, "the second yard away", |cx| {
        view.read_with(cx, |v, _| v.held["second home"].down.is_some())
    });
    cx.simulate_keystrokes("secondary-2");
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(v.yard == "second home" && v.reconnecting() && v.pages_shown());
        assert_eq!(v.pages.list_asked.0, 0);
    });
    assert!(drawn(cx, "pages rows") && window_has_keys(&view, cx));
    // The yard answers again.
    view.update(cx, |v, cx| {
        v.down = None;
        cx.notify();
    });
    wait(cx, "its pages asked for", |cx| {
        view.read_with(cx, |v, _| v.pages.list_asked.0 == 1)
    });
    view.update(cx, |v, cx| {
        v.down = Some("away".into());
        cx.notify();
    });
    cx.run_until_parked();
    click_on(cx, "rail chat");
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.pages_shown() || v.pages.open));
}

/// The magnifier heads the rail, over Work, where there is room for it. In a
/// window too low for every tile it is the one that goes: the box opens by its
/// key still.
#[gpui::test]
fn the_magnifier_heads_the_rail_where_it_has_the_room(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    let (tile, work) = (bounds_of(cx, "search tile"), bounds_of(cx, "home"));
    assert_eq!((tile.bottom(), tile.size), (work.top(), work.size));
    click_on(cx, "search tile");
    assert!(view.read_with(cx, |v, _| v.search.is_some()));
    cx.simulate_keystrokes("escape");

    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    assert!(!drawn(cx, "search tile"));
    assert!(bounds_of(cx, "settings").bottom() <= px(WINDOW_MIN_H));
    cx.simulate_keystrokes("secondary-shift-f");
    assert!(view.read_with(cx, |v, _| v.search.is_some()));
}
