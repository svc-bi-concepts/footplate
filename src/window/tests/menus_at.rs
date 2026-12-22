//! Window tests of a row's menu opened at the pointer by a right press: the
//! Yard view's group, route and provider bands, and what the window's one
//! layer for such a menu does for every row that is to have one.

use super::colours::fills;
use super::*;

/// The menu of `builders`' band, which most of these tests open: its frame
/// at the pointer and under the band's ⋯, and its entries.
const AT_POINTER: &str = "menu at group builders";
const UNDER_DOTS: &str = "agents group builders menu list";
const ENTRIES: [&str; 3] = [
    "agents group builders menu edit",
    "agents group builders menu prompt",
    "agents group builders menu copy",
];

/// A yard whose answers fill the bands of the Yard view's three pages.
pub(super) fn a_yard_of_bands() -> Yard {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Providers", &providers_answer(""));
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([]), status_kinds(), json!([]), json!([])),
    );
    yard.answer("Groups", &groups_answer());
    yard.answer("Routes", &routes_answer());
    yard.answer("Flows", &flows_board());
    yard
}

/// The Yard view on its entry `entry`, in a window of the pictures' size,
/// once `band` is drawn.
pub(super) fn on_the_page<'a>(
    yard: &Yard,
    entry: &str,
    band: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the reads", |cx| {
        providers_of(&view, cx).is_some()
            && status_of(&view, cx).is_some()
            && groups_of(&view, cx).is_some()
            && routes_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    click_on(cx, &format!("agents entry {entry}"));
    wait(cx, "the bands", |cx| drawn(cx, band));
    (view, cx)
}

/// Moves the pointer to `at`, presses the right button there, and lets it go.
fn right_press_at(cx: &mut VisualTestContext, at: Point<Pixels>) {
    let none = gpui::Modifiers::default();
    cx.simulate_mouse_move(at, None, none);
    cx.simulate_mouse_down(at, MouseButton::Right, none);
    cx.simulate_mouse_up(at, MouseButton::Right, none);
    cx.run_until_parked();
}

/// A place on the band `selector`, left of its middle, where none of its
/// controls stands.
fn on_band(cx: &mut VisualTestContext, selector: &str) -> Point<Pixels> {
    let band = bounds_of(cx, selector);
    gpui::point(band.left() + px(240.), band.center().y)
}

/// The key of the menu that stands open, and its point where it stands at
/// the pointer.
fn open_of(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> (Option<String>, Option<Point<Pixels>>) {
    view.read_with(cx, |v, _| (v.providers_menu.clone(), v.menu_point))
}

/// The menu drawn as `frame`: how large it is, and where in it each of
/// `entries` stands, to the pixel.
fn laid_out(cx: &mut VisualTestContext, frame: &str, entries: &[String]) -> Vec<[f32; 4]> {
    let menu = bounds_of(cx, frame);
    let mut parts = vec![[
        0.,
        0.,
        f32::from(menu.size.width).round(),
        f32::from(menu.size.height).round(),
    ]];
    for entry in entries {
        let at = bounds_now(cx, entry);
        parts.push([
            f32::from(at.left() - menu.left()).round(),
            f32::from(at.top() - menu.top()).round(),
            f32::from(at.size.width).round(),
            f32::from(at.size.height).round(),
        ]);
    }
    parts
}

/// Whether the band `selector` has an edge of `colour`, as last painted.
fn edged(cx: &mut VisualTestContext, selector: &str, colour: gpui::Rgba) -> bool {
    let band = bounds_of(cx, selector);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let colour: gpui::Hsla = colour.into();
        window.painted_quads().into_iter().any(|quad| {
            let near = |a: f32, b: Pixels| (a / scale - f32::from(b)).abs() < 1.;
            quad.border_color == colour
                && near(quad.bounds.origin.x.0, band.left())
                && near(quad.bounds.origin.y.0, band.top())
                && near(quad.bounds.size.width.0, band.size.width)
        })
    })
}

/// Opens the ⋯ menu `dots` and then, by a right press on `band`, the menu
/// at the pointer, `frame`: both hold `entries`, in the same places, the one
/// under the ⋯ and the other with its top left corner where the pointer is.
fn holds_what_its_dots_hold(
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
    band: &str,
    (dots, list): (&str, &str),
    frame: &str,
    entries: &[String],
) {
    assert!(!entries.is_empty());
    click_on(cx, dots);
    wait(cx, "the menu under the dots", |cx| drawn(cx, list));
    let (under, hung) = (laid_out(cx, list, entries), bounds_of(cx, list));
    assert_eq!(open_of(view, cx).1, None);
    assert!(!drawn(cx, frame), "{frame} drawn beside {list}");
    assert!(drawn(cx, &format!("{dots} open")), "{dots} not pressed");
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, list));

    let at = on_band(cx, band);
    right_press_at(cx, at);
    assert!(drawn(cx, frame), "no menu at the pointer on {band}");
    assert_eq!(open_of(view, cx).1, Some(at));
    assert_eq!(laid_out(cx, frame, entries), under, "{band}");
    let stands = bounds_of(cx, frame);
    assert!(
        (stands.left() - at.x).abs() < px(1.) && (stands.top() - at.y).abs() < px(1.),
        "{stands:?} is not at the pointer, {at:?}"
    );
    assert_ne!(stands.origin, hung.origin);
    // It is drawn once: the ⋯ holds none, and does not stand pressed.
    assert!(!drawn(cx, list), "{list} drawn beside {frame}");
    assert!(!drawn(cx, &format!("{dots} open")), "{dots} pressed");
}

/// A right press on an agent group's band opens the band's own ⋯ menu at
/// the pointer: the entries the ⋯ holds, laid out as it lays them out. Each
/// does there what it does under the ⋯, and the menu goes with the choice.
#[gpui::test]
fn a_right_press_on_a_group_s_band_opens_its_menu_at_the_pointer(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let band = "agents group builders";
    let (view, cx) = on_the_page(&yard, "groups", band, cx);
    let entries: Vec<String> = agents::menu_items()
        .into_iter()
        .map(|(word, ..)| format!("{band} menu {word}"))
        .collect();
    assert_eq!(entries, ENTRIES);
    let dots = "agents group builders menu";
    holds_what_its_dots_hold(&view, cx, band, (dots, UNDER_DOTS), AT_POINTER, &entries);
    // The row stands filled while its menu does, wherever that hangs.
    let marked = |cx: &mut VisualTestContext| fills(cx, band) == [palette(cx).open.into()];
    assert!(marked(cx), "the row is not marked");

    // Copy Command, from the pointer and then from the ⋯.
    let copied = |cx: &mut VisualTestContext| {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("nothing".into()));
        text
    };
    click_on(cx, ENTRIES[2]);
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(!drawn(cx, AT_POINTER) && !marked(cx));
    let from_pointer = copied(cx);
    assert_eq!(from_pointer.as_deref(), Some("yardr group show builders"));
    click_on(cx, dots);
    click_on(cx, ENTRIES[2]);
    assert_eq!(copied(cx), from_pointer);

    // Edit…: the band's one panel, from its ⋯, whichever menu asked for it.
    let panel = |cx: &mut VisualTestContext| {
        let editing = view.read_with(cx, |v, _| {
            v.agents_editing.as_ref().map(|draft| draft.group.clone())
        });
        assert_eq!(editing.as_deref(), Some("builders"));
        let at = bounds_of(cx, "agents group builders edit");
        cx.simulate_keystrokes("escape");
        assert!(!drawn(cx, "agents group builders edit"));
        at
    };
    click_on(cx, dots);
    click_on(cx, ENTRIES[0]);
    let under = panel(cx);
    let at = on_band(cx, band);
    right_press_at(cx, at);
    click_on(cx, ENTRIES[0]);
    assert_eq!(open_of(&view, cx), (None, None));
    assert_eq!(panel(cx), under);
    assert!(yard.asked("PutGroupSettings").is_empty());
}

/// Routing's bands, the same: a right press on a route opens its menu at
/// the pointer, where Show its group opens the group its ⋯ opens, and
/// Delete route… asks before it sends anything, as it does from the ⋯.
#[gpui::test]
fn a_right_press_on_a_route_s_band_opens_its_menu_at_the_pointer(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let band = "agents route r-2";
    let (view, cx) = on_the_page(&yard, "routing", band, cx);
    let entries: Vec<String> = agents::route_menu_items()
        .into_iter()
        .map(|(word, ..)| format!("{band} menu {word}"))
        .collect();
    let frame = "menu at route r-2";
    let under = ("agents route r-2 menu", "agents route r-2 menu list");
    holds_what_its_dots_hold(&view, cx, band, under, frame, &entries);

    // Delete route… stands its question at the ⋯ and sends nothing.
    click_on(cx, "agents route r-2 menu delete");
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(drawn(cx, "agents route r-2 confirm") && !drawn(cx, frame));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "agents route r-2 confirm"));
    assert!(yard.asked("PutRoute").is_empty());

    let at = on_band(cx, band);
    right_press_at(cx, at);
    click_on(cx, "agents route r-2 menu group");
    assert_eq!(agents_entry(&view, cx), YardEntry::Groups);
    assert_eq!(
        view.read_with(cx, |v, _| v.agents_band.clone()).as_deref(),
        Some("workers")
    );
    assert_eq!(open_of(&view, cx), (None, None));
}

/// A provider's band, the same: the menu holds every entry its ⋯ holds, the
/// sign-in's too, Ask its limits again asks the yard, and Show its groups
/// goes there.
#[gpui::test]
fn a_right_press_on_a_provider_s_band_opens_its_menu_at_the_pointer(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    // Claude Code turned off: its sign-in can be removed.
    yard.answer("Providers", &steps_answer(json!({"installed": false})));
    let paused = json!([{"group": "builders", "kind": "claude"}]);
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([]), json!([]), paused, json!([])),
    );
    let band = "providers block Anthropic";
    let (view, cx) = on_the_page(&yard, "providers", band, cx);
    let key = "block word claude";
    let entries: Vec<String> = view.read_with(cx, |v, _| {
        let acts = v.provider_band_acts();
        let acts = acts.iter().find(|acts| acts.key == key).unwrap();
        providers::provider_menu_entries(acts, false, &[])
            .into_iter()
            .map(|entry| entry.selector)
            .collect()
    });
    let last = "providers menu item claude remove";
    assert!(entries.len() == 4 && entries[3] == last, "{entries:?}");
    let frame = "menu at block word claude";
    let under = (
        "providers menu block word claude",
        "providers menu list block word claude",
    );
    holds_what_its_dots_hold(&view, cx, band, under, frame, &entries);
    let palette = palette(cx);
    assert!(edged(cx, band, palette.strong), "the band is not marked");

    // Ask its limits again asks the yard, and the menu goes.
    let reads = yard.asked("ProviderStatus").len();
    click_on(cx, "providers menu item block word claude limits");
    wait(cx, "the limits asked again", |_| {
        yard.asked("ProviderStatus").len() > reads
    });
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(!drawn(cx, frame) && !edged(cx, band, palette.strong));

    let at = on_band(cx, band);
    right_press_at(cx, at);
    click_on(cx, "providers menu item block word claude groups");
    assert_eq!(agents_entry(&view, cx), YardEntry::Groups);
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(yard.asked("ProviderStep").is_empty());
}

/// Wherever in the window the menu is opened it stands whole inside it, 8
/// pixels from its edges or more: at the pointer where there is room, at the
/// pointer's left where the window's right edge is near, and further up
/// where its foot is. The pointer is over none of the entries, so that a
/// second press in place chooses nothing.
#[gpui::test]
fn the_menu_at_the_pointer_stands_whole_inside_the_window(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let band = "agents group builders";
    let (view, cx) = on_the_page(&yard, "groups", band, cx);
    for (wide, high) in [(1280., 860.), (960., 640.)] {
        cx.simulate_resize(gpui::size(px(wide), px(high)));
        let opened_at = |cx: &mut VisualTestContext, x: f32, y: f32| {
            let at = gpui::point(px(x), px(y));
            view.update_in(cx, |v, window, cx| {
                v.open_menu_at("group builders".into(), at, window, cx)
            });
            let menu = bounds_of(cx, AT_POINTER);
            assert_eq!(open_of(&view, cx).1, Some(at));
            assert!(
                menu.left() >= px(8.)
                    && menu.top() >= px(8.)
                    && menu.right() <= px(wide - 8.)
                    && menu.bottom() <= px(high - 8.),
                "{menu:?} for {at:?} in {wide} by {high}"
            );
            for entry in ENTRIES {
                let stands = bounds_now(cx, entry);
                assert!(!stands.contains(&at), "{entry} is under the pointer {at:?}");
                assert!(menu.contains(&stands.center()));
            }
            menu
        };
        let near = |a: Pixels, b: f32| (a - px(b)).abs() < px(1.);
        // Room enough: the corner at the pointer.
        let menu = opened_at(cx, 400., 300.);
        assert!(
            near(menu.left(), 400.) && near(menu.top(), 300.),
            "{menu:?}"
        );
        let (width, height) = (menu.size.width, menu.size.height);
        // No room to the right: at the pointer's left, their tops level.
        let menu = opened_at(cx, wide - 40., 300.);
        assert!(
            near(menu.right(), wide - 40.) && near(menu.top(), 300.),
            "{menu:?}"
        );
        // No room below: still at the pointer's right, as low as it goes.
        let menu = opened_at(cx, 400., high - 20.);
        assert!(
            near(menu.left(), 400.) && near(menu.bottom(), high - 8.),
            "{menu:?}"
        );
        // The corner, the window's last pixel, and its first: whole still,
        // and no smaller for it.
        for (x, y) in [
            (wide - 40., high - 20.),
            (wide - 1., high - 1.),
            (0., 0.),
            (0., high - 1.),
            (wide - 1., 0.),
        ] {
            let menu = opened_at(cx, x, y);
            assert_eq!((menu.size.width, menu.size.height), (width, height));
        }
    }
    // The press itself: on a band's end, which is near the window's edge,
    // and on its ground. Pressed twice, the menu stands where it stood.
    cx.simulate_keystrokes("escape");
    let dots = bounds_of(cx, "agents group builders menu");
    let end = gpui::point(dots.left() - px(4.), dots.center().y);
    for (at, to_the_left) in [(end, true), (on_band(cx, band), false)] {
        right_press_at(cx, at);
        let menu = bounds_of(cx, AT_POINTER);
        let side = if to_the_left {
            menu.right()
        } else {
            menu.left()
        };
        assert!((side - at.x).abs() < px(1.), "{menu:?} at {at:?}");
        right_press_at(cx, at);
        assert_eq!(bounds_of(cx, AT_POINTER), menu);
        assert_eq!(open_of(&view, cx).1, Some(at));
        cx.simulate_keystrokes("escape");
    }
    assert!(view.read_with(cx, |v, _| v.agents_editing.is_none()));
    assert!(cx.read_from_clipboard().is_none());
}

/// Esc, a press outside and a choice each shut the menu at the pointer and
/// forget its point, so that the ⋯ hangs the menu under itself again. A
/// left press outside is spent on shutting it, and pulls no switch it lands
/// on; Esc shuts the menu alone, and the view stays.
#[gpui::test]
fn esc_a_press_outside_and_a_choice_shut_the_menu_and_forget_its_point(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let band = "agents group builders";
    let (view, cx) = on_the_page(&yard, "groups", band, cx);
    type Act = fn(&mut VisualTestContext);
    let ways: [(&str, Act); 4] = [
        ("esc", |cx| cx.simulate_keystrokes("escape")),
        ("a press on a switch", |cx| {
            click_on(cx, "agents group gpt-reviewers switch")
        }),
        ("a right press off the bands", |cx| {
            right_click_on(cx, "agents head")
        }),
        ("a choice", |cx| click_on(cx, ENTRIES[2])),
    ];
    for (how, shut) in ways {
        let at = on_band(cx, band);
        right_press_at(cx, at);
        assert_eq!(
            open_of(&view, cx),
            (Some("group builders".into()), Some(at)),
            "{how}"
        );
        shut(cx);
        assert_eq!(open_of(&view, cx), (None, None), "{how}");
        assert!(!drawn(cx, AT_POINTER), "{how}");
        assert!(agents_open(&view, cx), "{how}");
        // The next menu of the band is its ⋯'s.
        click_on(cx, "agents group builders menu");
        assert_eq!(
            open_of(&view, cx),
            (Some("group builders".into()), None),
            "{how}"
        );
        assert!(drawn(cx, UNDER_DOTS) && !drawn(cx, AT_POINTER), "{how}");
        cx.simulate_keystrokes("escape");
        assert!(!drawn(cx, UNDER_DOTS), "{how}");
    }
    // The band's own ⋯, pressed while its menu stands at the pointer, only
    // shuts it.
    let at = on_band(cx, band);
    right_press_at(cx, at);
    click_on(cx, "agents group builders menu");
    assert_eq!(open_of(&view, cx), (None, None));
    // The view left with the menu open takes it along.
    right_press_at(cx, at);
    assert!(drawn(cx, AT_POINTER));
    cx.simulate_keystrokes("secondary-shift-y");
    assert!(!agents_open(&view, cx));
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(yard.asked("PutGroupSettings").is_empty());
}

/// One menu stands at a time. A right press on another band opens that
/// band's in place of the one that stood, at the pointer or under a ⋯, and
/// one elsewhere on the same band brings its menu there. What is chosen is
/// done to the band pressed last.
#[gpui::test]
fn a_right_press_on_another_band_opens_that_band_s_menu_instead(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    let (first, second) = (
        on_band(cx, "agents group builders"),
        on_band(cx, "agents group workers"),
    );
    right_press_at(cx, first);
    assert!(drawn(cx, AT_POINTER));
    // The second band is clear of the first's menu: the press is outside it.
    assert!(!bounds_of(cx, AT_POINTER).contains(&second));
    right_press_at(cx, second);
    assert_eq!(
        open_of(&view, cx),
        (Some("group workers".into()), Some(second))
    );
    assert!(drawn(cx, "menu at group workers") && !drawn(cx, AT_POINTER));
    click_on(cx, "agents group workers menu copy");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("yardr group show workers".to_string())
    );

    // From the menu under another band's ⋯.
    click_on(cx, "agents group builders menu");
    assert!(drawn(cx, UNDER_DOTS));
    right_press_at(cx, second);
    assert_eq!(
        open_of(&view, cx),
        (Some("group workers".into()), Some(second))
    );
    assert!(!drawn(cx, UNDER_DOTS) && drawn(cx, "menu at group workers"));
    cx.simulate_keystrokes("escape");

    // On the same band, left of its menu.
    right_press_at(cx, first);
    let moved = gpui::point(first.x - px(100.), first.y);
    right_press_at(cx, moved);
    assert_eq!(
        open_of(&view, cx),
        (Some("group builders".into()), Some(moved))
    );
    assert!((bounds_of(cx, AT_POINTER).left() - moved.x).abs() < px(1.));
    // The menu has the keys, moved as it was.
    cx.simulate_keystrokes("escape");
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(agents_open(&view, cx));
}

/// A right press on a control in a band is the control's: on a ⋯, a switch,
/// a step's button and the link that stands for a step in Decide it opens no
/// menu and does nothing else, and the window's keys answer after it.
#[gpui::test]
fn a_right_press_on_a_control_in_a_band_opens_no_menu(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    // Whether the window's keys answer: what has them is drawn in it.
    let ours = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| view.read(cx).focus.contains_focused(window, cx))
    };
    for control in [
        "agents group builders menu",
        "agents group builders switch",
        "agents group workers switch",
    ] {
        right_click_on(cx, control);
        assert_eq!(open_of(&view, cx), (None, None), "{control}");
        assert!(ours(cx), "{control}");
    }
    // With a panel open, whose field has the keys, one on a switch shuts the
    // panel, as any press outside it does.
    click_on(cx, "agents group builders menu");
    click_on(cx, ENTRIES[0]);
    click_on(cx, "agents edit model");
    cx.simulate_keystrokes("escape");
    assert!(drawn(cx, "agents group builders edit"));
    right_click_on(cx, "agents group builders switch");
    assert!(!drawn(cx, "agents group builders edit"));
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(ours(cx));

    click_on(cx, "agents entry routing");
    wait(cx, "the routes", |cx| drawn(cx, "agents route r-2 menu"));
    right_click_on(cx, "agents route r-2 menu");
    assert_eq!(open_of(&view, cx), (None, None));

    // A provider's band whose sign-in was lost: its ⋯, its switch and its
    // step's button, and then the link the button's card stands as.
    yard.answer("Providers", &steps_answer(json!({"installed": false})));
    yard.answer(
        "ProviderStatus",
        &status_answer(
            json!([]),
            json!([]),
            json!([]),
            json!([{"kind": "claude", "at": in_minutes(-30), "crew": "yardmaster", "group": ""}]),
        ),
    );
    click_on(cx, "agents entry providers");
    click_on(cx, "agents tile");
    click_on(cx, "agents tile");
    wait(cx, "the step", |cx| drawn(cx, "providers step claude"));
    for control in [
        "providers menu block word claude",
        "providers switch claude",
        "providers step claude",
    ] {
        right_click_on(cx, control);
        assert_eq!(open_of(&view, cx), (None, None), "{control}");
        assert!(ours(cx), "{control}");
    }
    assert!(yard.asked("ProviderStep").is_empty());
    yard.file_step("claude", "yard-providers", 100);
    yard.answer("UserAsks", &journal_asks(&[100]));
    click_on(cx, "providers step claude");
    wait(cx, "the card in Decide", |cx| !agents_open(&view, cx));
    click_on(cx, "agents tile");
    wait(cx, "the step in Decide", |cx| {
        drawn(cx, "providers in decide claude")
    });
    right_click_on(cx, "providers in decide claude");
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(agents_open(&view, cx) && ours(cx));
    // The band's ground beside them opens its menu.
    let at = on_band(cx, "providers block Anthropic");
    right_press_at(cx, at);
    assert!(drawn(cx, "menu at block word claude"));
    assert_eq!(yard.asked("ProviderStep").len(), 1);
    assert!(yard.asked("PutGroupSettings").is_empty());
}

/// What floats over a band is no part of it: a right press in a group's
/// Edit panel, which hangs over the bands under its own, opens none of
/// their menus and leaves the panel as it stands.
#[gpui::test]
fn a_right_press_in_a_panel_over_the_bands_opens_none_of_their_menus(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    click_on(cx, "agents group builders menu");
    click_on(cx, ENTRIES[0]);
    let panel = bounds_of(cx, "agents group builders edit");
    let under = bounds_of(cx, "agents group gpt-reviewers");
    let at = gpui::point(panel.left() + px(4.), under.center().y);
    assert!(panel.contains(&at) && under.contains(&at));
    right_press_at(cx, at);
    assert_eq!(open_of(&view, cx), (None, None));
    assert_eq!(bounds_of(cx, "agents group builders edit"), panel);
    // Off the panel the press is the band's: the panel goes, as at any press
    // outside it, and the menu stands.
    click_on(cx, "agents edit model");
    cx.simulate_keystrokes("escape");
    assert!(drawn(cx, "agents group builders edit"));
    let at = on_band(cx, "agents group gpt-reviewers");
    assert!(!panel.contains(&at));
    right_press_at(cx, at);
    assert!(!drawn(cx, "agents group builders edit"));
    assert!(drawn(cx, "menu at group gpt-reviewers"));
    // The panel's field, which had the keys, went with it: the page has them
    // once the menu shuts.
    cx.simulate_keystrokes("escape");
    assert_eq!(open_of(&view, cx), (None, None));
    cx.simulate_keystrokes("tab");
    assert_eq!(
        view.read_with(cx, |v, _| v.agents_band.clone()).as_deref(),
        Some("builders")
    );
}

/// With a list of an Edit panel open, a right press on a band shuts the list
/// alone, the innermost first: the panel and what was changed in it stay,
/// and no menu opens. The next one is the band's.
#[gpui::test]
fn a_right_press_with_a_panel_s_list_open_shuts_the_list_and_keeps_the_panel(
    cx: &mut TestAppContext,
) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents group builders", cx);
    click_on(cx, "agents group builders menu");
    click_on(cx, ENTRIES[0]);
    click_on(cx, "agents edit limit more");
    let limit = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.agents_editing.as_ref().map(|draft| draft.now.limit)
        })
    };
    let changed = limit(cx);
    assert!(changed.is_some());
    click_on(cx, "agents edit model");
    let listed =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, cx| v.group_list_open(cx).is_some());
    assert!(listed(cx));
    let at = on_band(cx, "agents group gpt-reviewers");
    right_press_at(cx, at);
    assert!(!listed(cx));
    assert!(drawn(cx, "agents group builders edit"));
    assert_eq!(limit(cx), changed);
    assert_eq!(open_of(&view, cx), (None, None));
    right_press_at(cx, at);
    assert!(!drawn(cx, "agents group builders edit"));
    assert!(drawn(cx, "menu at group gpt-reviewers"));

    // A route's panel, the same.
    cx.simulate_keystrokes("escape");
    click_on(cx, "agents entry routing");
    wait(cx, "the routes", |cx| drawn(cx, "agents route r-2 menu"));
    click_on(cx, "agents route r-2 menu");
    click_on(cx, "agents route r-2 menu edit");
    click_on(cx, "agents edit link 0");
    let listed =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, cx| v.route_list_open(cx).is_some());
    assert!(listed(cx));
    let at = on_band(cx, "agents route r-2");
    right_press_at(cx, at);
    assert!(!listed(cx));
    assert!(view.read_with(cx, |v, _| v.agents_route_editing.is_some()));
    assert_eq!(open_of(&view, cx), (None, None));
}

/// A band with no ⋯ has no menu for a right press: a crew member's, and a
/// kind's not in use, whose steps are buttons of its own. Nor has the page
/// round the bands.
#[gpui::test]
fn a_right_press_on_a_band_with_no_dots_opens_nothing(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let (view, cx) = on_the_page(&yard, "groups", "agents crew yardmaster", cx);
    for ground in ["agents crew yardmaster", "agents head"] {
        right_click_on(cx, ground);
        assert_eq!(open_of(&view, cx), (None, None), "{ground}");
    }
    yard.answer("Providers", &steps_answer(json!({"installed": false})));
    click_on(cx, "agents entry providers");
    click_on(cx, "agents tile");
    click_on(cx, "agents tile");
    wait(cx, "the offer", |cx| drawn(cx, "providers offer codex"));
    let at = on_band(cx, "providers offer codex");
    right_press_at(cx, at);
    assert_eq!(open_of(&view, cx), (None, None));
    // A key of no band opens none either, and the point is not kept.
    view.update_in(cx, |v, window, cx| {
        v.open_menu_at("group nobody".into(), at, window, cx)
    });
    assert_eq!(open_of(&view, cx), (None, None));
}

/// The menu at the pointer has the keys while it stands, as the one under
/// the ⋯ has: the arrows and Enter choose in it, Esc shuts it alone, and
/// then the page has them again. The wheel moves nothing under it, so that
/// it stays by the band it was opened on.
#[gpui::test]
fn the_menu_at_the_pointer_has_the_keys_and_the_page_keeps_its_place(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let band = "agents group builders";
    let (view, cx) = on_the_page(&yard, "groups", band, cx);
    let walked = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.agents_band.clone());
    let at = on_band(cx, band);
    right_press_at(cx, at);
    cx.simulate_keystrokes("down enter");
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(drawn(cx, "agents group builders edit"));
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "agents group builders edit"));
    right_press_at(cx, at);
    cx.simulate_keystrokes("escape");
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(agents_open(&view, cx));
    // The page's keys: Tab walks to the first band, and `.` opens its menu
    // under its ⋯.
    assert_eq!(walked(cx), None);
    cx.simulate_keystrokes("tab");
    assert_eq!(walked(cx).as_deref(), Some("builders"));
    cx.simulate_keystrokes(".");
    assert!(drawn(cx, UNDER_DOTS) && !drawn(cx, AT_POINTER));
    cx.simulate_keystrokes("escape");

    // A window too low for the bands, which scroll.
    cx.simulate_resize(gpui::size(px(1280.), px(420.)));
    let stood = bounds_of(cx, band);
    let at = on_band(cx, band);
    right_press_at(cx, at);
    let menu = bounds_of(cx, AT_POINTER);
    assert!(!menu.contains(&stood.center()));
    let down = gpui::point(px(0.), px(-40.));
    scroll_on(cx, band, down);
    assert_eq!(bounds_of(cx, band), stood);
    assert_eq!(bounds_of(cx, AT_POINTER), menu);
    cx.simulate_keystrokes("escape");
    scroll_on(cx, band, down);
    assert!(
        bounds_of(cx, band).top() < stood.top(),
        "the page is not longer than the window"
    );
}

/// What the yard says of a band while its menu stands at the pointer is
/// the menu's too: one whose entries change stays where it is, with the
/// keys. A band that goes takes its menu along, and one that comes back
/// stands with none, neither at the point its menu was left at nor under
/// its ⋯.
#[gpui::test]
fn the_menu_at_the_pointer_goes_with_its_band_for_good(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    let band = "agents group builders";
    let (view, cx) = on_the_page(&yard, "groups", band, cx);
    let groups_now = |edit: &dyn Fn(&mut Vec<Value>)| {
        let mut groups: Value = serde_json::from_str(&groups_answer()).unwrap();
        edit(groups["result"].as_array_mut().unwrap());
        yard.answer("Groups", &groups.to_string());
        yard.emit(r#"{"seq": 21, "kind": "group_set", "actor": "jo", "data": {}}"#);
    };
    let prompt = |cx: &mut VisualTestContext| {
        let groups = groups_of(&view, cx).unwrap();
        let held = groups.into_iter().find(|group| group.name == "builders");
        held.map(|group| group.config.prompt)
    };
    let at = on_band(cx, band);
    right_press_at(cx, at);
    let menu = bounds_of(cx, AT_POINTER);
    // The group names no prompt any more: Edit prompt… takes no choice.
    groups_quiet(&view, cx);
    groups_now(&|rows| rows[0]["config"]["prompt"] = json!(""));
    wait(cx, "the prompt gone", |cx| {
        prompt(cx) == Some(String::new())
    });
    assert_eq!(bounds_of(cx, AT_POINTER), menu);
    assert_eq!(open_of(&view, cx).1, Some(at));
    click_on(cx, ENTRIES[1]);
    assert_eq!(open_of(&view, cx).1, Some(at));
    cx.simulate_keystrokes("escape");
    assert_eq!(open_of(&view, cx), (None, None));

    right_press_at(cx, at);
    assert!(drawn(cx, AT_POINTER));
    groups_quiet(&view, cx);
    groups_now(&|rows| rows.retain(|group| group["name"] != "builders"));
    wait(cx, "the band gone", |cx| !drawn(cx, band));
    assert!(!drawn(cx, AT_POINTER));
    assert_eq!(open_of(&view, cx), (None, None));
    groups_quiet(&view, cx);
    groups_now(&|_| ());
    wait(cx, "the band back", |cx| drawn(cx, band));
    assert!(!drawn(cx, AT_POINTER) && !drawn(cx, UNDER_DOTS));
    assert_eq!(open_of(&view, cx), (None, None));
    // The page has the keys the menu had.
    cx.simulate_keystrokes("tab");
    assert_eq!(
        view.read_with(cx, |v, _| v.agents_band.clone()).as_deref(),
        Some("builders")
    );
}

/// The rows of the other areas have theirs by the same function: a card of
/// Decide, the open one's too, which has no ⋯ to hang a menu from, and a
/// yard's card in the settings. Each holds the row's own entries, and what
/// had the keys, the line being typed in, has them once the menu shuts.
#[gpui::test]
fn a_card_of_decide_and_a_yard_s_card_answer_at_a_point_too(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = opened_on_the_links(&yard, cx);
    let at = gpui::point(px(120.), px(120.));
    view.update_in(cx, |v, window, cx| {
        window.focus(&v.line.focus_handle(cx), cx)
    });
    assert!(line_focused(&view, cx));
    let cards = view.read_with(cx, |v, _| v.model.as_ref().unwrap().decide_cards());
    assert_eq!(cards.len(), 3);
    for card in &cards {
        let key = decide::menu_key(card);
        view.update_in(cx, |v, window, cx| {
            v.open_menu_at(key.clone(), at, window, cx)
        });
        let menu = bounds_of(cx, &format!("menu at {key}"));
        assert!((menu.left() - at.x).abs() < px(1.), "{menu:?}");
        let entries = decide::decide_menu_entries(card);
        assert_eq!(entries.len(), 3);
        for entry in entries {
            assert!(menu.contains(&bounds_now(cx, &entry.selector).center()));
        }
        assert!(!line_focused(&view, cx));
        cx.simulate_keystrokes("escape");
        assert_eq!(open_of(&view, cx), (None, None));
        assert!(line_focused(&view, cx));
    }

    cx.simulate_keystrokes("secondary-,");
    click_on(cx, "settings section yards");
    let here = settings::HERE;
    let entries = [format!("yard rename {here}"), format!("yard remove {here}")];
    click_on(cx, &format!("yard menu {here}"));
    assert!(entries.iter().all(|entry| drawn(cx, entry)));
    cx.simulate_keystrokes("escape");
    view.update_in(cx, |v, window, cx| {
        v.open_menu_at(format!("yard {here}"), at, window, cx)
    });
    let menu = bounds_of(cx, &format!("menu at yard {here}"));
    for entry in &entries {
        assert!(menu.contains(&bounds_now(cx, entry).center()), "{entry}");
    }
    cx.simulate_keystrokes("escape");
    assert_eq!(open_of(&view, cx), (None, None));
    assert!(settings_open(&view, cx));
}
