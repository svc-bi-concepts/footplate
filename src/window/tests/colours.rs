//! Window tests of the palette and the measures as the window draws with
//! them.

use super::*;
use crate::theme::{TYPE_LABEL, TYPE_META};

/// The fills painted over the whole of `selector` in a frame drawn now, the
/// one that lies under the others first. A fill with nothing in it, which is
/// what a clear veil is, is none. gpui paints a rounded or an edged fill in
/// parts, each with the bounds of the whole, and masks it to the part: the
/// one that is read is the inside, under the middle of the top edge and
/// clear of every corner.
pub(super) fn fills(cx: &mut VisualTestContext, selector: &str) -> Vec<gpui::Background> {
    let at = bounds_of(cx, selector);
    let inside = gpui::point(at.center().x, at.top() + px(14.));
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let (at, inside) = (at.scale(scale), inside.scale(scale));
        let near = |a: gpui::ScaledPixels, b: gpui::ScaledPixels| (a.0 - b.0).abs() <= 1.;
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                near(quad.bounds.left(), at.left())
                    && near(quad.bounds.top(), at.top())
                    && near(quad.bounds.right(), at.right())
                    && near(quad.bounds.bottom(), at.bottom())
                    && quad.content_mask.bounds.contains(&inside)
            })
            .map(|quad| quad.background)
            .filter(|fill| !fill.is_transparent())
            .collect()
    })
}

/// The window's text at `text` pixels, as the settings leave it, and the rem
/// it makes.
fn text_set(view: &Entity<Footplate>, cx: &mut VisualTestContext, text: u8) -> f32 {
    view.update(cx, |v, cx| {
        let set = Settings {
            text,
            ..v.settings.clone()
        };
        v.set(set, cx)
    });
    cx.run_until_parked();
    f32::from(settings_of(view, cx).rem())
}

/// Checks that each of `selectors` is as wide as what is read is at `rem`,
/// in the middle of the pane of a window 1920 wide.
fn stand_in_the_column(cx: &mut VisualTestContext, rem: f32, selectors: &[&str]) {
    let rows = bounds_of(cx, "rows");
    let middle = f32::from(rows.right() + px(1920.)) / 2.;
    for selector in selectors {
        let at = bounds_now(cx, selector);
        let wide = f32::from(at.size.width);
        assert!(
            (wide - READING_WIDTH / 16. * rem).abs() <= 1.,
            "{selector} is {wide} wide at a rem of {rem}"
        );
        assert!(
            (f32::from(at.center().x) - middle).abs() <= 1.,
            "{selector} stands off the pane's middle, {middle}: {at:?}"
        );
    }
}

/// A yard with a mail of the yardmaster's and one of jo's own.
fn a_yard_with_two_mails(yard: &Yard) {
    a_yard_of_jo(yard);
    yard.answer(
        "Conversation",
        &json!({"result": [
            {"seq": 12, "at": "2026-10-13T09:30:00Z", "from": "yardmaster", "to": "jo", "text": "one", "read": true},
            {"seq": 14, "at": "2026-10-14T08:05:00Z", "from": "jo", "to": "yardmaster", "text": "three", "read": true},
        ]})
        .to_string(),
    );
}

/// A yard with an ask taller than the pane, on a bead with a body, so that
/// something stands under its card.
fn a_yard_with_a_long_ask(yard: &Yard) {
    a_yard_of_jo(yard);
    yard.answer("UserAsks", &long_asks());
    for (bead, ask) in [("yd-p1js", 31590), ("yardr-55a8", 31600)] {
        let mut read: Value = serde_json::from_str(&long_bead(bead, ask, "Which?")).unwrap();
        read["result"]["body"] = json!("What the work is.");
        yard.answer_for("Bead", "bead", bead, &read.to_string());
    }
}

/// Decide with the long ask's card open, its answer row pinned over it.
fn to_the_long_ask(view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    to_decisions(view, cx);
    wait(cx, "the card and its pinned foot", |cx| {
        drawn(cx, "decide open yd-p1js 31590")
            && drawn(cx, "decide activity")
            && pinned(view, cx)
            && drawn(cx, "decide pinned")
    });
}

/// Another's mail and the composer stand in the reading width, in the middle
/// of a wider pane. The width is the text's and not the screen's: it grows
/// with the text, so that a line holds as many words at every size.
#[gpui::test]
fn the_mail_stands_in_a_width_that_grows_with_the_text(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_two_mails(&yard);
    let (view, cx) = opened(&yard, &["one", "three"], cx);
    cx.simulate_resize(gpui::size(px(1920.), px(800.)));
    for text in [settings::TEXT, 18] {
        let rem = text_set(&view, cx, text);
        stand_in_the_column(cx, rem, &["composer"]);
        // The words and the gutter their acts stand in are the column.
        let (words, acts) = (bounds_now(cx, "text 12"), bounds_now(cx, "actions 12"));
        let line = bounds_now(cx, "composer");
        assert!(
            (words.left() - line.left()).abs() <= px(1.),
            "{words:?} {line:?}"
        );
        assert!(
            (acts.right() - line.right()).abs() <= px(1.),
            "{acts:?} {line:?}"
        );
    }
}

/// An open ask's card stands in the same width as the mail, and what stands
/// under it and the answer row pinned over it with it. A pane that has less
/// gives them all it has between its sides.
#[gpui::test]
fn an_ask_s_card_and_its_pinned_foot_stand_in_the_mail_s_width(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_a_long_ask(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1920.), px(800.)));
    let column = [
        "decide open yd-p1js 31590",
        "decide pinned column",
        "decide activity",
    ];
    for text in [settings::TEXT, 18] {
        let rem = text_set(&view, cx, text);
        to_the_long_ask(&view, cx);
        stand_in_the_column(cx, rem, &column);
    }
    text_set(&view, cx, settings::TEXT);
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    to_the_long_ask(&view, cx);
    let (rows, side) = (bounds_of(cx, "rows"), px(metrics::PANE_SIDE));
    for selector in column {
        let at = bounds_now(cx, selector);
        assert!(
            (at.left() - rows.right() - side).abs() <= px(1.)
                && (px(960.) - side - at.right()).abs() <= px(1.),
            "{selector} leaves the pane's sides: {at:?}"
        );
    }
}

/// A row of two lines is set alike in every list column: a name at the size
/// of a control's words over a smaller line, so that a name is never as small
/// as what stands under it and no list is set larger than the next.
#[gpui::test]
fn a_row_of_two_lines_is_set_alike_in_every_list(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_a_long_ask(&yard);
    yard.answer("Flows", &flows_panel());
    yard.answer("Providers", &providers_answer(""));
    yard.answer("Groups", &frame_groups_answer());
    yard.answer("Routes", &frame_routes_answer(json!([])));
    yard.answer("Pages", &page_rows());
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(1200.)));
    // The two lines, with the row's own room above and below them and its
    // edges.
    let rem = px(f32::from(settings_of(&view, cx).rem()));
    let [name, under] = [TYPE_LABEL, TYPE_META].map(|size| select::line_of(size).to_pixels(rem));
    assert!(name > under);
    let tall = f32::from(name + under) + 2. * (6. + 1.);
    let lists: [(&str, &[&str]); 4] = [
        (
            "rail chat",
            // The yardmaster's mark says all there is: one line.
            &["row assembly", "row clerk@north"],
        ),
        (
            "rail decisions",
            // The places under Access say all there is on one line.
            &["decide row yd-p1js 31590"],
        ),
        (
            "agents tile",
            &["agents entry groups", "agents entry routing"],
        ),
        ("pages tile", &["page row pg-new", "page row pg-old"]),
    ];
    for (tile, rows) in lists {
        click_on(cx, tile);
        for row in rows {
            wait(cx, row, |cx| drawn(cx, row));
            let at = bounds_of(cx, row).size.height;
            assert!(
                (f32::from(at) - tall).abs() <= 1.,
                "{row} is {at} high, not {tall}"
            );
        }
    }
    // Lines' places say one line each, alike; a flow under its depot says two
    // and stands as the rows above.
    click_on(cx, "rail timetable");
    wait(cx, "the depots", |cx| drawn(cx, "row yardr"));
    let one = bounds_of(cx, "row arrivals").size.height;
    assert!(f32::from(one) < tall - 8., "{one} beside {tall}");
    for row in ["row arrivals board", "row yardr"] {
        assert_eq!(bounds_of(cx, row).size.height, one, "{row}");
    }
    click_on(cx, "row yardr");
    wait(cx, "its flows", |cx| drawn(cx, "flow row yardr default"));
    let two = bounds_of(cx, "flow row yardr default").size.height;
    assert!((f32::from(two) - tall).abs() <= 1., "{two}, not {tall}");
}

/// The person's own message stands on a ground of its own, which is there
/// with no pointer near it, on every system.
#[gpui::test]
fn the_person_s_own_message_stands_on_its_bubble(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_two_mails(&yard);
    let (_, cx) = opened(&yard, &["one", "three"], cx);
    let mine = fills(cx, "bubble 14");
    assert_eq!(mine, [palette(cx).bubble().into()]);
}

/// An open ask's card stands on the pane's ground, and so does the answer row
/// pinned over it, which covers what scrolls under it.
#[gpui::test]
fn an_open_card_and_its_pinned_foot_stand_on_the_pane_s_ground(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_with_a_long_ask(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    to_the_long_ask(&view, cx);
    let ground = [palette(cx).ground.into()];
    // The card has no ground of its own: the pane's shows through.
    assert_eq!(fills(cx, "decide open yd-p1js 31590"), Vec::new());
    assert_eq!(fills(cx, "decide pinned"), ground);
}

/// The route whose menu is open is the chosen one, and stands on the chosen
/// row's ground while it is.
#[gpui::test]
fn a_route_with_its_menu_open_stands_as_the_chosen_row(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Providers", &providers_answer(""));
    yard.answer("Groups", &frame_groups_answer());
    yard.answer("Routes", &frame_routes_answer(json!([])));
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    wait(cx, "the reads", |cx| {
        groups_of(&view, cx).is_some() && routes_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    wait(cx, "the view", |cx| drawn(cx, "agents entry routing"));
    click_on(cx, "agents entry routing");
    wait(cx, "the routes", |cx| drawn(cx, "agents route r-2"));
    let palette = palette(cx);
    // At rest a row has the page's ground and no fill of its own.
    assert_eq!(fills(cx, "agents route r-2"), []);
    click_on(cx, "agents route r-2 menu");
    assert_eq!(fills(cx, "agents route r-2"), [palette.open.into()]);
}

/// The tile of the place that shows keeps the chosen fill while the pointer
/// is on it, on a Mac too, where nothing else shows under the pointer; a
/// tile that is not chosen takes the palette's veil, which is clear on a Mac.
#[gpui::test]
fn a_chosen_tile_keeps_its_fill_under_the_pointer(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let palette = palette(cx);
    let veil: Vec<gpui::Background> = match palette.hover.a > 0. {
        true => vec![palette.hover.into()],
        false => Vec::new(),
    };
    for tile in ["settings", "agents tile", "pages tile"] {
        // The fill stands in from the tile's edges.
        let fill = &format!("{tile} fill");
        assert_eq!(fills(cx, fill), Vec::new(), "{tile}, at rest");
        hover_on(cx, tile);
        assert_eq!(fills(cx, fill), veil, "{tile}, pointed at");
        click_on(cx, tile);
        assert!(view.update(cx, |v, _| v.sheet_open()), "{tile}");
        let lit = [palette.open.into()];
        assert_eq!(fills(cx, fill), lit, "{tile}, chosen and pointed at");
        // And under a press, which darkens it and never lets go of it. The
        // pointer leaves the tile before the button is up: no click.
        let (at, none) = (bounds_of(cx, tile).center(), gpui::Modifiers::default());
        cx.simulate_mouse_down(at, MouseButton::Left, none);
        let pressed = [crate::theme::veiled(palette.pressed, palette.open).into()];
        assert_eq!(fills(cx, fill), pressed, "{tile}, chosen and pressed");
        let off = gpui::point(px(400.), px(400.));
        cx.simulate_mouse_move(off, MouseButton::Left, none);
        cx.simulate_mouse_up(off, MouseButton::Left, none);
        cx.simulate_mouse_move(
            gpui::point(px(400.), px(400.)),
            None,
            gpui::Modifiers::default(),
        );
        assert_eq!(fills(cx, fill), lit, "{tile}, chosen");
    }
}

/// The row of the switcher that Return takes is lit in either look by the
/// shade of what floats, on which it is seen, and keeps it while the pointer
/// is on it. The row beside it has none.
#[gpui::test]
fn the_switcher_s_chosen_row_is_lit_as_what_floats_is(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let (yard, other) = (Yard::start(), Yard::start());
    a_yard_of_jo(&yard);
    a_second_yard_of_jo(&other);
    let env = env_on(&yard, &file);
    let second = listed("second home", &other, &file);
    let settings = Settings::read(&file).with_yard(None, second, Some(&file));
    settings.unwrap().write(&file).unwrap();
    let (view, cx) = opened_at(env, &file, cx);
    for look in [Look::Light, Look::Dark] {
        view.update(cx, |v, cx| v.look(look, cx));
        cx.simulate_keystrokes("secondary-y");
        let lit = [palette(cx).lit().into()];
        assert_eq!(fills(cx, "switch this machine"), lit, "{look:?}");
        assert_eq!(fills(cx, "switch second home"), [], "{look:?}");
        hover_on(cx, "switch this machine");
        assert_eq!(fills(cx, "switch this machine"), lit, "{look:?}, pointed");
        cx.simulate_keystrokes("down");
        assert_eq!(fills(cx, "switch second home"), lit, "{look:?}, walked to");
        cx.simulate_keystrokes("escape");
    }
}

/// Which of `rows` stand on the lit row's shade ([`Palette::lit`]) in a frame
/// drawn now. The kit's row is wider than the words in it that a selector
/// names, and its colours are whole bytes.
fn lit_of<'a>(cx: &mut VisualTestContext, rows: &[&'a str]) -> Vec<&'a str> {
    let lit = palette(cx).lit();
    let near = |a: f32, b: f32| (a - b).abs() <= 1.5 / 255.;
    let on = |cx: &mut VisualTestContext, row: &str| {
        let words = bounds_of(cx, row);
        cx.update(|window, _| {
            let at = words.scale(window.scale_factor());
            window.painted_quads().into_iter().any(|quad| {
                let fill = quad.background.as_solid().map(gpui::Rgba::from);
                quad.bounds.contains(&at.center())
                    && quad.bounds.size.height < at.size.height * 2.
                    && fill.is_some_and(|fill| {
                        near(fill.r, lit.r)
                            && near(fill.g, lit.g)
                            && near(fill.b, lit.b)
                            && near(fill.a, 1.)
                    })
            })
        })
    };
    (rows.iter().copied()).filter(|row| on(cx, row)).collect()
}

/// The one row of a menu that Return takes is lit by the shade of what
/// floats, in either look and whether a key or the pointer went to it, the
/// act that takes something away as any other. So is a Select's.
#[gpui::test]
fn the_row_return_takes_is_lit_in_a_menu_and_in_a_select(cx: &mut TestAppContext) {
    let yard = super::menus_at::a_yard_of_bands();
    let band = "agents route r-2";
    let (view, cx) = super::menus_at::on_the_page(&yard, "routing", band, cx);
    let rows = [
        "agents route r-2 menu group",
        "agents route r-2 menu copy",
        "agents route r-2 menu edit",
        "agents route r-2 menu delete",
    ];
    for look in [Look::Light, Look::Dark] {
        view.update(cx, |v, cx| v.look(look, cx));
        click_on(cx, "agents entry routing");
        click_on(cx, "agents route r-2 menu");
        assert_eq!(lit_of(cx, &rows), [""; 0], "{look:?}, as it opens");
        for row in rows {
            cx.simulate_keystrokes("down");
            assert_eq!(lit_of(cx, &rows), [row], "{look:?}, walked to");
        }
        for row in rows {
            hover_on(cx, row);
            assert_eq!(lit_of(cx, &rows), [row], "{look:?}, pointed at");
        }
        cx.simulate_keystrokes("escape");

        click_on(cx, "agents entry groups");
        click_on(cx, "agents group builders menu");
        click_on(cx, "agents group builders menu edit");
        click_on(cx, "agents edit model");
        // It opens on the model the group has, and ↓ goes to the next.
        let (choices, chosen) = view
            .read_with(cx, |v, cx| v.group_pick_choices(agents::Pick::Model, cx))
            .unwrap();
        let rows: Vec<String> = (choices.iter())
            .map(|choice| match choice.is_empty() {
                true => "agents edit model pick default".to_string(),
                false => format!("agents edit model pick {choice}"),
            })
            .collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let at = choices.iter().position(|choice| *choice == chosen).unwrap();
        assert_eq!(lit_of(cx, &rows), [rows[at]], "{look:?}, as it opens");
        cx.simulate_keystrokes("down");
        assert_eq!(lit_of(cx, &rows), [rows[at + 1]], "{look:?}, walked to");
        cx.simulate_keystrokes("escape escape");
        assert!(!drawn(cx, "agents group builders edit"));
    }
}

/// The veils of the pointer and of a press are drawn over what a thing
/// stands on while it is pointed at or pressed, and are never the ground it
/// rests on: on a Mac the first is clear, and what rested on it would stand
/// on nothing. Each source that names one names it inside the call that says
/// for which state.
#[test]
fn a_veil_is_never_what_a_thing_rests_on() {
    /// The names of the calls `text` ends inside of, the innermost first:
    /// `row.hover(|style| style.bg(` is inside `bg` and `hover`.
    fn calls(text: &str) -> Vec<&str> {
        let (mut names, mut shut) = (Vec::new(), 0);
        for (at, c) in text.char_indices().rev() {
            match c {
                ')' => shut += 1,
                '(' if shut > 0 => shut -= 1,
                '(' => {
                    let from = text[..at]
                        .rfind(|c: char| !c.is_alphanumeric() && c != '_')
                        .map_or(0, |before| before + 1);
                    names.push(&text[from..at]);
                }
                // A statement or an item begins here: nothing before it
                // holds what is after it.
                ';' if shut == 0 => break,
                _ => (),
            }
        }
        names
    }
    let state = |text: &str| {
        let states = ["hover", "active", "group_hover", "group_active"];
        calls(text).iter().any(|call| states.contains(call))
    };
    assert!(state("row.when(on, |el| el).hover(|style| style.bg("));
    assert!(state("row.hover(|style| {\n    style\n        .bg(veiled("));
    assert!(!state("row.hover(|style| style.bg(open)).bg("));
    assert!(!state("let row = row.hover(|style| style); row.bg("));
    // The quiet tag beside a provider is an outline of the kit's, which draws
    // no ground whatever it is given.
    let outline = |text: &str| calls(text).first() == Some(&"custom");
    assert!(outline("let tag = Tag::custom("));

    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window");
    let mut rests = Vec::new();
    let mut read = 0;
    let within = |dir: &std::path::Path| {
        std::fs::read_dir(dir)
            .expect("a folder of sources lists")
            .map(|entry| entry.expect("an entry reads").path())
            .filter(|path| path.extension().is_some_and(|e| e == "rs"))
            .collect::<Vec<_>>()
    };
    for path in [within(&src), within(&src.join("build"))].concat() {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).expect("a source reads");
        let text = text.split("\n#[cfg(test)]\nmod tests").next().unwrap();
        for veil in ["palette.hover", "palette.pressed"] {
            for (at, _) in text.match_indices(veil) {
                read += 1;
                if !state(&text[..at]) && !outline(&text[..at]) {
                    let line = text[..at].matches('\n').count() + 1;
                    rests.push((file.clone(), line));
                }
            }
        }
    }
    assert!(read > 10, "the walk read {read} veils");
    assert!(rests.is_empty(), "a veil is the ground at {rests:?}");
}
