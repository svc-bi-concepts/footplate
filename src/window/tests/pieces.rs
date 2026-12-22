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
