//! Go to… (⌘K): one field over the window, and under it every place the
//! window has: the rail's places, the asks that wait, the crew, the lines'
//! flows, the other yards, the Yard view's pages and the settings' sections.
//! What is typed narrows the rows, the arrows walk them, Return goes and Esc
//! shuts it. A row opens what a press elsewhere opens and does nothing of
//! its own: one of an ask opens its card and answers nothing. Which rows
//! what is typed leaves, and in which order, are plain functions.

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, MouseButton, Rgba, ScrollHandle,
    Subscription, Window, deferred, div, prelude::*, px, relative, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;

use super::Footplate;
use super::chrome::{YARD_LOG, YOUR_NOTES};
use super::commands::{self, Bar, Id};
use super::decide::DecideSection;
use super::metrics::{FORM_WIDTH, LIST_INSET, PANE_HEAD, RAIL_GLYPH};
use super::motion;
use super::ui::{self, Level};
use super::views::View;
use super::yard::YardEntry;
use crate::model::{Mode, Selected};
use crate::names;
use crate::settings::Section;
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META, TYPE_TITLE};

/// The name of the root's key context while the sheet stands: the arrows,
/// Tab and Esc are its own, and every letter is the field's.
pub(crate) const CONTEXT: &str = "FootplateGoTo";

/// How wide the sheet is, in pixels, where the window has the room: a form's
/// width.
const WIDE: f32 = FORM_WIDTH;
/// The least room between the sheet and the window's edges.
const MARGIN: f32 = 16.;
/// How high the sheet grows, in pixels: the field and about ten rows. More
/// rows than that scroll.
const HIGH: f32 = 400.;

/// How long after a key another is still the same one held down, where its
/// release was not heard: longer than any system waits to repeat a key.
const HELD: Duration = Duration::from_secs(2);

/// What a row is of. The rows stand in this order, each kind under its head
/// while nothing is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Place,
    Ask,
    Defaulting,
    RanOut,
    Crew,
    Line,
    OtherYard,
    Yard,
    Settings,
}

impl Kind {
    /// The head over the rows: none over the rail's places, which begin the
    /// list and are named as the rail names them.
    fn head(self) -> Option<&'static str> {
        Some(match self {
            Kind::Place => return None,
            Kind::Ask => "Waiting for You",
            Kind::Defaulting => "Will Take Their Default",
            Kind::RanOut => "Ran Out",
            Kind::Crew => "Crew",
            Kind::Line => "Lines",
            Kind::OtherYard => "Switch Yard",
            Kind::Yard => "Yard",
            Kind::Settings => "Settings",
        })
    }

    /// Where a row leads, beside it while its head is not drawn.
    fn place(self) -> &'static str {
        match self {
            Kind::Place => "",
            Kind::Ask | Kind::Defaulting | Kind::RanOut => "Decide",
            kind => kind.head().unwrap_or_default(),
        }
    }
}

/// What a row opens: a command of the table, or what a press on a row or a
/// tile elsewhere selects.
#[derive(Clone, Debug, PartialEq)]
enum To {
    Work,
    View(View),
    Pages,
    Yard,
    Settings,
    Command(Id),
    Section(Section),
    /// Another yard, by its name.
    Switch(String),
    Select(Selected),
    Ask {
        bead: String,
        ask: u64,
    },
}

/// A row: what it is of, its title, the quiet words that tell it from
/// another of the same title, and where it goes.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    kind: Kind,
    title: String,
    quiet: String,
    /// Its title by its ids, where that is another: found by what is typed
    /// too, and said under the pointer.
    id: String,
    to: To,
}

/// The sheet while it stands.
pub(crate) struct GoTo {
    field: Entity<InputState>,
    /// Every row there is to go to, as the sheet opened: nothing moves under
    /// the person's hand while they type.
    all: Vec<Row>,
    /// Those that what is typed leaves, by their place in `all`.
    shown: Vec<usize>,
    /// Whether anything is typed.
    typed: bool,
    /// The chosen one, by its place in `shown`.
    at: usize,
    scroll: ScrollHandle,
    /// What had the keys, which it has again where the sheet is left.
    was: Option<FocusHandle>,
    /// What the window showed as the sheet opened.
    over: Over,
    _typed: Subscription,
}

/// What stands behind the sheet, as far as it changes only by an act of the
/// person's: a key of the window's that changes it (the settings', a yard's)
/// leaves the sheet with it.
#[derive(Clone, Debug, PartialEq)]
struct Over {
    yard: String,
    mode: Mode,
    entry: YardEntry,
    section: Section,
    sheets: [bool; 3],
    layers: [bool; 3],
}

/// The words of `text`, small letters alone, without what stands between.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether `typed` is made of the first letters of `words`, one word after
/// another and each by one letter or more: `ag` or `agr` of Agent Groups.
fn initials(typed: &[char], words: &[String]) -> bool {
    let Some((word, rest)) = words.split_first() else {
        return typed.is_empty();
    };
    if typed.is_empty() {
        return true;
    }
    (word.chars().zip(typed))
        .take_while(|(letter, typed)| letter == *typed)
        .enumerate()
        .any(|(n, _)| initials(&typed[n + 1..], rest))
}

/// How well what is typed names a row, best first, or none where it does
/// not: its title begins so; words of the title begin so, in their order;
/// the title's initials are it; it stands inside the title; or it names the
/// quiet words, or the place the row leads to.
fn rank(title: &str, others: &[&str], typed: &str) -> Option<u8> {
    let typed = typed.trim().to_lowercase();
    let asked = words(&typed);
    let begin = |text: &str| {
        let mut words = words(text).into_iter();
        !asked.is_empty() && (asked.iter()).all(|a| words.any(|word| word.starts_with(a.as_str())))
    };
    let lower = title.to_lowercase();
    let letters: Vec<char> = typed.chars().collect();
    match () {
        _ if lower.starts_with(&typed) => Some(0),
        _ if begin(title) => Some(1),
        _ if initials(&letters, &words(title)) => Some(2),
        _ if lower.contains(&typed) => Some(3),
        _ if others.iter().any(|other| begin(other)) => Some(4),
        _ => None,
    }
}

/// The rows that what is typed leaves, by their place in `rows`: all of them
/// in their order where nothing is, else the best first, those that are as
/// good in their order.
fn matching(rows: &[Row], typed: &str) -> Vec<usize> {
    if typed.trim().is_empty() {
        return (0..rows.len()).collect();
    }
    let mut found: Vec<(u8, usize)> = (rows.iter().enumerate())
        .filter_map(|(n, row)| {
            let others = [row.quiet.as_str(), row.kind.place(), row.id.as_str()];
            Some((rank(&row.title, &others, typed)?, n))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, n)| n).collect()
}

/// Where the sheet stands in a window `wide` by `high` pixels: how wide it
/// is, how far from the top, and how high it may grow. A third of the way
/// down, or higher up where that would leave it no room for its rows, but
/// under the window's top line.
fn spot(wide: f32, high: f32) -> (f32, f32, f32) {
    let width = WIDE.min(wide - 2. * MARGIN);
    let top = (high / 3.).min(high - MARGIN - HIGH).max(PANE_HEAD + 8.);
    (width, top, HIGH.min(high - MARGIN - top))
}

/// The glyph of the place a row leads to, or the mark of another yard.
fn glyph(row: &Row, ink: Rgba, palette: Palette) -> AnyElement {
    let mode = |mode| match mode {
        Mode::Chat => ui::lamp_glyph(ink).into_any_element(),
        Mode::Decisions => ui::semaphore_glyph(ink).into_any_element(),
        Mode::Timetable => ui::track_glyph(ink).into_any_element(),
    };
    match &row.to {
        To::View(View::Mode(place)) => mode(*place),
        To::View(View::Plugin(plugin)) if plugin.icon == "cabin" => {
            ui::signalbox_glyph(ink).into_any_element()
        }
        To::View(View::Plugin(_)) => mode(Mode::Timetable),
        To::Work => ui::work_glyph(ink).into_any_element(),
        To::Pages => ui::file_glyph(RAIL_GLYPH, ink).into_any_element(),
        To::Yard | To::Command(_) => ui::yard_glyph(ink).into_any_element(),
        To::Settings | To::Section(_) => ui::gear_glyph(ink).into_any_element(),
        To::Switch(name) => ui::yard_mark(name, palette).into_any_element(),
        To::Select(Selected::Conversation(_) | Selected::Yard) => mode(Mode::Chat),
        To::Select(_) => mode(Mode::Timetable),
        To::Ask { .. } => mode(Mode::Decisions),
    }
}

impl Footplate {
    /// Opens the sheet over whatever shows, with the keys in its field, or
    /// shuts it where it stands.
    pub(crate) fn toggle_go_to(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.going.is_some() {
            return self.shut_go_to(window, cx);
        }
        // One thing floats over the window at a time.
        self.show_keys = false;
        self.usage_open = false;
        // A menu that is open gives the keys back first: they are not to go to
        // it again once the sheet is left.
        self.shut_menu();
        self.drop_menu(window, cx);
        self.shut_app_menu(window, cx);
        self.page_keys_back();
        let was = window.focused(cx);
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Go to…"));
        let typed = cx.subscribe_in(
            &field,
            window,
            |this, field, event, window, cx| match event {
                InputEvent::Change => {
                    let typed = field.read(cx).value().to_string();
                    this.go_to_typed(&typed, cx);
                }
                InputEvent::PressEnter {
                    secondary: false, ..
                } => {
                    let at = this.going.as_ref().map_or(0, |going| going.at);
                    this.go_to(at, window, cx);
                    if this.going.is_none() {
                        this.hold_key(cx);
                    }
                }
                _ => {}
            },
        );
        window.focus(&field.focus_handle(cx), cx);
        let all = self.places_to_go(window, cx);
        self.going = Some(GoTo {
            field,
            shown: (0..all.len()).collect(),
            all,
            typed: false,
            at: 0,
            scroll: ScrollHandle::new(),
            was,
            over: self.over(),
            _typed: typed,
        });
        cx.notify();
    }

    /// Shuts the sheet, and what had the keys has them again.
    pub(crate) fn shut_go_to(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(going) = self.going.take() else {
            return;
        };
        if going.field.focus_handle(cx).is_focused(window) {
            window.focus(going.was.as_ref().unwrap_or(&self.focus), cx);
        }
        cx.notify();
    }

    /// At the start of each frame: the sheet goes with what it stood over,
    /// where a key of the window's took the person elsewhere from under it.
    pub(crate) fn sync_go_to(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(debug_assertions)]
        self.shot_go_to(window, cx);
        let moved = (self.going.as_ref()).is_some_and(|going| going.over != self.over());
        if moved || (self.going.is_some() && !self.goes(window, cx)) {
            self.shut_go_to(window, cx);
        }
    }

    /// Stands the sheet for the pictures of it, once the yard was read: a
    /// debug build's alone.
    #[cfg(debug_assertions)]
    fn shot_go_to(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
        if !matches!(state.as_str(), "quick" | "quick-typed")
            || self.going.is_some()
            || self.bead_in_view().is_none()
        {
            return;
        }
        self.toggle_go_to(window, cx);
        if let Some(field) = self.going.as_ref().map(|going| going.field.clone())
            && state == "quick-typed"
        {
            field.update(cx, |field, cx| field.set_value("ag", window, cx));
            self.go_to_typed("ag", cx);
        }
    }

    fn goes(&self, window: &Window, cx: &App) -> bool {
        self.can(Id::GoTo, window, cx)
    }

    fn over(&self) -> Over {
        Over {
            yard: self.yard.clone(),
            mode: self.mode(),
            entry: self.agents_entry,
            section: self.settings.section,
            sheets: [self.settings_open, self.agents_shown(), self.pages_shown()],
            layers: [
                self.show_keys,
                self.about.is_some(),
                self.feedback.is_some(),
            ],
        }
    }

    /// The rows go by what is typed, from the best of them.
    fn go_to_typed(&mut self, typed: &str, cx: &mut Context<Self>) {
        if let Some(going) = &mut self.going {
            going.shown = matching(&going.all, typed);
            going.typed = !typed.trim().is_empty();
            going.at = 0;
            going.scroll.scroll_to_item(0);
        }
        cx.notify();
    }

    /// Walks the rows by `by`, and stops at either end.
    pub(crate) fn step_go_to(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(going) = &mut self.going else {
            return;
        };
        let last = going.shown.len().saturating_sub(1);
        going.at = going.at.saturating_add_signed(by).min(last);
        // The first row's head comes back into view with it.
        let child = match going.at {
            0 => 0,
            at => going
                .children()
                .iter()
                .position(|c| *c == Some(at))
                .unwrap_or(0),
        };
        going.scroll.scroll_to_item(child);
        cx.notify();
    }

    /// Goes to the row at `at` of those shown: the sheet shuts, and the row
    /// does what a press on the tile, the row or the menu's item does.
    fn go_to(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(to) = (self.going.as_ref())
            .and_then(|going| going.shown.get(at).map(|n| going.all[*n].to.clone()))
        else {
            return;
        };
        self.shut_go_to(window, cx);
        // These may take away the field that had the keys: the window has
        // them, as after a press on their row.
        if matches!(to, To::Ask { .. } | To::Command(_) | To::Section(_)) {
            window.focus(&self.focus, cx);
        }
        match to {
            To::Work => self.show_work(window, cx),
            To::View(view) => self.show_view(view, window, cx),
            To::Pages if self.pages_shown() => {}
            To::Pages => self.toggle_pages(window, cx),
            To::Yard if self.agents_shown() => {}
            To::Yard => self.toggle_agents(window, cx),
            To::Settings if self.settings_open => {}
            To::Settings => self.toggle_settings(window, cx),
            To::Command(id) => self.perform(id, window, cx),
            To::Section(section) => {
                if !self.settings_open {
                    self.toggle_settings(window, cx);
                }
                self.pick_section(section, cx);
            }
            To::Switch(name) => self.switch_to(&name, window, cx),
            To::Select(row) => {
                // A flow opens in Lines, whichever view of the lines showed.
                if matches!(row, Selected::Flow(..)) {
                    self.set_mode(Mode::Timetable, window, cx);
                }
                self.select(row, window, cx);
            }
            To::Ask { bead, ask } => {
                self.set_mode(Mode::Decisions, window, cx);
                self.decide_section = DecideSection::Waiting;
                // One that was answered meanwhile has no card: Decide shows.
                let card = self.model.as_ref().and_then(|model| {
                    (model.decide_cards().into_iter())
                        .find(|card| card.bead == bead && card.ask == Some(ask))
                });
                if let Some(card) = card {
                    self.open_decide(card, cx);
                    self.row_to.set(true);
                }
            }
        }
    }

    /// The key that is down did its work and does no more while it stays
    /// down: a system repeats a held key, and the next one would answer the
    /// card it opened, or the one that opened by itself under it, or send what
    /// stands in the line. Its release ends it ([`Footplate::key_released`]),
    /// as another key does.
    pub(crate) fn hold_key(&mut self, cx: &mut Context<Self>) {
        let Some(held) = self.key_down.clone() else {
            return;
        };
        let last = Cell::new(Some(Instant::now()));
        let key = held.clone();
        let keeps = cx.intercept_keystrokes(move |event, _, cx| {
            let now = Instant::now();
            let again =
                event.keystroke.key == key.key && event.keystroke.modifiers == key.modifiers;
            last.set((last.get()).filter(|last| again && now - *last < HELD));
            if last.get().is_some() {
                last.set(Some(now));
                cx.stop_propagation();
            }
        });
        self.key_held = Some((held, keeps));
    }

    /// `key` was let go, or with none a modifier was: what was held of it is
    /// over.
    pub(crate) fn key_released(&mut self, key: Option<&str>) {
        let over = |down: &gpui::Keystroke| match key {
            Some(key) => down.key == key,
            None => down.modifiers.modified(),
        };
        self.key_down.take_if(|down| over(down));
        self.key_held.take_if(|(held, _)| over(held));
    }

    /// Every row there is to go to now, in the order they stand.
    fn places_to_go(&self, window: &Window, cx: &App) -> Vec<Row> {
        let row = |kind, title: &str, quiet: &str, to| Row {
            kind,
            title: title.to_string(),
            quiet: quiet.to_string(),
            id: String::new(),
            to,
        };
        let mut rows = Vec::new();
        if self.model.is_some() {
            rows.push(row(Kind::Place, "Work", "", To::Work));
        }
        for view in self.plugin_rail() {
            rows.push(row(Kind::Place, view.label(), "", To::View(view.clone())));
        }
        if self.pages_open_here() {
            rows.push(row(Kind::Place, "Pages", "", To::Pages));
        }
        if self.yard_open() {
            rows.push(row(Kind::Place, "Yard", "", To::Yard));
        }
        rows.push(row(Kind::Place, "Settings", "", To::Settings));
        if let Some(model) = &self.model {
            for card in model.decide_cards() {
                let Some(ask) = card.ask else { continue };
                let kind = match (card.ran_out, card.defaults()) {
                    (true, _) => Kind::RanOut,
                    (false, true) => Kind::Defaulting,
                    (false, false) => Kind::Ask,
                };
                let bead = card.bead.clone();
                rows.push(row(kind, &card.head, &card.depot, To::Ask { bead, ask }));
            }
            for person in model.rows() {
                let quiet = match person.name == model.me() {
                    true => YOUR_NOTES,
                    false => "",
                };
                let to = To::Select(Selected::Conversation(person.name.clone()));
                rows.push(row(Kind::Crew, &person.name, quiet, to));
            }
            rows.push(row(Kind::Crew, YARD_LOG, "", To::Select(Selected::Yard)));
            for depot in model.depots() {
                for flow in &depot.flows {
                    let name = format!("{} › {}", depot.name, Self::flow_shown(depot, flow));
                    let id = match names::flow(&flow.name) == flow.name {
                        true => String::new(),
                        false => format!("{} › {}", depot.name, Self::flow_label(depot, flow)),
                    };
                    let flow = (flow.name.clone(), flow.flow_type.clone());
                    let to = Selected::Flow(depot.name.clone(), flow.0, flow.1);
                    let row = row(Kind::Line, &name, "", To::Select(to));
                    rows.push(Row { id, ..row });
                }
            }
        }
        if self.env.yard.is_none() {
            let others = self.settings.yards.iter().filter(|y| y.name != self.yard);
            for yard in others {
                let to = To::Switch(yard.name.clone());
                rows.push(row(Kind::OtherYard, &yard.title(), "", to));
            }
        }
        let bar = Bar::first(self.means.apple);
        for id in [
            Id::OpenProviders,
            Id::OpenGroups,
            Id::OpenRouting,
            Id::OpenAgentsYou,
            Id::OpenTeammates,
            Id::OpenGrants,
            Id::OpenPairing,
            Id::OpenEdge,
            Id::OpenDepots,
            Id::OpenConnection,
            Id::OpenTelemetry,
            Id::OpenStartAtLogin,
        ] {
            if self.can(id, window, cx) {
                let title = commands::title(id, &bar);
                rows.push(row(Kind::Yard, &title, "", To::Command(id)));
            }
        }
        for section in Section::ALL {
            let to = To::Section(section);
            rows.push(row(Kind::Settings, section.title(), "", to));
        }
        rows
    }

    /// The sheet over the window: a press beside it shuts it, and is no
    /// press on what stands under it.
    pub(crate) fn go_to_layer(
        &self,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let going = self.going.as_ref()?;
        let room = window.viewport_size();
        let (width, top, high) = spot(room.width.into(), room.height.into());
        let field = div()
            .flex_none()
            .min_h(px(PANE_HEAD))
            .px_4()
            .flex()
            .items_center()
            .gap_2()
            .text_size(rems(TYPE_TITLE))
            .child(
                Icon::new(IconName::Search)
                    .size(rems(1.))
                    .text_color(palette.faint),
            )
            .child(
                div()
                    .debug_selector(|| "go field".to_string())
                    .flex_1()
                    .min_w_0()
                    .child(ui::input(&going.field).appearance(false).px_0()),
            );
        let list = match going.shown.is_empty() {
            true => div()
                .debug_selector(|| "go none".to_string())
                .px_4()
                .py_3()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child("No Matches")
                .into_any_element(),
            false => {
                let rows = div()
                    .id("go rows")
                    .debug_selector(|| "go rows".to_string())
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&going.scroll)
                    .py(px(6.))
                    .children(going.children().into_iter().enumerate().map(|(n, child)| {
                        match child {
                            Some(at) => self.go_row(going, at, palette, cx),
                            // A head stands over the row that follows it.
                            None => go_head(going, n, palette),
                        }
                    }));
                // As high as its rows, up to what the sheet leaves it.
                div()
                    .relative()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(rows)
                    .vertical_scrollbar(&going.scroll)
                    .into_any_element()
            }
        };
        let sheet = ui::floating(div(), Level::Sheet, palette)
            .id("go to")
            .debug_selector(|| "go to".to_string())
            .w(px(width))
            .max_h(px(high))
            .overflow_hidden()
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(field)
            .child(div().flex_none().h(px(1.)).w_full().bg(palette.line))
            .child(list);
        let sheet = motion::enter(sheet, "go to", motion::Kind::Drop, motion::Side::Below, cx);
        let layer = div()
            .id("go to overlay")
            .debug_selector(|| "go to overlay".to_string())
            .absolute()
            .top_0()
            .left_0()
            .w(room.width)
            .h(room.height)
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    this.shut_go_to(window, cx);
                }),
            )
            .flex()
            .flex_col()
            .items_center()
            .pt(px(top))
            .child(sheet);
        // Over what hangs from a control of the pane, a panel that is open
        // under the sheet and stays.
        Some(deferred(layer).with_priority(1).into_any_element())
    }

    /// One row: the glyph of the place it leads to, its title, and at the
    /// trailing edge the words that tell it from another.
    fn go_row(
        &self,
        going: &GoTo,
        at: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = &going.all[going.shown[at]];
        let quiet = match going.typed {
            false => row.quiet.clone(),
            true => [row.kind.place(), &row.quiet]
                .into_iter()
                .filter(|words| !words.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
        };
        let id = match row.id.is_empty() {
            true => &row.title,
            false => &row.id,
        };
        let selector = format!("go row {id}");
        let shell = super::chrome::row_shell(selector.clone(), at == going.at, palette)
            .flex_none()
            .py_0()
            .when(at == going.at, |el| {
                el.child(
                    div()
                        .absolute()
                        .size_0()
                        .debug_selector(|| "go chosen".to_string()),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| this.go_to(at, window, cx)))
            .child(
                div()
                    .flex_none()
                    .w(px(RAIL_GLYPH))
                    .flex()
                    .justify_center()
                    .child(glyph(row, palette.faint, palette)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_LABEL))
                    .child(row.title.clone()),
            )
            .when(!quiet.is_empty(), |el| {
                el.child(
                    div()
                        .flex_none()
                        .max_w(relative(0.4))
                        .truncate()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(quiet),
                )
            });
        let shell = match names::real(&row.title, id) {
            Some(real) => ui::tipped_row(shell, &selector, ui::tip_words(real)),
            None => shell,
        };
        // Two rows may have one title: each is known by its place.
        div().id(("go place", at)).child(shell).into_any_element()
    }
}

/// The head over the row that follows place `n` of the list's children.
fn go_head(going: &GoTo, n: usize, palette: Palette) -> AnyElement {
    let kind =
        (going.children().get(n + 1).copied().flatten()).map(|at| going.all[going.shown[at]].kind);
    let head = kind.and_then(Kind::head).unwrap_or_default();
    div()
        .px(px(LIST_INSET))
        .child(ui::section_label(&format!("go {head}"), head, palette).px_3())
        .into_any_element()
}

impl GoTo {
    /// The place of the chosen row among those shown.
    #[cfg(test)]
    pub(crate) fn at(&self) -> usize {
        self.at
    }

    /// The titles of the rows shown, in order.
    #[cfg(test)]
    pub(crate) fn titles(&self) -> Vec<String> {
        let shown = self.shown.iter();
        shown.map(|n| self.all[*n].title.clone()).collect()
    }

    /// The list's children in order: a row by its place among those shown,
    /// or none for a head. Heads stand while nothing is typed: what is typed
    /// orders the rows by how well they answer it, and each then says for
    /// itself where it leads.
    fn children(&self) -> Vec<Option<usize>> {
        let mut children = Vec::new();
        let mut last = Kind::Place;
        for (at, n) in self.shown.iter().enumerate() {
            let kind = self.all[*n].kind;
            if !self.typed && kind != last {
                children.push(None);
            }
            last = kind;
            children.push(Some(at));
        }
        children
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: Kind, title: &str, quiet: &str) -> Row {
        Row {
            kind,
            title: title.into(),
            quiet: quiet.into(),
            id: String::new(),
            to: To::Settings,
        }
    }

    /// What is typed finds a title from its beginning first, then by the
    /// beginnings of its words, its initials, and what stands inside it.
    #[test]
    fn a_title_is_found_by_its_letters() {
        for (title, typed, how) in [
            ("Agent Groups", "ag", Some(0)),
            ("Agent Groups", "AGENT g", Some(0)),
            ("Agent Groups", "gr", Some(1)),
            ("Shall I land it today?", "land today", Some(1)),
            ("yardr › default", "yardr def", Some(1)),
            ("Start at Login", "sal", Some(2)),
            ("Agents & You", "ay", Some(2)),
            ("Appearance", "ear", Some(3)),
            ("Agent Groups", "groups agent", None),
            ("Agent Groups", "x", None),
            ("Pages", "?", None),
        ] {
            assert_eq!(rank(title, &[], typed), how, "{title}: {typed}");
        }
        // The quiet words and the place find a row too, after every title.
        assert_eq!(rank("Voice", &["", "Settings"], "set"), Some(4));
    }

    /// Nothing typed leaves every row in its order; typed, the best stands
    /// first, and those that are as good keep their order.
    #[test]
    fn the_best_row_stands_first() {
        let rows = [
            row(Kind::Place, "Settings", ""),
            row(Kind::Ask, "Which page is next?", "plantime"),
            row(Kind::Crew, "yardmaster", ""),
            row(Kind::Yard, "Agents & You", ""),
            row(Kind::Settings, "Yards", ""),
        ];
        assert_eq!(matching(&rows, "  "), [0, 1, 2, 3, 4]);
        // A page of the Yard answers by its place, after the titles.
        assert_eq!(matching(&rows, "ya"), [2, 4, 3]);
        assert_eq!(matching(&rows, "page"), [1]);
        assert_eq!(matching(&rows, "plan"), [1]);
        assert_eq!(matching(&rows, "sett"), [0, 4]);
        assert!(matching(&rows, "zebra").is_empty());
    }

    /// The sheet stands inside every window, a third down where that leaves
    /// room for its rows, and never over the top line.
    #[test]
    fn the_sheet_stands_in_the_window() {
        assert_eq!(spot(1280., 860.), (560., 860. / 3., 400.));
        for (wide, high) in [(1280., 800.), (960., 640.), (624., 418.), (3000., 2000.)] {
            let (width, top, most) = spot(wide, high);
            assert!(width <= WIDE && width + 2. * MARGIN <= wide);
            assert!(top > PANE_HEAD && top <= high / 3.);
            assert!(top + most + MARGIN <= high && most >= 300., "{high}");
        }
    }
}
