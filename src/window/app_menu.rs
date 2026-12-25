//! The window's own menu, on the systems that have no menu bar: a button at
//! the rail's top, and under it the rows a Mac has in its bar, from the one
//! table of commands (`commands.rs`), each with its key. A row acts as the
//! bar's item would: what had the keys before the menu has them again first.

use gpui::{AnyElement, Context, DismissEvent, Div, Entity, FocusHandle, Focusable};
use gpui::{SharedString, Subscription, WeakEntity, Window, div, prelude::*, px};
use gpui_kit::base::Align;
#[cfg(debug_assertions)]
use gpui_kit::base::actions::SelectDown;
use gpui_kit::component::IconName;
use gpui_kit::component::Selectable;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};

use super::Footplate;
use super::agents::kit_hang_aligned;
use super::chrome::{RailTop, rail_top};
use super::commands::{self, Bar, Id, Item, MenuSpec};
use super::keys;
use super::layer::Layer;
use super::metrics::PANE_HEAD;
use super::ui::{button_symbol, tip_of};

/// The menu's button, which it hangs from.
const BUTTON: &str = "rail menu";

/// The menu as the window keeps it.
#[derive(Default)]
pub(crate) struct AppMenu {
    open: Option<Open>,
    /// The press that is under way on the button found the menu open: the
    /// menu shuts as the press goes down, and the click must not open it
    /// again.
    shuts: bool,
}

struct Open {
    menu: Entity<PopupMenu>,
    /// What had the keys as the menu opened.
    back: FocusHandle,
    _shut: Subscription,
}

impl AppMenu {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }
}

/// The rows of the menu, for a bar: the application's own at the top level,
/// with the other menus between its settings and its last row. A menu inside
/// another stands after it, so that no menu is a third in from the button.
pub(crate) fn rows(bar: &Bar) -> Vec<Item> {
    let mut menus = commands::menu_bar(bar).into_iter();
    let mut own = menus.next().map(|menu| menu.items).unwrap_or_default();
    let last = own.iter().rposition(|item| *item == Item::Separator);
    let last = own.split_off(last.unwrap_or(own.len()));
    own.push(Item::Separator);
    for menu in menus {
        let (inner, mut items): (Vec<_>, Vec<_>) =
            (menu.items.into_iter()).partition(|item| matches!(item, Item::Sub(_)));
        // What stood round the menu that left may be two separators now.
        items.dedup_by(|a, b| *a == Item::Separator && *b == Item::Separator);
        own.push(Item::Sub(MenuSpec {
            name: menu.name,
            items,
        }));
        own.extend(inner);
    }
    own.extend(last);
    own
}

/// The title of a row and its key, as the menu draws them.
fn said(item: &Item, bar: &Bar) -> Option<(SharedString, Option<String>)> {
    let nth = |held: &str, n: usize| {
        (n < commands::NUMBERED).then(|| keys::spell(&format!("{held}-{}", n + 1), bar.mac))
    };
    Some(match item {
        Item::Row(id) => {
            let key = commands::command(*id).key;
            let key = key.map(|key| keys::spell(key.on(bar.mac), bar.mac));
            (commands::title(*id, bar), key)
        }
        Item::Yard(n) => (bar.yards[*n].clone().into(), nth("secondary", *n)),
        Item::Place(n) => (bar.places[*n].clone().into(), nth("alt-secondary", *n)),
        Item::Separator | Item::Sub(_) | Item::Services => return None,
    })
}

/// What a row is found by in a test.
fn code(item: &Item) -> String {
    match item {
        Item::Row(id) => format!("menu row {id:?}"),
        Item::Yard(n) => format!("menu row yard {n}"),
        Item::Place(n) => format!("menu row place {n}"),
        Item::Separator | Item::Sub(_) | Item::Services => String::new(),
    }
}

/// One row: its words, and at the far side its key, quieter in whatever
/// colour the row has under the pointer or where it takes no press.
fn drawn(code: String, title: SharedString, key: Option<String>) -> Div {
    div()
        .debug_selector(move || code.clone())
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .justify_between()
        .gap_8()
        .child(div().flex_none().child(title))
        .children(key.map(|key| div().flex_none().opacity(0.65).child(key)))
}

/// Whether each row can run, as it was before the menu had the keys.
type Can = Vec<(Id, bool)>;

fn fill(
    menu: PopupMenu,
    items: Vec<Item>,
    bar: &Bar,
    can: &Can,
    view: &WeakEntity<Footplate>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let runs = |id: Id| can.iter().any(|(of, can)| *of == id && *can);
    items.into_iter().fold(menu, |menu, item| {
        let Some((title, key)) = said(&item, bar) else {
            return match item {
                Item::Sub(sub) => {
                    let (bar, can, view) = (bar.clone(), can.clone(), view.clone());
                    // A menu higher than the window scrolls in it.
                    let high = window.viewport_size().height - px(16.);
                    menu.submenu(sub.name, window, cx, move |menu, window, cx| {
                        let menu = menu.scrollable(true).max_h(high);
                        fill(menu, sub.items.clone(), &bar, &can, &view, window, cx)
                    })
                }
                Item::Separator => menu.separator(),
                _ => menu,
            };
        };
        let (enabled, checked) = match item {
            Item::Row(id) => (runs(id), commands::checked(id, bar)),
            Item::Place(_) => (runs(Id::Places), false),
            _ => (true, false),
        };
        let (code, view, name) = (code(&item), view.clone(), title.clone());
        menu.item(
            PopupMenuItem::element(move |_, _| drawn(code.clone(), title.clone(), key.clone()))
                .accessibility_label(name)
                .disabled(!enabled)
                .checked(checked)
                .on_click(move |_, window, cx| {
                    let _ = view.update(cx, |this, cx| this.pick_app_menu(&item, window, cx));
                }),
        )
    })
}

impl Footplate {
    /// What stands at the rail's top, on the window's top line: nothing on a
    /// Mac, whose traffic lights the system draws there, and on the others
    /// the button of the window's menu. The first run, whose rail holds no
    /// tile, calls it too.
    pub(crate) fn rail_top_part(&self, cx: &mut Context<Self>) -> AnyElement {
        if rail_top(self.means.apple) == RailTop::Lights {
            return div().into_any_element();
        }
        let open = self.app_menu.open.as_ref();
        let key = commands::command(Id::OpenAppMenu).key;
        let key = key.map(|key| keys::spell(key.on(false), false));
        let button = button_symbol(BUTTON, IconName::Menu, tip_of("Menu", key))
            .selected(open.is_some())
            .on_click(cx.listener(|this, _, window, cx| {
                if !std::mem::take(&mut this.app_menu.shuts) {
                    this.toggle_app_menu(window, cx);
                }
            }));
        let control = div()
            .relative()
            .capture_any_mouse_down(cx.listener(|this, _, _, _| {
                this.app_menu.shuts = this.app_menu.is_open();
            }))
            .child(button);
        let list = open.map(|open| {
            div()
                .debug_selector(|| "rail menu list".to_string())
                .child(open.menu.clone())
        });
        div()
            // The band's hairline is within its height.
            .h(px(PANE_HEAD - 1.))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .child(kit_hang_aligned(
                control,
                BUTTON.to_string(),
                &self.panel_spots,
                list,
                Align::Start,
            ))
            .into_any_element()
    }

    /// Opens the window's menu, or shuts it again. Under a sheet that waits
    /// for an answer, and on a Mac, which has a bar, there is none.
    pub(crate) fn toggle_app_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.app_menu.is_open() {
            return self.shut_app_menu(window, cx);
        }
        let waits = self.stands(&[
            Layer::Keys,
            Layer::About,
            Layer::Feedback,
            Layer::Adding,
            Layer::DepotForm,
            Layer::NewGroup,
            Layer::Assign,
            Layer::Triage,
        ]);
        if waits || self.means.apple {
            return;
        }
        // Go to… is left first, so that the keys go back to what it had them of.
        self.shut_go_to(window, cx);
        self.drop_removals();
        let back = window.focused(cx).unwrap_or_else(|| self.focus.clone());
        let bar = self.bar(window, cx);
        let can: Can = (commands::TABLE.iter())
            .map(|command| (command.id, self.can(command.id, window, cx)))
            .collect();
        let view = cx.entity().downgrade();
        let menu = PopupMenu::build(window, cx, |menu, window, cx| {
            let menu = menu.action_context(back.clone());
            fill(menu, rows(&bar), &bar, &can, &view, window, cx)
        });
        let shut = cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.app_menu.open = None;
            cx.notify();
        });
        window.focus(&menu.focus_handle(cx), cx);
        self.app_menu.open = Some(Open {
            menu,
            back,
            _shut: shut,
        });
        cx.notify();
    }

    /// Shuts the menu, and gives the keys back where the menu has them.
    pub(crate) fn shut_app_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.app_menu.open.take() {
            if open.menu.focus_handle(cx).contains_focused(window, cx) {
                window.focus(&open.back, cx);
            }
            cx.notify();
        }
    }

    /// Does what a row says, with the keys where they were before the menu.
    fn pick_app_menu(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.app_menu.open.take() {
            window.focus(&open.back, cx);
        }
        match item {
            // A field has these for its own, and the window where none does.
            Item::Row(
                id @ (Id::EditUndo
                | Id::EditRedo
                | Id::EditCut
                | Id::EditCopy
                | Id::EditPaste
                | Id::EditSelectAll),
            ) => window.dispatch_action(commands::action(*id), cx),
            Item::Row(id) => self.perform(*id, window, cx),
            Item::Yard(n) => self.open_nth(*n, window, cx),
            Item::Place(n) => self.open_place(*n, window, cx),
            Item::Separator | Item::Sub(_) | Item::Services => {}
        }
        cx.notify();
    }

    /// The other-menu shot: the menu open under its button once the card
    /// shows, on its Card menu, as the arrows leave it. A debug build's
    /// alone.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_app_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let posed = std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("other-menu");
        if !posed || self.app_menu.is_open() || self.card().is_none() {
            return;
        }
        self.toggle_app_menu(window, cx);
        let Some(open) = self.app_menu.open.as_ref() else {
            return;
        };
        let menu = open.menu.focus_handle(cx);
        let bar = self.bar(window, cx);
        let rows = rows(&bar).into_iter().filter(|row| *row != Item::Separator);
        let card = |row: Item| matches!(row, Item::Sub(menu) if menu.name == "Card");
        let down = rows.map(card).position(|card| card).unwrap_or_default() + 1;
        cx.defer_in(window, move |_, window, cx| {
            for _ in 0..down {
                menu.dispatch_action(&SelectDown, window, cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(items: &[Item]) -> Vec<Item> {
        (items.iter())
            .flat_map(|item| match item {
                Item::Sub(menu) => flat(&menu.items),
                item => vec![item.clone()],
            })
            .collect()
    }

    /// The menu has every row the bar would have, none twice, two deep at the
    /// most, and no separator that separates nothing.
    #[test]
    fn the_menu_has_every_row_of_the_bar() {
        let bar = Bar {
            yards: vec!["home".into(), "plantime".into()],
            places: vec!["Crew".into(), "Decide".into(), "Lines".into()],
            feedback: true,
            ..Bar::first(false)
        };
        let rows = rows(&bar);
        let names: Vec<_> = (rows.iter())
            .filter_map(|item| match item {
                Item::Sub(menu) => Some(menu.name),
                _ => None,
            })
            .collect();
        assert_eq!(
            names,
            [
                "File",
                "Edit",
                "View",
                "Appearance",
                "Go",
                "Yard",
                "Card",
                "Help"
            ]
        );
        let all = commands::menu_bar(&bar);
        let of_bar: Vec<_> = all.iter().flat_map(|menu| flat(&menu.items)).collect();
        let sorted = |items: Vec<Item>| {
            let rows = items.iter().filter(|item| **item != Item::Separator);
            let mut said: Vec<_> = rows.map(code).collect();
            said.sort();
            said
        };
        assert_eq!(sorted(flat(&rows)), sorted(of_bar));
        assert_eq!(rows.first(), Some(&Item::Row(Id::OpenAbout)));
        assert_eq!(rows.last(), Some(&Item::Row(Id::Quit)));
        let menus = (rows.iter()).filter_map(|item| match item {
            Item::Sub(menu) => Some(&menu.items),
            _ => None,
        });
        for items in menus.chain([&rows]) {
            assert!(items.first() != Some(&Item::Separator));
            assert!(items.last() != Some(&Item::Separator));
            let twice = |two: &[Item]| two == [Item::Separator, Item::Separator];
            assert!(!items.windows(2).any(twice), "{items:?}");
        }
    }

    /// A row says its key as the system writes it, a letter's twin too.
    #[test]
    fn a_row_says_its_key() {
        let bar = Bar {
            yards: vec!["home".into()],
            ..Bar::first(false)
        };
        let key = |item| said(&item, &bar).and_then(|(_, key)| key);
        assert_eq!(key(Item::Row(Id::OpenSettings)).as_deref(), Some("Ctrl+,"));
        assert_eq!(key(Item::Row(Id::CardPutAside)).as_deref(), Some("X"));
        assert_eq!(key(Item::Yard(0)).as_deref(), Some("Ctrl+1"));
        assert_eq!(key(Item::Row(Id::OpenAbout)), None);
    }

    /// Hidden, the sidebar's row says what a press would do.
    #[test]
    fn the_sidebar_s_row_says_what_it_would_do() {
        let title = |hidden| {
            let bar = Bar {
                sidebar_hidden: hidden,
                ..Bar::first(false)
            };
            said(&Item::Row(Id::ToggleSidebar), &bar).map(|(title, _)| title.to_string())
        };
        assert_eq!(title(false).as_deref(), Some("Hide Sidebar"));
        assert_eq!(title(true).as_deref(), Some("Show Sidebar"));
    }
}
