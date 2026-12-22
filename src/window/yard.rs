//! The Yard view's own: the entries its list column holds and which of
//! them a window lists, the head of the open yard over them, and the pages
//! that came from the settings, where a row changes with the open yard.
//! The view itself, its tile and the operator's three pages (Providers,
//! Agent groups and Routing) are [`super::agents`]'s.
//!
//! An entry is listed where at least one of its rows is drawn for the
//! window, by each row's own condition ([`listed`]): Connection for every
//! window, the yard away or not, the operator's three where the yard
//! answers and serves Providers to the window, Telemetry where it answers
//! and serves the telemetry calls to it, and Start at login for a yard of
//! this machine whose system has a service manager, the yard away or not.
//! The entry shown is the one picked while it is listed, else the first
//! listed ([`shown`]).

use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, FontWeight, SharedString, Stateful, Window, div,
    prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _, Selectable as _, Sizable as _,
    button::{Button, ButtonGroup},
    input::InputState,
};

use gpui_kit::component::IconName;

use super::Footplate;
use super::agents::{
    BAND_GAP, CAPTION, CAPTION_LINE, GROUP_FACE, NAME_LINE, Tone, VALUE_LINE, band_shell,
    failed_edge, name_column,
};
use super::keys::{MAC, spell};
use super::metrics::{
    AGENTS_LIST, BUILD_COLUMN, HEAD_INSET, HEAD_TRAIL, ROW_LAMP, ROW_LAMP_GAP, build_column,
    pane_width_at,
};
use super::providers::{LAMP_GAP, Lamp, lamp, meta_line, quiet};
use super::state::SwitchFor;
use super::ui::{band, input as kit_input, key_tip, kit_link, tip_of, tip_words, tipped_row};
use super::yards::status_line;
use crate::api::{Address, Reach};
use crate::model::{self, Effect, Model};
use crate::select::{self, Tooltip};
use crate::setup;
use crate::theme::{Palette, TYPE_CODE, TYPE_LABEL, yard_color};

/// The open yard's dot in the view's head: the switcher's rows' size.
const YARD_DOT: f32 = 8.;

/// The view's entries: the operator's providers, groups and routes, then
/// what a yard's settings were on this machine. Which one shows is the
/// window's, kept while it runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum YardEntry {
    /// The providers: what needs the person first, then each provider a
    /// group or crew member burns, and the kinds not in use.
    #[default]
    Providers,
    /// The agent groups of the yard, each with its harness, model, prompt
    /// and how many sessions it runs at once, then the crew members.
    Groups,
    /// The routes of the yard's own, which every depot without its own
    /// follows: one stage at a time, each a filter and a chain of groups.
    Routing,
    /// How the yard's agents work with its operator and the line they know
    /// about them, read and set through the yardr of the yard's home, with
    /// the Shell cards switch under them.
    AgentsYou,
    /// Where the yard's web view and its live pages are reached from this
    /// machine: kept in footplate's own file, but each the open yard's.
    Connection,
    /// The yard's opt-in telemetry switch, with the install id and the
    /// next payload where it is on.
    Telemetry,
    /// Whether the yard of this machine starts at login: its daemon's
    /// service and herdr's shared server's, written by the yardr of its
    /// home.
    StartAtLogin,
}

impl YardEntry {
    /// The entries in the order the list has them.
    pub const ALL: [YardEntry; 7] = [
        YardEntry::Providers,
        YardEntry::Groups,
        YardEntry::Routing,
        YardEntry::AgentsYou,
        YardEntry::Connection,
        YardEntry::Telemetry,
        YardEntry::StartAtLogin,
    ];

    /// The entry's title, as its row and its pane's head say it.
    pub fn title(self) -> &'static str {
        match self {
            YardEntry::Providers => "Providers",
            YardEntry::Groups => "Agent Groups",
            YardEntry::Routing => "Routing",
            YardEntry::AgentsYou => "Agents & You",
            YardEntry::Connection => "Connection",
            YardEntry::Telemetry => "Telemetry",
            YardEntry::StartAtLogin => "Start at Login",
        }
    }

    /// The word the debug selectors of the entry's row stand under.
    pub(crate) fn key(self) -> &'static str {
        match self {
            YardEntry::Providers => "providers",
            YardEntry::Groups => "groups",
            YardEntry::Routing => "routing",
            YardEntry::AgentsYou => "agents-you",
            YardEntry::Connection => "connection",
            YardEntry::Telemetry => "telemetry",
            YardEntry::StartAtLogin => "start-at-login",
        }
    }
}

/// The groups the list's entries stand in, by what they are about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    /// What runs the work, and how it works with the person.
    Agents,
    /// The yard itself, and how this machine reaches it.
    ThisYard,
}

impl Group {
    pub(crate) const ALL: [Group; 2] = [Group::Agents, Group::ThisYard];

    /// The group's head in the list.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Group::Agents => "Agents",
            Group::ThisYard => "This Yard",
        }
    }

    /// The word the head's debug selector stands under.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Group::Agents => "yard-agents",
            Group::ThisYard => "yard-this",
        }
    }

    fn of(entry: YardEntry) -> Group {
        match entry {
            YardEntry::Providers
            | YardEntry::Groups
            | YardEntry::Routing
            | YardEntry::AgentsYou => Group::Agents,
            YardEntry::Connection | YardEntry::Telemetry | YardEntry::StartAtLogin => {
                Group::ThisYard
            }
        }
    }
}

/// The entries of `listed` by their groups, each in the order it was in. A
/// group with none of them is left out.
pub(crate) fn grouped(listed: &[YardEntry]) -> Vec<(Group, Vec<YardEntry>)> {
    let of = |group| {
        let entries = listed.iter().copied();
        entries
            .filter(|entry| Group::of(*entry) == group)
            .collect::<Vec<_>>()
    };
    Group::ALL
        .into_iter()
        .map(|group| (group, of(group)))
        .filter(|(_, entries)| !entries.is_empty())
        .collect()
}

/// What the entries' rows are drawn by: whether the yard answers now,
/// whether it serves Providers to this window (`Model::providers_offered`:
/// the window is the operator's and the yard has the call), and whether it
/// serves the telemetry calls to it (`Model::telemetry_offered`, which a
/// hosted yard does to no request down the link), and whether the yard is
/// one of this machine whose system the yardr of its home has not said
/// has no service manager (`Footplate::login_offered`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Facts {
    pub live: bool,
    pub providers: bool,
    pub telemetry: bool,
    pub login: bool,
}

/// The entries the window lists, in the list's order: each where at least
/// one of its rows is drawn for it, by that row's own condition.
pub(crate) fn listed(facts: Facts) -> Vec<YardEntry> {
    YardEntry::ALL
        .into_iter()
        .filter(|entry| match entry {
            // Each page is drawn from the yard's answers to the operator.
            YardEntry::Providers | YardEntry::Groups | YardEntry::Routing => {
                facts.live && facts.providers
            }
            // Agents & you is read through the yardr of the yard's home,
            // which needs no answer from the yard, or says in a sentence
            // where it is changed; the web view and the run base are drawn
            // for every window (of the one yard the environment names, each
            // as the line that says none is kept), and neither asks the yard.
            YardEntry::AgentsYou | YardEntry::Connection => true,
            // The switch is drawn from the yard's answer to the operator.
            YardEntry::Telemetry => facts.live && facts.telemetry,
            // The switch is drawn from the yardr of the yard's home, which
            // needs no answer from the yard: a stopped yard is started at
            // login as well as a running one.
            YardEntry::StartAtLogin => facts.login,
        })
        .collect()
}

/// The entry shown: the one `chosen` while it is listed, else the first
/// listed.
pub(crate) fn shown(chosen: YardEntry, listed: &[YardEntry]) -> YardEntry {
    match listed.contains(&chosen) {
        true => chosen,
        false => listed.first().copied().unwrap_or(chosen),
    }
}

/// The entry a step of `by` from `from` goes to among those listed, round
/// the ends; the first listed where `from` is not.
pub(crate) fn step(listed: &[YardEntry], from: YardEntry, by: isize) -> YardEntry {
    let Some(at) = listed.iter().position(|entry| *entry == from) else {
        return listed.first().copied().unwrap_or(from);
    };
    let count = listed.len() as isize;
    listed[(at as isize + by).rem_euclid(count) as usize]
}

/// Agents & you's count line: the style chosen, once yardr has said it,
/// and where the Shell cards switch stands, where its row is drawn; none
/// where neither is.
pub(crate) fn agents_you_count(style: Option<usize>, shell_cards: Option<bool>) -> Option<String> {
    let words: Vec<String> = (style.map(|at| setup::STYLES[at].1.to_string()))
        .into_iter()
        .chain(shell_cards.map(|on| match on {
            true => "shell cards on".to_string(),
            false => "shell cards off".to_string(),
        }))
        .collect();
    (!words.is_empty()).then(|| words.join(" \u{b7} "))
}

/// Telemetry's count line: where the switch stands, once the yard has said.
pub(crate) fn telemetry_count(state: Option<&str>) -> Option<String> {
    state.map(|state| match state {
        "on" => "on".to_string(),
        _ => "off".to_string(),
    })
}

/// Start at login's count line: where the switch stands, once yardr has
/// said.
pub(crate) fn start_at_login_count(on: Option<bool>) -> Option<String> {
    on.map(|on| match on {
        true => "on".to_string(),
        false => "off".to_string(),
    })
}

/// What the yard's head says under the pointer after its act: the yard's
/// name whole, since the head can cut it, how it is reached where the
/// settings know (a yard the environment names is told whole in its name),
/// and how it stands.
pub(crate) fn yard_head(name: String, reach: Option<String>, state: Option<String>) -> String {
    let words: Vec<String> = std::iter::once(name).chain(reach).chain(state).collect();
    words.join(" \u{b7} ")
}

/// A setting's name over the words that say what it does and its keys, as
/// the settings and the Yard view's moved pages draw it.
pub(crate) fn setting_head(name: String, keys: String, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
        .child(div().text_sm().text_color(palette.faint).child(keys))
}

/// The names of the moved pages' bands that are no setting's own words.
const STYLE: &str = "style";
const ABOUT: &str = "about you";
const INSTALL_ID: &str = "install id";
const NEXT_REQUEST: &str = "next request";
pub(crate) const LOGIN: &str = "start at login";

/// The most a moved page's name column takes, in rems: what is left goes to
/// its fields and its controls, and a longer name ends in an ellipsis with
/// its whole under the pointer.
const NAMES_MOST: f32 = 16.;

/// The least a band's value takes, in rems: a band with less room after its
/// name takes its value to a line of its own, where a field stays a field.
const VALUE_LEAST: f32 = 12.;

/// One thing of a moved page as a band, as look.md's "Bands as rows" has
/// it and the Agent groups page draws its own (`agents::piece_band`): its
/// lamp, where it runs or not, its name in the code face with its state
/// under it, then its value (a field, a control, a line), and at its right
/// end what acts on it. What it says of an act stands under the face, in
/// the band. Its help line is under the pointer on its name.
pub(crate) struct Thing {
    /// What the band's debug selector is.
    pub selector: String,
    pub name: String,
    /// The name is a sentence, not a setting's: it is in the body's face
    /// and takes the band's width, past the page's names' column.
    pub sentence: bool,
    /// The help line, under the pointer on the name.
    pub tip: Option<String>,
    pub lamp: Option<Lamp>,
    /// The state under the name, in the meta role.
    pub under: Option<AnyElement>,
    pub tone: Tone,
    /// What stands after the name: it takes the room the right end leaves.
    pub value: Option<AnyElement>,
    pub right: Vec<AnyElement>,
    /// Lines under the face: what an act came to, a consent sentence.
    pub below: Vec<AnyElement>,
    /// The edge where it is not the tone's: red at half strength where the
    /// band's last act failed.
    pub edge: Option<gpui::Rgba>,
}

impl Thing {
    pub(crate) fn new(selector: &str, name: &str, _palette: Palette) -> Thing {
        Thing {
            selector: selector.to_string(),
            name: name.to_string(),
            sentence: false,
            tip: None,
            lamp: None,
            under: None,
            tone: Tone::Plain,
            value: None,
            right: Vec::new(),
            below: Vec::new(),
            edge: None,
        }
    }

    /// The thing with its help line under the pointer on its name.
    pub(crate) fn tip(mut self, help: &str) -> Thing {
        self.tip = Some(help.to_string());
        self
    }

    /// The thing with only a quiet line in its value's place: what it is
    /// not, or not yet.
    pub(crate) fn quiet_value(mut self, words: &str, palette: Palette) -> Thing {
        self.tone = Tone::Quiet;
        self.value = Some(meta_line(words.to_string(), palette).into_any_element());
        self
    }
}

/// A moved page's name column, in rems: its longest name whole, up to
/// [`NAMES_MOST`].
pub(crate) fn page_names<'a>(
    names: impl IntoIterator<Item = &'a str>,
    mono: Option<&SharedString>,
    cx: &App,
) -> f32 {
    name_column(names, NAMES_MOST, mono, cx).width
}

/// A value in the code face at the bands' one size, ending in an ellipsis
/// where the band has no room for it, with its whole under the pointer.
pub(crate) fn code_value(value: String, cx: &App) -> Div {
    div()
        .min_w_0()
        .truncate()
        .overflow_hidden()
        .text_size(rems(TYPE_CODE))
        .line_height(rems(VALUE_LINE))
        .when_some(select::mono(cx), |el, mono| el.font_family(mono))
        .child(value)
}

/// Draws a thing as its band, its name in a column `names` rems wide that
/// every band of the page shares, so that what follows stands at one place.
pub(crate) fn thing_band(
    thing: Thing,
    names: f32,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Div {
    let ink = match thing.tone {
        Tone::Quiet | Tone::Spare => palette.faint,
        Tone::Plain => palette.text,
    };
    let selector = thing.selector.clone();
    let whole = thing.tip.unwrap_or_else(|| thing.name.clone());
    let name = div()
        .debug_selector({
            let selector = format!("{selector} name");
            move || selector.clone()
        })
        .min_w_0()
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .text_size(rems(TYPE_LABEL))
        .line_height(rems(NAME_LINE))
        .when(!thing.sentence, |el| {
            el.truncate()
                .overflow_hidden()
                .when_some(mono.cloned(), |el, mono| el.font_family(mono))
        })
        .child(thing.name);
    // The lamp's room stands where a band has none, so that every name of
    // the page starts at one place.
    let lamp_cell = match thing.lamp {
        Some(state) => lamp(state, palette),
        None => div().flex_none().size(px(ROW_LAMP)),
    };
    let name_cell = div()
        .id(SharedString::from(format!("{selector} name cell")))
        .map(|cell| match thing.sentence {
            true => cell.flex_1().min_w_0(),
            false => cell.flex_none().w(rems(names)).max_w_full(),
        })
        .mr(px(BAND_GAP))
        .flex()
        .items_center()
        .gap(px(LAMP_GAP))
        .child(lamp_cell)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(name)
                .children(thing.under.map(|under| {
                    div()
                        .min_w_0()
                        .truncate()
                        .overflow_hidden()
                        .text_size(rems(CAPTION))
                        .line_height(rems(CAPTION_LINE))
                        .text_color(palette.faint)
                        .child(under)
                })),
        )
        .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx));
    // What is under the face starts where the name does, after the lamp.
    let indent = ROW_LAMP + ROW_LAMP_GAP + ROW_LAMP + LAMP_GAP;
    let below = (!thing.below.is_empty()).then(|| {
        div()
            .pl(px(indent))
            .pr_3()
            .pb_3()
            .flex()
            .flex_col()
            .gap_2()
            .text_color(ink)
            .children(thing.below)
    });
    band_shell(selector, thing.tone, palette)
        .when_some(thing.edge, |shell, edge| shell.border_color(edge))
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_y_1()
                .pl(px(ROW_LAMP + ROW_LAMP_GAP))
                .pr_3()
                .py_1()
                .min_h(px(GROUP_FACE))
                .child(name_cell)
                .children(thing.value.map(|value| {
                    div()
                        .flex_1()
                        .min_w(rems(VALUE_LEAST))
                        .mr(px(BAND_GAP))
                        .flex()
                        .items_center()
                        .text_color(ink)
                        .child(value)
                }))
                .when(!thing.right.is_empty(), |face| {
                    face.child(
                        div()
                            .flex_none()
                            .ml_auto()
                            .flex()
                            .items_center()
                            .gap_2()
                            .children(thing.right),
                    )
                }),
        )
        .children(below)
}

/// What a Connection band is drawn from: the setting's key (`view` or
/// `run`, which its selectors stand under), its name and help, its field,
/// the address in effect, whether one is typed over the usual, and what a
/// save came to.
pub(crate) struct AddressRow<'a> {
    pub key: &'static str,
    pub name: &'a str,
    pub help: &'a str,
    pub field: &'a gpui::Entity<InputState>,
    pub effect: String,
    pub overridden: bool,
    pub said: Option<&'a String>,
}

/// A Connection band: the field after the name, with the address in effect
/// under the name as its state, Save and, where one is typed, reset at the
/// right end, and what a save came to under the face.
pub(crate) fn address_thing(
    row: AddressRow<'_>,
    palette: Palette,
    save: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    reset: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> Thing {
    let key = row.key;
    let mut thing = Thing::new(&format!("{key} band"), row.name, palette).tip(row.help);
    // The address in effect stands under the field, where an address of
    // any length has the field's room, and not under the name.
    thing.value = Some(
        div()
            .flex_1()
            .min_w_0()
            .py_1p5()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(meta_line("address".to_string(), palette).flex_none())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_w(rems(28.))
                            .debug_selector(move || format!("{key} address"))
                            .child(kit_input(row.field)),
                    ),
            )
            .child(
                meta_line(row.effect, palette)
                    .debug_selector(move || format!("{key} effect"))
                    .min_w_0()
                    .truncate(),
            )
            .into_any_element(),
    );
    if row.overridden {
        thing.right.push(
            kit_link(format!("{key} reset"), "reset")
                .on_click(reset)
                .into_any_element(),
        );
    }
    thing.right.push(
        Button::new(SharedString::from(format!("{key} save")))
            .outline()
            .small()
            .label(key_tip("save", &spell("enter", MAC)))
            .debug_selector(move || format!("{key} save"))
            .on_click(save)
            .into_any_element(),
    );
    thing.below.extend(row.said.map(|said| {
        div()
            .debug_selector(move || format!("{key} said"))
            .child(said.clone())
            .into_any_element()
    }));
    thing
}

impl Footplate {
    /// Whether a yard is open in the window: it was read, or it is away
    /// (never reached, or gone since). The first run has none.
    pub(crate) fn yard_open(&self) -> bool {
        self.first_run.is_none() && (self.model.is_some() || self.down.is_some())
    }

    /// The entries the window lists now ([`listed`]).
    pub(crate) fn yard_entries(&self) -> Vec<YardEntry> {
        listed(Facts {
            live: self.down.is_none(),
            providers: self.model.as_ref().is_some_and(Model::providers_offered),
            telemetry: self.telemetry_offered(),
            login: self.login_offered(),
        })
    }

    /// The entry the view shows ([`shown`]): the one picked, or the first
    /// listed where that is not.
    pub(crate) fn yard_entry(&self) -> YardEntry {
        shown(self.agents_entry, &self.yard_entries())
    }

    /// Whether the Yard view shows Agents & you: what yardr is asked for,
    /// and what its keys and its confirm's esc answer to.
    pub(crate) fn agents_you_shown(&self) -> bool {
        self.agents_shown() && self.yard_entry() == YardEntry::AgentsYou
    }

    /// Agents & you's count line ([`agents_you_count`]): the style once
    /// yardr has said it, and the Shell cards switch where its row is drawn.
    pub(crate) fn agents_you_words(&self) -> Option<String> {
        let style = (self.operator_read && self.model.as_ref().is_some_and(Model::is_operator))
            .then_some(self.operator_style);
        agents_you_count(style, self.shell_cards_shown())
    }

    /// Asks yardr for Agents & you as the entry comes to show, whatever
    /// brought it there (a press, a key, the yard going away and the entry
    /// falling to it): called as each frame starts. A read that failed is
    /// not made again until "try again" asks for it.
    pub(crate) fn sync_operator(&mut self, cx: &mut Context<Self>) {
        if self.operator_said.is_none() && !self.operator_read && self.operator_busy.is_none() {
            self.read_operator(cx);
        }
    }

    /// Telemetry's count line ([`telemetry_count`]).
    pub(crate) fn telemetry_words(&self) -> Option<String> {
        let preview = self.model.as_ref().and_then(Model::telemetry_preview);
        telemetry_count(preview.map(|preview| preview.telemetry.as_str()))
    }

    /// Whether the Yard view lists Start at login: the open yard is one of
    /// this machine (never on Windows, which has none), and the yardr of its
    /// home has not said its system has no service manager to write to.
    /// While that yardr is still read, or could not be, the entry stands
    /// with what the read came to.
    pub(crate) fn login_offered(&self) -> bool {
        matches!(self.switch_for(), SwitchFor::Near(_))
            && self
                .switch_status
                .as_ref()
                .is_none_or(|status| status.daemon_service().supported)
    }

    /// Start at login's count line ([`start_at_login_count`]).
    pub(crate) fn start_at_login_words(&self) -> Option<String> {
        start_at_login_count((self.switch_status.as_ref()).map(|status| status.starts_at_login()))
    }

    /// Asks whether the yard's web view answers as Telemetry comes to show,
    /// whatever brought it there: its read-only sentence carries Open where
    /// the view answers. Called as each frame starts; the probe asks once
    /// for a yard and address.
    pub(crate) fn sync_telemetry(&mut self, cx: &mut Context<Self>) {
        if self.agents_shown() && self.yard_entry() == YardEntry::Telemetry {
            self.view_probe(cx);
        }
    }

    /// The head every list column starts with, on the window's top line
    /// (`top` pixels): the open yard's button ([`Footplate::yard_button`]),
    /// as wide as the widest column, so that where the head runs across a
    /// whole pane the rest of the line is no button.
    pub(crate) fn yard_head(&self, top: f32, palette: Palette, cx: &mut Context<Self>) -> Div {
        band(top, palette)
            .debug_selector(|| "list band".to_string())
            .flex()
            .child(
                self.yard_button(palette, cx)
                    .flex_1()
                    .max_w(px(build_column(self.settings.rem().into()))),
            )
    }

    /// The open yard's button where no list column stands to name it, for a
    /// pane's head to start with; none where one does.
    pub(crate) fn yard_lead(&self, palette: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        (!self.list_stands()).then(|| self.yard_button(palette, cx).into_any_element())
    }

    /// The status row under a head that starts with [`Footplate::yard_lead`]:
    /// how the yard is, where no list column stands to say it.
    pub(crate) fn lead_status(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        (!self.list_stands())
            .then(|| self.status_row(palette, cx))
            .flatten()
    }

    /// The open yard, as the button that opens another: a dot in its own
    /// colour, as the switcher's rows have it, its name, and a chevron. Under
    /// the pointer it says how the yard is reached and how it stands. The one
    /// yard the environment names has no other to switch to: it is named
    /// here, and is no button.
    pub(crate) fn yard_button(&self, palette: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let switches = self.env.yard.is_none();
        let reach = switches
            .then(|| self.settings.yard(&self.yard).map(Footplate::yard_reach))
            .flatten();
        let name = self.which_yard_short();
        let state = status_line(&self.switch_now(), &self.standing(), palette).words;
        let words = yard_head(name.clone(), reach, Some(state));
        let tip = match switches {
            true => tip_of("Switch Yard\u{2026}", Some(spell("secondary-y", MAC))).help(words),
            false => tip_words(words),
        };
        let button = div()
            .id("yard chip")
            .debug_selector(|| "yard chip".to_string())
            .min_w_0()
            .pl(px(HEAD_INSET))
            .pr(px(HEAD_TRAIL))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "yard head dot".to_string())
                    .flex_none()
                    .size(px(YARD_DOT))
                    .rounded_full()
                    .bg(yard_color(&self.yard, palette.dark)),
            )
            .child(
                div()
                    .debug_selector(|| "yard head name".to_string())
                    .min_w_0()
                    .overflow_hidden()
                    .truncate()
                    .text_size(rems(TYPE_LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .when(switches, |button| {
                button
                    .child(
                        gpui_kit::component::Icon::new(IconName::ChevronDown)
                            .flex_none()
                            .size(px(12.))
                            .text_color(palette.faint),
                    )
                    .hover(|el| el.bg(palette.hover))
                    .active(|el| el.bg(palette.pressed))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_switcher(window, cx)))
            });
        tipped_row(button, "yard chip", tip)
    }

    /// The Yard view where the list and the conversation stand: its own
    /// list column, at its width, and the chosen entry's pane beside it.
    pub(crate) fn yard_view(
        &self,
        model: Option<&Model>,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rem = f32::from(window.rem_size());
        let wide = window.viewport_size().width;
        // While a group's prompt is edited, the yardmaster's conversation
        // has the list's place, where the window has the room for it.
        let beside = model.and_then(|model| self.group_prompt_column(model, palette, top, cx));
        let (column, list) = match beside {
            Some(column) => (column, BUILD_COLUMN),
            None => {
                let entries = self.agents_list(model, palette, cx);
                let column = self.column_sized(AGENTS_LIST, entries, palette, top, window, cx);
                (column, AGENTS_LIST)
            }
        };
        let pane = pane_width_at(list, wide, rem);
        let content = self.talk_agents(model, pane, rem, palette, cx);
        // The prompt's editor is a layer over the pane, under its head.
        let content = match self.group_prompt_sheet(pane, palette, cx) {
            Some(sheet) => content.relative().child(sheet),
            None => content,
        };
        vec![column.into_any_element(), content.into_any_element()]
    }

    /// Agents & you's page: how the yard's agents work with its operator,
    /// and the line they know about them, each a band, with the Shell cards
    /// band under them. A yard of this machine is read and set through the
    /// yardr of its home; one at an address keeps its style and about line
    /// where it runs, and the page says whose they are, read-only. The Shell
    /// cards row is live there only where Settings told the key. The page's
    /// help line is under the pointer on the first band's name.
    pub(crate) fn agents_you_page(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let help = "how this yard's agents work with you, and the line they know about you";
        let mono = select::mono(cx);
        let switch_for = self.switch_for();
        let operator = self.model.as_ref().is_some_and(Model::is_operator);
        let names = page_names([STYLE, ABOUT, super::shellcards::NAME], mono.as_ref(), cx);
        // The Shell cards band stands under the page's own, for the
        // operator's window: it turns by the yard's call, so on a yard at
        // an address when Settings told the key, as on one of this machine,
        // where the page's own bands are read-only. An entry that names no
        // yard home changes nothing.
        let shell_cards = match &switch_for {
            SwitchFor::Near(_) | SwitchFor::Far => self.shell_cards_row(names, palette, cx),
            SwitchFor::NoHome => None,
        };
        let band = |thing: Thing| thing_band(thing, names, mono.as_ref(), palette);
        let mut page = match switch_for {
            SwitchFor::Far => vec![band(self.read_only_thing(help, palette))],
            SwitchFor::Near(_) if !operator => vec![band(self.read_only_thing(help, palette))],
            SwitchFor::NoHome => vec![
                div().child(
                    quiet(
                        "agents no home",
                        "this entry names no yard home: nothing is read or changed".to_string(),
                        palette,
                    )
                    .id("agents no home")
                    .tooltip(move |window, cx| Tooltip::new(help).build(window, cx)),
                ),
            ],
            SwitchFor::Near(_) if !self.operator_read => {
                // What a read came to instead of the yard's own, or why
                // yardr is not there to run: either is tried again, at the
                // band's right end.
                let said = match (&self.operator_said, &self.switch_note) {
                    (Some(said), _) => Some(said),
                    (None, Some(note)) if self.switch_program.is_none() && !self.switch_reading => {
                        Some(note)
                    }
                    (None, _) => None,
                };
                let mut thing = Thing::new("agents style band", STYLE, palette).tip(help);
                match said {
                    Some(said) => {
                        thing.lamp = Some(Lamp::Failed);
                        thing.edge = Some(failed_edge(palette));
                        thing.value = Some(
                            div()
                                .debug_selector(|| "agents said".to_string())
                                .child(said.clone())
                                .into_any_element(),
                        );
                        thing.right.push(
                            Button::new("agents again")
                                .outline()
                                .small()
                                .label("try again")
                                .debug_selector(|| "agents again".to_string())
                                .on_click(cx.listener(|this, _, _, cx| this.operator_retry(cx)))
                                .into_any_element(),
                        );
                    }
                    None => {
                        thing.tone = Tone::Quiet;
                        thing.value = Some(
                            meta_line(
                                "asking yardr how agents work with you…".to_string(),
                                palette,
                            )
                            .debug_selector(|| "agents asking".to_string())
                            .into_any_element(),
                        );
                    }
                }
                vec![band(thing)]
            }
            SwitchFor::Near(_) => {
                let chosen = self.operator_style;
                let busy = self.operator_busy.is_some();
                // The chosen style's own words are under the pointer on the
                // styles, as the page's help is on the band's name.
                let styles = div()
                    .id("agents style help")
                    .flex()
                    .child(
                        ButtonGroup::new("agents style")
                            .outline()
                            .small()
                            .children(setup::STYLES.iter().enumerate().map(|(at, (key, _, _))| {
                                Button::new(SharedString::from(format!("agents style {key}")))
                                    .label(setup::style_name(at))
                                    .selected(at == chosen)
                                    .tab_stop(false)
                                    .debug_selector(move || format!("agents style {key}"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.operator_style = at;
                                        cx.notify();
                                    }))
                            }))
                            .when(busy, |el| el.opacity(0.5)),
                    )
                    .tooltip(move |window, cx| {
                        Tooltip::new(setup::STYLES[chosen].2).build(window, cx)
                    });
                // The styles stand at the right end, as Start at login's
                // switch does: a band with no room for them in its line
                // takes them to a line of their own.
                let mut style = Thing::new("agents style band", STYLE, palette).tip(help);
                style.right.push(styles.into_any_element());
                let mut about = Thing::new("agents about band", ABOUT, palette);
                about.value = Some(
                    div()
                        .flex_1()
                        .min_w_0()
                        .max_w(rems(28.))
                        .debug_selector(|| "agents about".to_string())
                        .child(kit_input(&self.operator_about))
                        .into_any_element(),
                );
                about.right.push(
                    Button::new("agents save")
                        .outline()
                        .small()
                        .label(key_tip("save", &spell("enter", MAC)))
                        .debug_selector(|| "agents save".to_string())
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.save_operator(cx)))
                        .into_any_element(),
                );
                // What the save came to stands on the band it was of.
                about.below.extend(self.operator_said.as_ref().map(|said| {
                    div()
                        .debug_selector(|| "agents said".to_string())
                        .child(said.clone())
                        .into_any_element()
                }));
                vec![band(style), band(about)]
            }
        };
        page.extend(shell_cards);
        page
    }

    /// The words a window that changes nothing of Agents & you reads in
    /// its one band's name.
    fn read_only_words(&self) -> String {
        format!("Set by the operator on {}.", self.yard)
    }

    /// Agents & you's one band where its settings are the operator's
    /// elsewhere: whose they are, with where they are changed and the
    /// page's help under the pointer.
    fn read_only_thing(&self, help: &str, palette: Palette) -> Thing {
        let mut thing = Thing::new("agents read only", &self.read_only_words(), palette).tip(
            &format!("{help}\nThey are changed on that machine, with yardr settings set."),
        );
        thing.sentence = true;
        thing
    }

    /// Telemetry's page: the yard's switch and, while it is on, the install
    /// id and the next request, each a band.
    pub(crate) fn telemetry_page(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let mono = select::mono(cx);
        let name = format!("telemetry of {}", self.yard);
        let names = page_names([name.as_str(), INSTALL_ID, NEXT_REQUEST], mono.as_ref(), cx);
        self.telemetry_setting(name, palette, cx)
            .into_iter()
            .map(|thing| thing_band(thing, names, mono.as_ref(), palette))
            .collect()
    }

    /// Start at login's page: its one band, the switch at its right end,
    /// its help line under the pointer on its name, and its faint note
    /// under it.
    pub(crate) fn start_at_login_page(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let mono = select::mono(cx);
        let names = page_names([LOGIN], mono.as_ref(), cx);
        vec![thing_band(
            self.login_card(palette, cx),
            names,
            mono.as_ref(),
            palette,
        )]
    }

    /// Connection's page: the yard's web view and its run base, a band each.
    pub(crate) fn connection_page(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let mono = select::mono(cx);
        let (view, run) = match self.settings.yard(&self.yard) {
            Some(entry) => (
                format!("web view of {}", entry.name),
                format!("run base of {}", entry.name),
            ),
            None => ("web view".to_string(), "run base".to_string()),
        };
        let names = page_names([view.as_str(), run.as_str()], mono.as_ref(), cx);
        [
            self.view_setting(view, palette, cx),
            self.run_setting(run, palette, cx),
        ]
        .into_iter()
        .map(|thing| thing_band(thing, names, mono.as_ref(), palette))
        .collect()
    }

    /// The shown yard's web view, on the Yard view's Connection, as a band
    /// named `name`: the field its base address is typed in, the address in
    /// effect under it, Save and reset at its right end, and what a typed
    /// one that is none says under it; what keeps it is under the pointer
    /// on its name. A yard reached by pairing opens its pages once this
    /// names the address that yard's view is reached by. Of the one yard
    /// the environment names no address is kept.
    pub(crate) fn view_setting(
        &self,
        name: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Thing {
        let Some(entry) = self.settings.yard(&self.yard).cloned() else {
            return Thing::new("view band", &name, palette).quiet_value(
                "FOOTPLATE_YARD is set, and this window is of the one yard it names: its web view is not kept",
                palette,
            );
        };
        let help = match entry.usual_view(&self.env.socket) {
            Some(_) => "Where a note's pages open. Default: the usual address.",
            None => {
                "Where a note's pages open. A yard behind the edge takes its browser address, https://<edge>/y/<name>/. Empty means no web view."
            }
        };
        let overridden = !entry.web_view.trim().is_empty();
        let effect = match entry.view(&self.env.socket) {
            Some(base) => format!("in effect: {base}"),
            None => "in effect: no web view".to_string(),
        };
        let effect = match overridden {
            true => effect,
            false => format!("{effect} · default"),
        };
        address_thing(
            AddressRow {
                key: "view",
                name: &name,
                help,
                field: &self.view,
                effect,
                overridden,
                said: self.view_said.as_ref(),
            },
            palette,
            cx.listener(|this, _, window, cx| this.submit_view(window, cx)),
            cx.listener(|this, _, window, cx| this.usual_view(window, cx)),
        )
    }

    /// The shown yard's run base, on the Yard view's Connection, as a band
    /// named `name`: the field it is typed in, the address in effect under
    /// it, Save and reset at its right end, and what a typed one that is
    /// none says under it; what keeps it is under the pointer on its name.
    /// Of the one yard the environment names none is kept.
    pub(crate) fn run_setting(
        &self,
        name: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Thing {
        let Some(entry) = self.settings.yard(&self.yard).cloned() else {
            return Thing::new("run band", &name, palette).quiet_value(
                "FOOTPLATE_YARD is set, and this window is of the one yard it names: its run base is not kept",
                palette,
            );
        };
        let overridden = !entry.run_base.trim().is_empty();
        let usual = self.run_usual();
        let base = match overridden {
            true => entry.run_base.trim().to_string(),
            false => usual,
        };
        let effect = match base.is_empty() {
            true => "in effect: no run base".to_string(),
            false => format!("in effect: {base}"),
        };
        let effect = match overridden {
            true => effect,
            false => format!("{effect} · default"),
        };
        address_thing(
            AddressRow {
                key: "run",
                name: &name,
                help: "Where a note's live pages run. Default: the web view's host.",
                field: &self.run,
                effect,
                overridden,
                said: self.run_said.as_ref(),
            },
            palette,
            cx.listener(|this, _, window, cx| this.submit_run(window, cx)),
            cx.listener(|this, _, window, cx| this.usual_run(window, cx)),
        )
    }

    /// Whether the Yard view lists Telemetry: the window runs as the shown
    /// yard's operator, and the yard serves the calls to such a window.
    pub(crate) fn telemetry_offered(&self) -> bool {
        self.model
            .as_ref()
            .is_some_and(|model| model.telemetry_offered())
    }

    /// The yard's telemetry page in its web view, where the view answers:
    /// what the read-only sentence's Open takes to the browser. None
    /// where the yard has no view, or it does not answer.
    fn telemetry_page_url(&self) -> Option<String> {
        // The probe answered at this address, so it parses: the same
        // reading, not another.
        match (self.view_base(), self.view_up_now()) {
            (Some(base), Some(Reach::Up)) => Some(
                Address::parse_view(&base)
                    .expect("the web view answered at this address")
                    .telemetry_url(),
            ),
            _ => None,
        }
    }

    /// The yard's telemetry switch on the Yard view's Telemetry, for the
    /// operator's window alone on a yard that serves the calls, as bands.
    /// The switch's band, named `name`: its lamp and state, Turn on or Turn
    /// off at its right end, and under it the consent words it is turned on
    /// under, which stay in view as the Shell cards sentence does. While it
    /// is on, the install id's band with a copy of it, and the next
    /// request's with the payload as the yard returns it under it and the
    /// deletion sentence, the last of the consent words, after it. Nothing
    /// turns on without the press. Where the yard refused the change from
    /// where the window reaches it, the state, the id and the payload stand
    /// read-only, with the yard's web view to change the switch in at the
    /// switch's band's end. Where the preview could not be read, why, with
    /// try again.
    pub(crate) fn telemetry_setting(
        &self,
        name: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<Thing> {
        let switch =
            Thing::new("telemetry band", &name, palette).tip("the yard's opt-in telemetry switch");
        let Some(model) = self.model.as_ref() else {
            return vec![switch.quiet_value("the yard is not open yet", palette)];
        };
        let Some(preview) = model.telemetry_preview() else {
            let said = model
                .telemetry_notice()
                .unwrap_or("reading the telemetry switch…");
            let mut switch = switch;
            switch.value = Some(
                div()
                    .debug_selector(|| "telemetry notice".to_string())
                    .child(said.to_string())
                    .into_any_element(),
            );
            switch.right.push(
                Button::new("telemetry again")
                    .outline()
                    .small()
                    .label("try again")
                    .debug_selector(|| "telemetry again".to_string())
                    .on_click(cx.listener(|this, _, _, cx| this.telemetry_retry(cx)))
                    .into_any_element(),
            );
            return vec![switch];
        };
        let on = preview.telemetry == "on";
        let mut switch = switch;
        switch.lamp = Some(match (self.telemetry_said.is_some(), on) {
            (true, _) => Lamp::Failed,
            (false, true) => Lamp::Ok,
            (false, false) => Lamp::Off,
        });
        switch.tone = match on {
            true => Tone::Plain,
            false => Tone::Quiet,
        };
        switch.under = Some(
            div()
                .debug_selector(|| "telemetry state".to_string())
                .child(model::telemetry_state(preview))
                .into_any_element(),
        );
        // The switch's buttons, or what its change is underway as, or the
        // read-only sentence where the yard refused the change.
        match (model.telemetry_read_only(), self.telemetry_busy) {
            (true, _) => {
                switch.right.push(
                    meta_line(model::TELEMETRY_READ_ONLY.to_string(), palette)
                        .debug_selector(|| "telemetry read only".to_string())
                        .into_any_element(),
                );
                if let Some(url) = self.telemetry_page_url() {
                    let open = self.means.open.clone();
                    switch.right.push(
                        kit_link("telemetry open".to_string(), "Open")
                            .on_click(move |_, _, cx| (open)(&url, cx))
                            .into_any_element(),
                    );
                }
            }
            (false, Some(turning)) => {
                switch.right.push(
                    meta_line(
                        match turning {
                            true => "Turning on…",
                            false => "Turning off…",
                        }
                        .to_string(),
                        palette,
                    )
                    .debug_selector(|| "telemetry busy".to_string())
                    .into_any_element(),
                );
            }
            (false, None) => {
                let (id, label, turns) = match on {
                    true => ("telemetry off", "Turn off", false),
                    false => ("telemetry on", "Turn on", true),
                };
                switch.right.push(
                    Button::new(id)
                        .outline()
                        .small()
                        .label(label.to_string())
                        .debug_selector(move || id.to_string())
                        .on_click(cx.listener(move |this, _, _, cx| this.telemetry_turn(turns, cx)))
                        .into_any_element(),
                );
            }
        }
        // The consent words the switch is turned on under, as every surface
        // shares them.
        switch.below.push(
            div()
                .debug_selector(|| "telemetry consent".to_string())
                .flex()
                .flex_col()
                .gap_2()
                .text_sm()
                .text_color(palette.faint)
                .child(model::TELEMETRY_QUESTIONS.to_string())
                .child(model::TELEMETRY_PROFILE.to_string())
                .child(model::TELEMETRY_ID_SENTENCE.to_string())
                .into_any_element(),
        );
        if let Some(said) = &self.telemetry_said {
            switch.edge = Some(failed_edge(palette));
            switch.below.push(
                div()
                    .debug_selector(|| "telemetry said".to_string())
                    .text_color(palette.warn)
                    .child(said.clone())
                    .into_any_element(),
            );
        }
        let mut things = vec![switch];
        if !on {
            return things;
        }
        if !preview.install_id.is_empty() {
            let copied = self.telemetry_copied.as_deref() == Some(preview.install_id.as_str());
            let mut id = Thing::new("telemetry id band", INSTALL_ID, palette);
            id.value = Some(
                code_value(preview.install_id.clone(), cx)
                    .debug_selector(|| "telemetry id".to_string())
                    .into_any_element(),
            );
            id.right.push(
                Button::new("telemetry copy")
                    .outline()
                    .small()
                    .label(match copied {
                        true => "copied".to_string(),
                        false => "copy".to_string(),
                    })
                    .debug_selector(|| "telemetry copy".to_string())
                    .on_click(cx.listener(|this, _, _, cx| this.telemetry_copy(cx)))
                    .into_any_element(),
            );
            things.push(id);
        }
        let mut next = Thing::new("telemetry next band", NEXT_REQUEST, palette);
        next.value = Some(
            code_value(model::telemetry_next_request(preview), cx)
                .debug_selector(|| "telemetry next".to_string())
                .into_any_element(),
        );
        next.below.push(match model::telemetry_payload(preview) {
            Some(payload) => div()
                .debug_selector(|| "telemetry payload".to_string())
                .child(select::text(
                    select::key(("telemetry", "payload", &payload)),
                    super::ask::fenced(&payload),
                    &self.selection,
                ))
                .into_any_element(),
            None => meta_line(model::telemetry_no_batch(&preview.no_batch), palette)
                .debug_selector(|| "telemetry no batch".to_string())
                .into_any_element(),
        });
        // How its data is deleted is the last of the consent words, said
        // wherever a batch is previewed: in view, as the others are.
        next.below.push(
            div()
                .debug_selector(|| "telemetry deletion".to_string())
                .text_sm()
                .text_color(palette.faint)
                .child(model::TELEMETRY_DELETION.to_string())
                .into_any_element(),
        );
        things.push(next);
        things
    }

    /// Turns the yard's telemetry on or off, as the entry's button
    /// names: the call is made only from this press, never on a read.
    /// Answered, the preview is read again for what changed; refused,
    /// the entry stands read-only where the yard takes no change from
    /// here, hides where both calls are refused down the link, and
    /// otherwise says the refusal of the press. Nothing underway is
    /// started twice, and a refused change is never made again by
    /// another path.
    pub(crate) fn telemetry_turn(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.telemetry_busy.is_some() || !self.telemetry_offered() {
            return;
        }
        if self
            .model
            .as_ref()
            .is_some_and(|model| model.telemetry_read_only())
        {
            return;
        }
        self.telemetry_busy = Some(on);
        self.telemetry_said = None;
        cx.notify();
        self.ask(
            cx,
            move |client, me| client.telemetry_set(on, me),
            move |this, changed, cx| {
                this.telemetry_busy = None;
                match changed {
                    Ok(_) => {
                        this.telemetry_said = None;
                        this.run(vec![Effect::Telemetry], cx);
                    }
                    Err(err) => {
                        let handled = this
                            .model
                            .as_mut()
                            .is_some_and(|model| model.telemetry_set_refused(&err));
                        if handled {
                            this.telemetry_said = None;
                            // Read-only wants the web view's probe for
                            // its Open: asked now that the sentence
                            // stands.
                            if this.telemetry_offered() {
                                this.view_probe(cx);
                            }
                        } else {
                            this.telemetry_said = Some(err.to_string());
                        }
                        cx.notify();
                    }
                }
            },
        );
    }

    /// Copies the install id to the clipboard: the button reads copied
    /// while the id stands. Nothing where no preview is read.
    pub(crate) fn telemetry_copy(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self
            .model
            .as_ref()
            .and_then(|model| model.telemetry_preview())
            .map(|preview| preview.install_id.clone())
        else {
            return;
        };
        if id.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(id.clone()));
        self.telemetry_copied = Some(id);
        cx.notify();
    }

    /// Tries the preview again, after it could not be read.
    pub(crate) fn telemetry_retry(&mut self, cx: &mut Context<Self>) {
        if !self.telemetry_offered() {
            return;
        }
        self.run(vec![Effect::Telemetry], cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;

    /// Each entry stands in one group of the list and in the list's order,
    /// whatever the window lists, and no group stands with nothing in it.
    #[test]
    fn every_entry_is_in_one_group() {
        let all = grouped(&YardEntry::ALL);
        assert_eq!(
            all,
            [
                (
                    Group::Agents,
                    vec![
                        YardEntry::Providers,
                        YardEntry::Groups,
                        YardEntry::Routing,
                        YardEntry::AgentsYou,
                    ]
                ),
                (
                    Group::ThisYard,
                    vec![
                        YardEntry::Connection,
                        YardEntry::Telemetry,
                        YardEntry::StartAtLogin,
                    ]
                ),
            ]
        );
        let flat = |groups: Vec<(Group, Vec<YardEntry>)>| -> Vec<YardEntry> {
            groups
                .into_iter()
                .flat_map(|(_, entries)| entries)
                .collect()
        };
        assert_eq!(flat(all), YardEntry::ALL, "a step goes down the list");
        assert_eq!(
            grouped(&[YardEntry::Connection]),
            [(Group::ThisYard, vec![YardEntry::Connection])]
        );
        assert_eq!(grouped(&[]), []);
        assert_ne!(Group::Agents.key(), Group::ThisYard.key());
    }

    #[test]
    fn the_view_has_seven_entries_and_a_step_goes_round_the_ones_listed() {
        assert_eq!(
            YardEntry::ALL.map(YardEntry::title),
            [
                "Providers",
                "Agent Groups",
                "Routing",
                "Agents & You",
                "Connection",
                "Telemetry",
                "Start at Login"
            ]
        );
        assert_eq!(YardEntry::default(), YardEntry::Providers);
        let all = YardEntry::ALL;
        let mut entry = YardEntry::Providers;
        let mut seen = Vec::new();
        for _ in 0..8 {
            entry = step(&all, entry, 1);
            seen.push(entry);
        }
        assert_eq!(
            seen,
            [
                YardEntry::Groups,
                YardEntry::Routing,
                YardEntry::AgentsYou,
                YardEntry::Connection,
                YardEntry::Telemetry,
                YardEntry::StartAtLogin,
                YardEntry::Providers,
                YardEntry::Groups
            ]
        );
        // A step back undoes a step forward, from every entry.
        for entry in all {
            assert_eq!(step(&all, step(&all, entry, 1), -1), entry);
            assert_eq!(step(&all, step(&all, entry, -1), 1), entry);
        }
        // A list of one stays where it is, and a step from an entry the
        // list has not goes to its first.
        let one = [YardEntry::Connection];
        assert_eq!(step(&one, YardEntry::Connection, 1), YardEntry::Connection);
        assert_eq!(step(&one, YardEntry::Connection, -1), YardEntry::Connection);
        assert_eq!(step(&one, YardEntry::Routing, 1), YardEntry::Connection);
    }

    /// An entry is listed where one of its rows is drawn for the window:
    /// the operator's three where the yard answers and serves Providers to
    /// it, Agents & you and Connection for every window, the yard away or
    /// not, Telemetry where the yard answers and serves its calls to the
    /// window, and Start at login for a yard of this machine with a service
    /// manager, the yard away or not. Read from the rows' conditions, not
    /// from a table of windows.
    #[test]
    fn an_entry_is_listed_where_one_of_its_rows_is_drawn_for_the_window() {
        use YardEntry::{
            AgentsYou, Connection, Groups, Providers, Routing, StartAtLogin, Telemetry,
        };
        let facts = |live, providers, telemetry| Facts {
            live,
            providers,
            telemetry,
            login: false,
        };
        let near = |live, providers, telemetry| Facts {
            login: true,
            ..facts(live, providers, telemetry)
        };
        // An operator on a yard that serves Providers and Telemetry, and
        // answers.
        assert_eq!(
            listed(facts(true, true, true)),
            [Providers, Groups, Routing, AgentsYou, Connection, Telemetry]
        );
        // An operator on a yard from before Providers and Telemetry: their
        // pages are not drawn, and Agents & you's and Connection's rows
        // are. A window that is not the operator's is offered neither, so
        // it lists the same: Agents & you says where its settings are
        // changed.
        assert_eq!(listed(facts(true, false, false)), [AgentsYou, Connection]);
        // A hosted yard serves the telemetry calls to no request down the
        // link, and Providers all the same.
        assert_eq!(
            listed(facts(true, true, false)),
            [Providers, Groups, Routing, AgentsYou, Connection]
        );
        // A yard from before Providers that serves Telemetry.
        assert_eq!(
            listed(facts(true, false, true)),
            [AgentsYou, Connection, Telemetry]
        );
        // The yard away: only what needs no answer from it. Agents & you
        // is read through yardr on the yard's home, or is its sentence.
        assert_eq!(listed(facts(false, true, true)), [AgentsYou, Connection]);
        assert_eq!(listed(facts(false, false, false)), [AgentsYou, Connection]);
        // A yard of this machine whose system has a service manager: all
        // seven, Start at login last, and it stays while the yard is away.
        assert_eq!(
            listed(near(true, true, true)),
            [
                Providers,
                Groups,
                Routing,
                AgentsYou,
                Connection,
                Telemetry,
                StartAtLogin
            ]
        );
        assert_eq!(
            listed(near(false, true, true)),
            [AgentsYou, Connection, StartAtLogin]
        );
    }

    /// The entry shown is the one chosen while it is listed, and else the
    /// first listed; the chosen one stays the window's, so it is back when
    /// it is listed again.
    #[test]
    fn the_entry_shown_falls_to_the_first_listed_where_its_own_went() {
        use YardEntry::{AgentsYou, Connection, Groups, Providers, Routing};
        let all = [Providers, Groups, Routing, AgentsYou, Connection];
        let away = [AgentsYou, Connection];
        assert_eq!(shown(Groups, &all), Groups);
        assert_eq!(shown(Groups, &away), AgentsYou);
        assert_eq!(shown(Connection, &away), Connection);
        assert_eq!(shown(Routing, &all), Routing);
    }

    /// The Yard entries' count lines say what their rows show, once the
    /// yard has said, and nothing where no row has a count.
    #[test]
    fn entry_count_lines_say_what_their_rows_show() {
        assert_eq!(
            agents_you_count(Some(1), Some(false)).as_deref(),
            Some("Show me \u{b7} shell cards off")
        );
        assert_eq!(
            agents_you_count(Some(3), Some(true)).as_deref(),
            Some("Just report \u{b7} shell cards on")
        );
        assert_eq!(agents_you_count(Some(0), None).as_deref(), Some("Guide me"));
        assert_eq!(
            agents_you_count(None, Some(false)).as_deref(),
            Some("shell cards off")
        );
        assert_eq!(agents_you_count(None, None), None);
        assert_eq!(telemetry_count(Some("on")).as_deref(), Some("on"));
        assert_eq!(telemetry_count(Some("off")).as_deref(), Some("off"));
        assert_eq!(telemetry_count(None), None);
        assert_eq!(start_at_login_count(Some(true)).as_deref(), Some("on"));
        assert_eq!(start_at_login_count(Some(false)).as_deref(), Some("off"));
        assert_eq!(start_at_login_count(None), None);
    }

    /// The head says under the pointer the yard's name as the switcher lists
    /// it, how the yard is reached and how it stands, which tells a window
    /// that is not its operator so: a yard of this machine, one paired at an
    /// address, and a hosted yard of another account, which the person
    /// reaches as a member.
    #[test]
    fn the_head_names_the_yard_how_it_is_reached_and_how_it_stands() {
        let head = |yard: &settings::Yard, state: &str| {
            yard_head(
                yard.title(),
                Some(Footplate::yard_reach(yard)),
                Some(state.to_string()),
            )
        };
        let near = settings::Yard {
            name: "this machine".into(),
            ..Default::default()
        };
        assert_eq!(
            head(&near, "Stopped"),
            "this machine \u{b7} by this run's socket \u{b7} Stopped"
        );
        let paired = settings::Yard {
            name: "airy".into(),
            address: "airy.local:8789".into(),
            token_file: "airy.token".into(),
            ..Default::default()
        };
        assert_eq!(
            head(&paired, "Running"),
            "airy \u{b7} airy.local:8789 \u{b7} Running"
        );
        let member = settings::Yard {
            name: "plantime".into(),
            address: "my.yardr.dev".into(),
            token_file: "plantime.token".into(),
            session_file: "plantime.session".into(),
            account: "chris@example.com".into(),
            edge_yard: "ana/plantime".into(),
            ..Default::default()
        };
        assert_eq!(
            head(&member, "Running \u{b7} you are not its operator"),
            "plantime — member of ana's yard \u{b7} my.yardr.dev · signed in as \
             chris@example.com \u{b7} Running \u{b7} you are not its operator"
        );
        // A yard the environment names is told whole in its name, with no
        // reach of its own.
        assert_eq!(
            yard_head("the yard at airy.local:8789".into(), None, None),
            "the yard at airy.local:8789"
        );
    }
}
