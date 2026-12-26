//! The Keyboard Shortcuts: a sheet over the window with every key in two
//! columns, those of the view that shows and those that answer everywhere,
//! and at its foot the switch of the key hints. The view's rows are
//! `keys.rs`'s and the others the command table's (`commands.rs`), so that
//! the sheet names a key as the menus do.

use gpui::FontWeight;
use gpui::{AnyElement, Context, Div, Window, div, prelude::*, px, rems};

use super::Footplate;
use super::chrome::KEY_HINTS_NAME;
use super::commands::{self, Listed};
use super::keys::{self, KeysView, Row};
use super::metrics::PANE_HEAD;
use super::motion;
use super::ui::{self, button_bezel, section_label, tip_of, tipped};
use super::views::View;
use super::words::capital;
use crate::theme::{Palette, TYPE_BODY, TYPE_TITLE};
use crate::titlebar;

/// How wide the sheet is, in rems of the text: 640 px at the usual size.
const WIDE: f32 = 40.;

/// The least width, in rems, that two columns of keys can be read in.
const TWO: f32 = 34.;

/// What the window keeps clear round the sheet, on each side.
const CLEAR: f32 = 16.;

/// Whether a sheet `width` pixels wide has the room for two columns, at a
/// text of `rem` pixels.
fn two_columns(width: f32, rem: f32) -> bool {
    width >= TWO * rem
}

/// What the window keeps clear over the sheet: as at its sides, and where a
/// Mac's traffic lights stand (`lights`) over a sheet that reaches as far
/// left as they do, the whole of the window's top line.
fn clear_top(lights: bool, width: f32, room: f32) -> f32 {
    let left = (room - width) / 2.;
    match lights && left < titlebar::CLEAR {
        true => PANE_HEAD,
        false => CLEAR,
    }
}

/// What the sheet's first column is read from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    pub view: KeysView,
    /// The bead drawer stands beside the view.
    pub drawer: bool,
    /// A card stands in the open conversation or on the bead's page.
    pub inline: bool,
    /// What the crew member of the conversation runs on can be switched.
    pub run: bool,
    /// An installed view has the pane's keys.
    pub plugin: bool,
    /// A depot's page has the pane's keys.
    pub depot: Option<super::depot::DepotKeys>,
}

/// The two columns: the keys of the view that shows, and the ones that answer
/// everywhere, less what the view has for its own.
pub(crate) fn columns(shown: Shown, mac: bool) -> (Vec<Row>, Vec<Row>) {
    let mut own = Vec::new();
    if shown.inline {
        own.extend(keys::inline_keys(mac));
    }
    if shown.plugin {
        own.extend(keys::line_view_keys(mac));
    }
    own.extend(keys::rows(shown.view, shown.drawer, mac));
    if shown.run {
        own.extend(keys::run_keys(mac));
    }
    own.extend(
        shown
            .depot
            .into_iter()
            .flat_map(super::depot::DepotKeys::rows)
            .map(|(keys, what)| keys::row(keys, what, mac)),
    );
    // The table's commands of this view, where no row has their key.
    for command in commands::TABLE {
        let here = matches!(command.listed, Listed::Views(views) if views.contains(&shown.view));
        if let (true, Some(key)) = (here && command.shown.on(mac), command.key) {
            let row = keys::row(key.on(mac), command.title, mac);
            if !names(&own, &row.code) {
                own.push(row);
            }
        }
    }
    let mut all = commands::everywhere(mac);
    all.retain(|row| !names(&own, &row.code));
    (own, all)
}

/// Whether one of `rows` has the key `code`, alone or among others.
fn names(rows: &[Row], code: &str) -> bool {
    let mut codes = rows.iter().flat_map(|row| row.code.split(" · "));
    codes.any(|at| at == code)
}

/// One column: its name, and a row for each key, the words where the eye
/// reads and the key at the far side, as a menu has them.
fn column(code: &str, title: &str, rows: Vec<Row>, palette: Palette) -> Div {
    let rows = rows.into_iter().map(|row| {
        let code = row.code;
        div()
            .debug_selector(move || format!("keys row {code}"))
            .flex()
            .flex_row()
            .items_start()
            .justify_between()
            .gap_4()
            .py(px(3.))
            .child(div().flex_1().min_w_0().child(capital(&row.what)))
            .child(
                div()
                    .flex_none()
                    .max_w(rems(11.))
                    .text_color(palette.faint)
                    .child(row.keys),
            )
    });
    div()
        .flex()
        .flex_col()
        .child(section_label(code, title, palette))
        .children(rows)
}

impl Footplate {
    /// What the sheet says of the view that shows.
    fn shortcuts_shown(&self) -> Shown {
        let view = self.keys_view();
        let drawer = self.drawer.is_some();
        let cards = matches!(
            view,
            KeysView::Conversation
                | KeysView::Yard
                | KeysView::Build
                | KeysView::Timetable
                | KeysView::Moves
        );
        Shown {
            view,
            drawer,
            depot: self.depot_hints(),
            inline: cards && !self.inline_cards.is_empty(),
            run: self.run_shown().is_some(),
            // The view's keys answer while no bead drawer stands beside it
            // (`line_view::CONTEXT`).
            plugin: view == KeysView::Timetable
                && matches!(self.rail_view(), View::Plugin(_))
                && !drawer,
        }
    }

    /// The Keyboard Shortcuts over the window. A press outside the sheet
    /// shuts it, as Esc, `?` again and its button do. A list longer than the
    /// window scrolls between the title and the foot, which stay in view.
    pub(crate) fn keys_layer(
        &self,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mac = self.means.apple;
        let (own, all) = columns(self.shortcuts_shown(), mac);
        let rem = f32::from(window.rem_size());
        let room = window.viewport_size();
        let width = (WIDE * rem).min(f32::from(room.width) - 2. * CLEAR);
        let two = two_columns(width, rem);
        let lights = self.means.titlebar.is_some();
        let top = clear_top(lights, width, room.width.into());
        let half = |column: Div| match two {
            true => column.flex_1().min_w_0(),
            false => column.w_full(),
        };
        let list = div()
            .id("keys list")
            .debug_selector(|| "keys list".to_string())
            .min_h_0()
            .overflow_y_scroll()
            .px_5()
            .pb_4()
            .flex()
            .when(two, |el| el.flex_row().items_start().gap_8())
            .when(!two, |el| el.flex_col())
            .child(half(column("keys view", "This View", own, palette)))
            .child(half(column("keys everywhere", "Everywhere", all, palette)));
        let hints = self.hints();
        let switch = ui::switch(
            "keys hints",
            hints,
            None,
            cx.listener(move |this, _: &bool, _, cx| this.key_hints_on(!hints, cx)),
        );
        let close = tipped(
            button_bezel("keys close", "Close"),
            "keys close",
            tip_of("Close", Some(keys::spell("escape", mac))),
        )
        .on_click(cx.listener(|this, _, _, cx| this.toggle_keys(cx)));
        let foot = div()
            .debug_selector(|| "keys foot".to_string())
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_5()
            .py_3()
            .border_t_1()
            .border_color(palette.line)
            .child(switch)
            .child(div().flex_1().min_w_0().child(KEY_HINTS_NAME))
            .child(close);
        let sheet = div()
            .id("keys card")
            .debug_selector(|| "keys card".to_string())
            .w(px(width))
            .max_h(px(f32::from(room.height) - top - CLEAR))
            .flex()
            .flex_col()
            .text_size(rems(TYPE_BODY))
            .on_click(|_, _, cx| cx.stop_propagation())
            // A press on the switch leaves the keys where they were: the
            // sheet only stands over what has them.
            .capture_any_mouse_down(|_, window, _| window.prevent_default())
            .child(
                div()
                    .flex_none()
                    .px_5()
                    .pt_4()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(commands::command(commands::Id::Shortcuts).title),
            )
            .child(list)
            .child(foot);
        let layer = div()
            .id("keys overlay")
            .debug_selector(|| "keys".to_string())
            // A click outside the sheet shuts it and is no click on what
            // stands under it.
            .block_mouse_except_scroll()
            .absolute()
            .inset_0()
            .pt(px(top))
            .pb(px(CLEAR))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_keys(cx)))
            .child(motion::enter(
                ui::floating(sheet, ui::Level::Sheet, palette),
                "keys card",
                motion::Kind::Drop,
                motion::Side::Below,
                cx,
            ));
        layer.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(view: KeysView) -> Shown {
        Shown {
            view,
            drawer: false,
            run: false,
            inline: false,
            plugin: false,
            depot: None,
        }
    }

    fn codes(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|row| row.code.as_str()).collect()
    }

    /// No key stands in both columns, on either system, and what a view has
    /// for its own is in the view's.
    #[test]
    fn a_key_stands_in_one_column() {
        for mac in [true, false] {
            for view in [KeysView::Card, KeysView::Conversation, KeysView::Timetable] {
                let (own, all) = columns(at(view), mac);
                for row in &all {
                    assert!(!names(&own, &row.code), "{view:?} {}", row.code);
                }
            }
            let undo = if mac { "cmd+z" } else { "ctrl+z" };
            let (own, all) = columns(at(KeysView::Card), mac);
            assert!(names(&own, undo) && !names(&all, undo));
            let (own, all) = columns(at(KeysView::Conversation), mac);
            assert!(!names(&own, undo) && names(&all, undo));
        }
    }

    /// The second column has the system's own keys: the Mac's, or the key of
    /// the menu the others have in place of a bar.
    #[test]
    fn everywhere_is_the_system_s() {
        let all = |mac| columns(at(KeysView::Settings), mac).1;
        let (mac, other) = (all(true), all(false));
        assert!(names(&mac, "ctrl+cmd+s") && names(&mac, "cmd+w"));
        assert!(!names(&mac, "f10") && !names(&mac, "ctrl+b"));
        assert!(names(&other, "f10") && names(&other, "ctrl+b"));
        assert!(!names(&other, "cmd+w"));
    }

    /// A command of a few views stands with those views' keys, once: where a
    /// row names its key among others it has no second.
    #[test]
    fn a_view_s_own_commands_stand_with_its_keys() {
        let (own, all) = columns(at(KeysView::DecideHistory), false);
        assert!(names(&own, "ctrl+f") && !names(&all, "ctrl+f"));
        let (own, _) = columns(at(KeysView::Conversation), false);
        let ends = codes(&own).into_iter().filter(|c| c.contains("ctrl+end"));
        assert_eq!(ends.count(), 1);
        let (own, _) = columns(at(KeysView::Conversation), true);
        assert!(names(&own, "cmd+↓") && names(&own, "cmd+end"));
    }

    /// The keys of a card in the conversation, and of an installed view, lead
    /// the view's.
    #[test]
    fn what_has_the_keys_first_is_said_first() {
        let shown = Shown {
            inline: true,
            ..at(KeysView::Conversation)
        };
        assert_eq!(codes(&columns(shown, false).0)[0], "F6 · shift+F6");
        let shown = Shown {
            plugin: true,
            ..at(KeysView::Timetable)
        };
        assert_eq!(codes(&columns(shown, false).0)[0], "← →");
    }

    /// Two columns at the usual text in the narrowest window, and one where
    /// the text is larger than the window has room for.
    #[test]
    fn the_columns_stand_side_by_side_where_they_can_be_read() {
        assert!(two_columns(624. - 32., 16.));
        assert!(two_columns(WIDE * 20., 20.));
        assert!(!two_columns(624. - 32., 20.));
    }

    /// The sheet never stands under a Mac's traffic lights, and where it is
    /// clear of them, or there are none, it has the same room all round.
    #[test]
    fn the_sheet_stands_clear_of_the_lights() {
        assert_eq!(clear_top(true, 592., 624.), PANE_HEAD);
        assert_eq!(clear_top(false, 592., 624.), CLEAR);
        assert_eq!(clear_top(true, 640., 1280.), CLEAR);
    }
}
