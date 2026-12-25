//! Window tests of the shared pieces of `ui.rs`: heads, groups, rows,
//! buttons, switches.

use super::ui::{self, Level, button_bezel, button_danger, button_filled, button_plain, in_row};
use super::*;
use crate::theme;
use gpui::AnyElement;

/// A window of one thing: what `draw` gives, at the window's own measures.
struct Alone<F>(F);

impl<F> Render for Alone<F>
where
    F: Fn(Palette, &mut Window, &mut gpui::App) -> AnyElement + 'static,
{
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::now(window, cx);
        theme::kit_follow(palette, window.rem_size(), cx);
        div()
            .size_full()
            .line_height(gpui::relative(select::LEADING))
            .flex()
            .flex_col()
            .items_start()
            .child((self.0)(palette, window, cx))
    }
}

/// Opens a window of what `draw` gives.
fn alone(
    cx: &mut TestAppContext,
    draw: impl Fn(Palette, &mut Window, &mut gpui::App) -> AnyElement + 'static,
) -> &mut VisualTestContext {
    let (_, cx) = cx.add_window_view(|_, _| Alone(draw));
    cx
}

/// The five buttons stand at one height, and each of them in a row at the
/// row's, its text no smaller; a symbol is a square either way. A press
/// reaches each.
#[gpui::test]
fn a_button_has_a_control_s_height_and_a_row_s_in_a_row(cx: &mut TestAppContext) {
    let pressed: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = pressed.clone();
    let cx = alone(cx, move |palette, _, _| {
        let all = |small: bool| {
            let at = |name: &str| match small {
                true => format!("{name} row"),
                false => name.to_string(),
            };
            let tip = ui::tip_of("New Group", Some("N".into()));
            let every = [
                (at("filled"), button_filled(at("filled"), "Approve")),
                (at("bezel"), button_bezel(at("bezel"), "Copy")),
                (at("plain"), button_plain(at("plain"), "Put Aside")),
                (
                    at("danger"),
                    button_danger(at("danger"), "Delete…", palette),
                ),
                (
                    at("symbol"),
                    ui::button_symbol(at("symbol"), gpui_kit::component::IconName::Plus, tip),
                ),
            ];
            let seen = seen.clone();
            div().flex().children(every.map(move |(name, button)| {
                let seen = seen.clone();
                let button = button.on_click(move |_, _, _| seen.borrow_mut().push(name.clone()));
                match small {
                    true => in_row(button),
                    false => button,
                }
            }))
        };
        div().child(all(false)).child(all(true)).into_any_element()
    });
    let names = ["filled", "bezel", "plain", "danger", "symbol"];
    for name in names {
        assert_eq!(bounds_of(cx, name).size.height, px(28.), "{name}");
        let row = format!("{name} row");
        assert_eq!(bounds_of(cx, &row).size.height, px(24.), "{row}");
    }
    assert_eq!(bounds_of(cx, "symbol").size.width, px(28.));
    assert_eq!(bounds_of(cx, "symbol row").size.width, px(24.));
    for name in names {
        click_on(cx, name);
        click_on(cx, &format!("{name} row"));
    }
    let wanted: Vec<_> = names
        .iter()
        .flat_map(|name| [name.to_string(), format!("{name} row")])
        .collect();
    assert_eq!(*pressed.borrow(), wanted);
}

/// A button and a row say their tip under the pointer: the title, the key
/// and the sentence.
#[gpui::test]
fn a_tip_is_given_to_a_button_and_to_a_row(cx: &mut TestAppContext) {
    let cx = alone(cx, |_, _, _| {
        let tip = ui::tip_of("Undo", Some("⌘Z".into())).help("Writes the old text back.");
        div()
            .child(ui::tipped(button_bezel("undo", "Undo"), "undo", tip))
            .child(ui::tipped_row(
                div().id("row").child("jo"),
                "row",
                ui::tip_words("The yard's operator"),
            ))
            .into_any_element()
    });
    cx.run_until_parked();
    assert_eq!(
        ui::key_tip_given("undo").as_deref(),
        Some("Undo (⌘Z) · Writes the old text back.")
    );
    assert_eq!(
        ui::key_tip_given("row").as_deref(),
        Some("The yard's operator")
    );
}

/// What floats keeps the bounds it had: its edge is a shadow, and takes no
/// room.
#[gpui::test]
fn what_floats_takes_no_room_for_its_edge(cx: &mut TestAppContext) {
    let cx = alone(cx, |palette, _, _| {
        let of = |level, name: &'static str| {
            ui::floating(div(), level, palette)
                .debug_selector(move || name.to_string())
                .child(
                    div()
                        .debug_selector(move || format!("{name} inside"))
                        .size(px(80.)),
                )
        };
        div()
            .flex()
            .child(of(Level::Pop, "pop"))
            .child(of(Level::Sheet, "sheet"))
            .into_any_element()
    });
    for name in ["pop", "sheet"] {
        assert_eq!(
            bounds_of(cx, name),
            bounds_of(cx, &format!("{name} inside")),
            "{name}"
        );
    }
}

/// A form has a key context of its own: no key of the window's others acts
/// in it that it does not bind itself.
#[test]
fn a_form_has_a_key_context_of_its_own() {
    for other in [
        keys::CONTEXT,
        keys::AGENTS_CONTEXT,
        keys::PAGES_CONTEXT,
        keys::SWITCH_CONTEXT,
    ] {
        assert_ne!(keys::FORM_CONTEXT, other);
    }
}

/// Everything a pane is made of, in a pane of `width`.
fn a_pane(cx: &mut TestAppContext, width: f32) -> &mut VisualTestContext {
    alone(cx, move |palette, _, _| {
        let symbol = |id: &'static str| {
            ui::button_symbol(
                id,
                gpui_kit::component::IconName::Plus,
                ui::tip_words("New"),
            )
        };
        let views: [(&str, &str, Option<ui::Tip>); 2] = [
            ("view list", "List", Some(ui::tip_of("List", None))),
            ("view board", "Board", None),
        ];
        let head = ui::pane_head(
            "bead",
            "A name that is longer than the narrowest pane of the window",
            palette,
        )
        .back("Lines", |_, _, _| {})
        .quiet("and words that go first")
        .trail(symbol("one"))
        .trail(symbol("two"));
        let rows = ui::group("rows", palette)
            .child(ui::group_row("first", true, palette).child("jo"))
            .child(ui::group_row("second", false, palette).child("al"));
        let settings = ui::group("settings", palette)
            .child(ui::setting_row(
                "motion",
                "Reduce Motion",
                Some("What opens stands at once."),
                ui::switch("on it", true, None, |_, _, _| {}),
                true,
                palette,
            ))
            .child(ui::setting_row(
                "login",
                "Start at Login",
                None,
                ui::switch("off it", false, Some(ui::tip_words("Off")), |_, _, _| {}),
                false,
                palette,
            ));
        div()
            .w(px(width))
            .child(head)
            .child(ui::segmented("views", &views, 0, |_, _, _| {}))
            .child(ui::section_label("kept", "Any Words", palette))
            .child(ui::measure(560., false, rows))
            .child(settings)
            .into_any_element()
    })
}

/// A pane's head stays one row high in the narrowest pane: its title gives
/// way, and what trails stands whole inside it.
#[gpui::test]
fn a_pane_s_head_keeps_what_trails_in_the_narrowest_pane(cx: &mut TestAppContext) {
    let cx = a_pane(cx, 290.);
    let head = bounds_of(cx, "bead head");
    // Its line is one with the line under the list's head beside it.
    assert_eq!(head.size.height, px(44.), "{head:?}");
    let (one, two) = (bounds_of(cx, "one"), bounds_of(cx, "two"));
    for at in [one, two] {
        assert_eq!(at.size, gpui::size(px(28.), px(28.)));
    }
    assert!(one.right() <= two.left() && two.right() <= head.right() - px(24.));
    let (back, title) = (bounds_of(cx, "bead back"), bounds_of(cx, "bead title"));
    assert!(back.right() <= title.left() && title.right() <= one.left());
    assert!(title.size.width > px(60.), "{title:?}");
}

/// A head with no title has its lead in the title's place, which gives way
/// as a title does; and a second row stands under the first.
#[gpui::test]
fn a_lead_stands_in_the_title_s_place_and_a_second_row_under_it(cx: &mut TestAppContext) {
    let cx = alone(cx, |palette, _, _| {
        let named = |name: &'static str, wide: f32| {
            div()
                .debug_selector(move || name.to_string())
                .h(px(20.))
                .w(px(wide))
        };
        let head = |code: &str, title: &'static str| {
            ui::pane_head(code, title, palette)
                .lead(named("crumbs", 60.))
                .trail(named("views", 90.))
        };
        div()
            .w(px(290.))
            .child(head("flow", "").second(named("filters", 80.)))
            .into_any_element()
    });
    assert!(!drawn(cx, "flow title"));
    let (crumbs, views) = (bounds_of(cx, "crumbs"), bounds_of(cx, "views"));
    assert_eq!((crumbs.left(), views.right()), (px(24.), px(266.)));
    assert_eq!(views.size.width, px(90.));
    let filters = bounds_of(cx, "filters");
    assert!(filters.top() >= px(43.) && filters.left() == px(24.));
    assert_eq!(bounds_of(cx, "flow head").size.height, px(80.));
}

/// The rows of a group keep their least heights, and a line stands over each
/// but the first, from where its words start.
#[gpui::test]
fn a_group_s_rows_have_their_least_heights_and_a_line_between(cx: &mut TestAppContext) {
    let cx = a_pane(cx, 640.);
    let (rows, second) = (bounds_of(cx, "rows"), bounds_of(cx, "second"));
    assert_eq!(rows.size.width, px(560.));
    assert_eq!(bounds_of(cx, "first").size.height, px(48.));
    assert_eq!(second.size.height, px(48.));
    assert!(!drawn(cx, "first line"));
    let line = bounds_of(cx, "second line");
    assert_eq!(line.top(), second.top());
    assert_eq!(line.left(), second.left() + px(16.));
    assert_eq!(line.right(), second.right());
    assert!(bounds_of(cx, "motion").size.height >= px(44.));
    assert_eq!(bounds_of(cx, "login").size.height, px(44.));
    assert!(drawn(cx, "section kept"));
}

/// A switch has one selector to press and one for what it says; a segment
/// keeps the name it was given.
#[gpui::test]
fn a_switch_says_its_state_and_a_choice_its_segments(cx: &mut TestAppContext) {
    let pressed: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = pressed.clone();
    let cx = alone(cx, move |_, _, _| {
        let (a, b, c) = (seen.clone(), seen.clone(), seen.clone());
        div()
            .child(ui::switch("motion", true, None, move |on, _, _| {
                a.borrow_mut().push(format!("motion {on}"))
            }))
            .child(ui::switch("login", false, None, move |on, _, _| {
                b.borrow_mut().push(format!("login {on}"))
            }))
            .child(ui::segmented(
                "views",
                &[("view list", "List", None), ("view board", "Board", None)],
                0,
                move |at, _, _| c.borrow_mut().push(format!("view {at}")),
            ))
            .into_any_element()
    });
    assert!(drawn(cx, "motion switch on") && !drawn(cx, "motion switch off"));
    assert!(drawn(cx, "login switch off") && !drawn(cx, "login switch on"));
    for name in ["motion switch", "login switch", "view board", "view list"] {
        click_on(cx, name);
    }
    assert_eq!(
        *pressed.borrow(),
        ["motion false", "login true", "view 1", "view 0"]
    );
}

/// The segments grow with the text and hold a line of it whole at the largest
/// a person can set, where the kit's small tab, a fixed height, cut its foot.
#[gpui::test]
fn a_choice_s_words_are_whole_at_every_text_size(cx: &mut TestAppContext) {
    let cx = alone(cx, move |_, _, _| {
        div()
            .child(ui::segmented(
                "look",
                &[("look light", "Light", None), ("look dark", "Dark", None)],
                0,
                |_, _, _| {},
            ))
            .into_any_element()
    });
    let usual = bounds_of(cx, "look light");
    assert_eq!(usual.size.height, px(24.), "{usual:?}");
    for text in settings::TEXT_MIN..=settings::TEXT_MAX {
        let rem = Settings {
            text,
            ..Settings::default()
        }
        .rem();
        cx.update(|window, _| {
            window.set_rem_size(rem);
            window.refresh();
        });
        cx.run_until_parked();
        // The kit's room for the words is 18 of a small tab's 24 pixels, and
        // 24 of the next one's 32.
        let segment = bounds_now(cx, "look light");
        let room = match segment.size.height > px(24.) {
            true => segment.size.height - px(8.),
            false => px(18.),
        };
        let line = rem * theme::TYPE_LABEL * 1.25;
        assert!(
            room >= line,
            "{segment:?} cuts a line of {line:?} at {text}"
        );
    }
}

/// The chosen segment is lighter than the track it stands in, in either look:
/// the kit's own mark, the window's ground, is darker than it in the dark one.
#[test]
fn a_chosen_segment_is_lighter_than_its_track() {
    use gpui::WindowAppearance;
    for look in [theme::Look::Light, theme::Look::Dark] {
        let palette = Palette::of(look, WindowAppearance::Light);
        let mut kit = gpui_kit::component::Theme::default();
        kit.apply_config(&Rc::new(theme::kit_theme(palette, px(18.), None)));
        let chosen = ui::segment_fill(true, &kit).unwrap_or(kit.background);
        let track = ui::segment_fill(false, &kit).unwrap_or(kit.tab_bar_segmented);
        assert_eq!(track, kit.tab_bar_segmented, "{look:?}");
        assert!(chosen.l > track.l, "{look:?}: {chosen:?} in {track:?}");
    }
}

/// A press on a segment leaves the keys where they were: what is typed next
/// still goes to the field, and is no key of the window's.
#[gpui::test]
fn a_choice_takes_no_keys_from_a_field(cx: &mut TestAppContext) {
    let field = cx.update(|cx| cx.focus_handle());
    let (held, seen) = (field.clone(), Rc::new(Cell::new(0)));
    let chosen = seen.clone();
    let cx = alone(cx, move |_, _, _| {
        let chosen = chosen.clone();
        div()
            .child(div().id("field").size(px(20.)).track_focus(&held))
            .child(ui::segmented(
                "views",
                &[("view list", "List", None), ("view board", "Board", None)],
                0,
                move |at, _, _| chosen.set(*at),
            ))
            .into_any_element()
    });
    cx.update(|window, cx| field.focus(window, cx));
    click_on(cx, "view board");
    assert_eq!(seen.get(), 1);
    assert!(cx.update(|window, _| field.is_focused(window)));
}

/// What is code wraps and is whole, and its button copies all of it; an
/// empty pane has its one button; a mark keeps to a lamp's room.
#[gpui::test]
fn code_is_copied_whole_and_an_empty_pane_has_its_button(cx: &mut TestAppContext) {
    let command = "yardr serve --home /Users/jo/.yardr --at 127.0.0.1:4780 ".repeat(3);
    let text = command.clone();
    let cx = alone(cx, move |palette, _, _| {
        let mark = |name: &'static str, shape| {
            ui::status_mark(shape, palette.ok, palette).debug_selector(move || name.to_string())
        };
        let empty = ui::empty_state(
            "nothing",
            div().into_any_element(),
            "Nothing Waits for You",
            "What a crew asks of you comes here.",
            Some(button_bezel("show", "Show Answered")),
            palette,
        );
        div()
            .w(px(300.))
            .child(ui::code_block("command", text.clone(), true, palette))
            .child(ui::setting_note("note", "All of it.", palette))
            .child(ui::group_heads(
                vec![("Group".into(), px(100.).into())],
                palette,
            ))
            .child(ui::focus_ring(div().id("ringed"), palette))
            .child(mark("dot", ui::MarkShape::Dot))
            .child(mark("ring", ui::MarkShape::Ring))
            .child(mark("triangle", ui::MarkShape::Triangle))
            .child(empty)
            .into_any_element()
    });
    let block = bounds_of(cx, "command");
    assert!(block.size.height > px(60.), "{block:?}");
    click_on(cx, "command copy");
    let kept = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(kept.as_deref(), Some(command.as_str()));
    let (empty, button) = (bounds_of(cx, "nothing"), bounds_of(cx, "show"));
    assert!(empty.size.width <= px(440.) && button.bottom() <= empty.bottom());
    reads_as_body(cx, "note");
    for name in ["dot", "ring", "triangle"] {
        assert_eq!(bounds_of(cx, name).size, gpui::size(px(8.), px(8.)));
    }
}

/// A list's row stands a control's height at the least, its words where the
/// column's head has its own, with the same room whether it is open or not.
#[gpui::test]
fn a_list_s_row_starts_its_words_at_the_head_s_inset(cx: &mut TestAppContext) {
    let cx = alone(cx, |palette, _, _| {
        let row = |id: &str, chosen| {
            chrome::row_shell(id.to_string(), chosen, palette).child(
                div()
                    .debug_selector({
                        let id = format!("{id} words");
                        move || id
                    })
                    .child("jo"),
            )
        };
        div()
            .w(px(288.))
            .text_size(gpui::rems(crate::theme::TYPE_LABEL))
            .child(row("open", true))
            .child(row("shut", false))
            .into_any_element()
    });
    for id in ["open", "shut"] {
        let row = bounds_of(cx, id);
        assert!(row.size.height >= px(32.), "{row:?}");
        assert_eq!((row.left(), row.right()), (px(8.), px(280.)));
        assert_eq!(
            bounds_of(cx, &format!("{id} words")).left(),
            px(metrics::HEAD_INSET)
        );
    }
}

/// What an entry of the Yard view's column says under its name stands on one
/// line, cut where it must be, and the row says it whole under the pointer.
#[gpui::test]
fn an_entry_s_count_line_is_whole(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let routes: Vec<_> = (0..12)
        .map(|n| json!({"id": format!("r-{n}"), "stage": "new", "group": "workers"}))
        .collect();
    yard.answer("Flows", &flows_board());
    yard.answer("Providers", &providers_answer(""));
    yard.answer("Groups", &groups_answer());
    yard.answer("Routes", &json!({ "result": routes }).to_string());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    wait(cx, "the routes", |cx| routes_of(&view, cx).is_some());
    click_on(cx, "agents tile");
    let count = "agents entry routing count";
    wait(cx, "the view", |cx| drawn(cx, count));
    let high = f32::from(bounds_of(cx, count).size.height);
    assert!(high < 2. * 11. * select::LEADING - 1., "{high}");
    assert_eq!(
        ui::key_tip_given("agents entry routing").as_deref(),
        Some("12 routes \u{b7} 2 depots \u{b7} 2 lines")
    );
    assert_eq!(ui::key_tip_given("agents entry connection"), None);
}
