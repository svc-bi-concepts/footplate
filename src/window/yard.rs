//! The Yard view's own: the entries its list column holds and which of
//! them a window lists, the head of the open yard over them, and the pages
//! that came from the settings, where a row changes with the open yard.
//! The view itself, its tile and two of the operator's pages (Agent Groups
//! and Routing) are [`super::agents`]'s, Providers is
//! [`super::providers`]'s, and Teammates, Grants and Pair a Phone are
//! [`super::access`]'s; Reach From Anywhere is [`super::edge`]'s.
//!
//! An entry is listed where at least one of its rows is drawn for the
//! window, by each row's own condition ([`listed`]): Agents & You and
//! Connection for every window, the yard away or not; what is drawn from the
//! yard's answers where it answers, or did in this run and is asked again;
//! and Start at Login for a yard of this machine whose system has a service
//! manager, the yard away or not.
//! The entry shown is the one picked while it is listed, else the first
//! listed ([`shown`]).

use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, Focusable as _, FontWeight, SharedString,
    Stateful, Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{Disableable as _, Icon, IconName, Sizable as _, input::InputState};

use super::Footplate;
use super::chrome::{fault_line, field_row, noted, setting_help, under_row};
use super::keys::{MAC, spell};
use super::metrics::{
    AGENTS_LIST, BUILD_COLUMN, FORM_WIDTH, HEAD_INSET, HEAD_TRAIL, RADIUS_CONTROL, build_column,
    pane_width_at,
};
use super::providers::meta_line;
use super::state::SwitchFor;
use super::ui::{
    band, button_bezel, button_plain, group, group_row, input as kit_input, measure, segmented,
    setting_note, switch, text_measured, tip_of, tip_words, tipped, tipped_row, yard_mark,
};
use super::words::{begun, capital};
use super::yards::status_line;
use crate::api::{Address, Reach, TelemetryPreview};
use crate::model::{self, Effect, Model, Selected};
use crate::select;
use crate::setup;
use crate::theme::{Palette, TYPE_CODE, TYPE_LABEL, TYPE_META};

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
    /// the yard's switches under them.
    AgentsYou,
    /// The people of the yard, with who stands where and their Invite.
    Teammates,
    /// What the yard's agents may call outside it, and who holds each.
    Grants,
    /// A pairing of one more device of the operator's.
    PairPhone,
    /// Connecting the yard to its edge, where it is known not to be
    /// connected: a phone paired there reaches it from any network.
    Edge,
    /// The yard's depots: the folders and repositories its work is done in,
    /// added, changed and removed through the yardr of the yard's home.
    Depots,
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
    pub const ALL: [YardEntry; 12] = [
        YardEntry::Providers,
        YardEntry::Groups,
        YardEntry::Routing,
        YardEntry::AgentsYou,
        YardEntry::Teammates,
        YardEntry::Grants,
        YardEntry::PairPhone,
        YardEntry::Edge,
        YardEntry::Depots,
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
            YardEntry::Teammates => "Teammates",
            YardEntry::Grants => "Grants",
            YardEntry::PairPhone => "Pair a Phone",
            // Short of the page's own title, which the column has no room for.
            YardEntry::Edge => "Reach From Anywhere",
            YardEntry::Depots => "Depots",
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
            YardEntry::Teammates => "teammates",
            YardEntry::Grants => "grants",
            YardEntry::PairPhone => "pairing",
            YardEntry::Edge => "edge",
            YardEntry::Depots => "depots",
            YardEntry::Connection => "connection",
            YardEntry::Telemetry => "telemetry",
            YardEntry::StartAtLogin => "start-at-login",
        }
    }

    /// The pane of People & Access the entry shows, none for another's.
    pub(crate) fn people(self) -> Option<Selected> {
        match self {
            YardEntry::Teammates => Some(Selected::Teammates),
            YardEntry::Grants => Some(Selected::Grants),
            YardEntry::PairPhone => Some(Selected::Pairing),
            YardEntry::Edge => Some(Selected::Edge),
            _ => None,
        }
    }

    /// The entry of a pane of People & Access.
    pub(crate) fn of_people(pane: &Selected) -> Option<YardEntry> {
        Self::ALL
            .into_iter()
            .find(|entry| entry.people().as_ref() == Some(pane))
    }

    /// Whether the entry's row keeps the room of a line under its name while
    /// it says none: the line comes with an answer, and the rows under it
    /// must not move from the pointer then. The others have none to come and
    /// stand at one line's height, and so does Agents & You for who is not
    /// the yard's `operator`: its line is the operator's own settings.
    pub(crate) fn keeps_line(self, operator: bool) -> bool {
        match self {
            YardEntry::Grants | YardEntry::PairPhone | YardEntry::Connection => false,
            YardEntry::AgentsYou => operator,
            _ => true,
        }
    }

    /// The selector of the entry's row.
    pub(crate) fn row(self) -> String {
        match self.people() {
            Some(_) => format!("row {}", self.key()),
            None => format!("agents entry {}", self.key()),
        }
    }
}

/// The groups the list's entries stand in, by what they are about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    /// What runs the work, and how it works with the person.
    Agents,
    /// Who and what has a way into the yard.
    People,
    /// The yard itself, and how this machine reaches it.
    ThisYard,
}

impl Group {
    pub(crate) const ALL: [Group; 3] = [Group::Agents, Group::People, Group::ThisYard];

    /// The group's head in the list.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Group::Agents => "Agents",
            Group::People => "People & Access",
            Group::ThisYard => "This Yard",
        }
    }

    /// The word the head's debug selector stands under.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Group::Agents => "yard-agents",
            Group::People => "yard-people",
            Group::ThisYard => "yard-this",
        }
    }

    fn of(entry: YardEntry) -> Group {
        match entry {
            YardEntry::Providers
            | YardEntry::Groups
            | YardEntry::Routing
            | YardEntry::AgentsYou => Group::Agents,
            YardEntry::Teammates | YardEntry::Grants | YardEntry::PairPhone | YardEntry::Edge => {
                Group::People
            }
            YardEntry::Depots
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => Group::ThisYard,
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
/// has no service manager (`Footplate::login_offered`), whether the window
/// is the operator's, whether it is offered the pairing
/// (`Model::pair_offered`), and whether the connecting to the edge
/// (`Model::edge_offered`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Facts {
    /// The yard answers, or it did in this run and is asked again: what was
    /// last seen of it still stands.
    pub held: bool,
    pub providers: bool,
    pub telemetry: bool,
    pub login: bool,
    pub operator: bool,
    pub pairing: bool,
    pub edge: bool,
    /// Routing was picked, and this window is not told the routes, or not
    /// yet: it stays, and its page says which.
    pub routing_kept: bool,
}

/// The entries the window lists, in the list's order: each where at least
/// one of its rows is drawn for it, by that row's own condition.
pub(crate) fn listed(facts: Facts) -> Vec<YardEntry> {
    YardEntry::ALL
        .into_iter()
        .filter(|entry| match entry {
            // Each page is drawn from the yard's answers to the operator,
            // and stands as last seen while the yard reconnects, so that a
            // moment's loss takes no form away.
            YardEntry::Providers | YardEntry::Groups => facts.held && facts.providers,
            // Picked, it stands on as another yard is shown that is still
            // asked, or that does not tell this person.
            YardEntry::Routing => facts.held && (facts.providers || facts.routing_kept),
            // Agents & you is read through the yardr of the yard's home,
            // which needs no answer from the yard, or says in a sentence
            // where it is changed; the web view and the run base are drawn
            // for every window (of the one yard the environment names, each
            // as the line that says none is kept), and neither asks the yard.
            YardEntry::AgentsYou | YardEntry::Connection => true,
            // Read by the yard's operator alone; a yard too old for one
            // says so in its page.
            YardEntry::Teammates | YardEntry::Grants => facts.held && facts.operator,
            // So are the depots; those of a yard at an address are listed as
            // the yard tells of them, and changed where it runs.
            YardEntry::Depots => facts.held && facts.operator,
            YardEntry::PairPhone => facts.held && facts.pairing,
            YardEntry::Edge => facts.held && facts.edge,
            // The switch is drawn from the yard's answer to the operator.
            YardEntry::Telemetry => facts.held && facts.telemetry,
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
    (!words.is_empty()).then(|| words.join(", "))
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

/// The labels a page has that another says too, or that stands in two rows.
const WORKING_STYLE: &str = "Working style";
const TELEMETRY: &str = "Telemetry";
pub(crate) const LOGIN: &str = "Start at login";
pub(crate) const WEB_VIEW: &str = "Web view";

/// What Connection says of the one yard the environment names.
const UNKEPT: &str = "FOOTPLATE_YARD is set, and this window is of the one yard it names: its web view and its run base are not kept.";

/// A value in the code face, whole on as many lines as it takes.
fn code_value(value: String, palette: Palette, cx: &App) -> Div {
    div()
        .min_w_0()
        .text_size(rems(TYPE_CODE))
        .text_color(palette.faint)
        .when_some(select::mono(cx), |el, mono| el.font_family(mono))
        .child(value)
}

/// The view's own pages, one column of `groups` as wide as a form.
fn page_of(groups: impl IntoIterator<Item = Div>) -> Vec<Div> {
    let groups = div().w_full().flex().flex_col().gap_5().children(groups);
    vec![measure(FORM_WIDTH, false, groups).flex_none()]
}

/// The least width a typed field keeps beside what stands at its end, in
/// rems: past that the buttons stand under it.
const FIELD_LEAST: f32 = 15.;

/// A setting that is typed: its label and what it is for, the field under
/// them as wide as the row, and `acts` at the field's end.
fn typed_row(
    id: &str,
    label: &str,
    help: &str,
    field: Div,
    acts: Vec<AnyElement>,
    first: bool,
    palette: Palette,
) -> Div {
    let row = group_row(id.to_string(), first, palette)
        .flex_col()
        .items_start()
        .gap_2()
        .py_3()
        .child(
            div()
                .w_full()
                .text_size(rems(TYPE_LABEL))
                .child(label.to_string())
                .child(meta_line(help.to_string(), palette)),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(field.flex_1().min_w(rems(FIELD_LEAST)))
                .when(!acts.is_empty(), |el| {
                    el.child(div().flex_none().ml_auto().flex().gap_2().children(acts))
                }),
        );
    div().w_full().child(row)
}

/// The Save at the end of a field that differs from what is kept, whose
/// key is Return in the field.
fn save_button(
    id: &str,
    busy: bool,
    save: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let tip = tip_of("Save", Some(spell("enter", MAC)));
    tipped(button_bezel(id.to_string(), "Save"), id, tip)
        .disabled(busy)
        .on_click(save)
        .into_any_element()
}

/// What a Connection row is drawn from: the setting's key (`view` or
/// `run`, which its selectors stand under), its label and what it is for,
/// its field, what is typed in it and what is kept, the address in effect
/// where there is one, and what a save came to.
pub(crate) struct AddressRow<'a> {
    pub key: &'static str,
    pub label: &'a str,
    pub help: &'a str,
    pub field: &'a gpui::Entity<InputState>,
    pub typed: String,
    pub kept: &'a str,
    pub effect: Option<String>,
    /// What stands for an address where none is in effect.
    pub none: &'a str,
    pub said: Option<&'a String>,
}

/// The words of the address in effect, where the field does not say it
/// already: none where what is kept stands in the field and nothing else is
/// typed over it, or where it is empty and its hint is that address.
fn effect_words(typed: &str, kept: &str, effect: Option<&str>, none: &str) -> Option<String> {
    let (typed, kept) = (typed.trim(), kept.trim());
    let says_none = typed.is_empty() && effect.is_none();
    (typed != kept || says_none).then(|| format!("In effect: {}", effect.unwrap_or(none)))
}

/// A Connection row: the field, Save while what is typed is not what is
/// kept, Use Default where an address is kept, the address in effect under
/// them, and what a save came to.
pub(crate) fn address_row(
    row: AddressRow<'_>,
    first: bool,
    palette: Palette,
    save: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    reset: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let key = row.key;
    let mut acts = Vec::new();
    if row.typed.trim() != row.kept.trim() {
        acts.push(save_button(&format!("{key} save"), false, save));
    }
    if !row.kept.trim().is_empty() {
        acts.push(
            button_plain(format!("{key} reset"), "Use Default")
                .on_click(reset)
                .into_any_element(),
        );
    }
    let effect = effect_words(&row.typed, row.kept, row.effect.as_deref(), row.none);
    let field = div()
        .debug_selector(move || format!("{key} address"))
        .child(kit_input(row.field));
    typed_row(
        &format!("{key} band"),
        row.label,
        row.help,
        field,
        acts,
        first,
        palette,
    )
    .children(effect.map(|words| {
        let words = text_measured(&format!("{key} effect"), words);
        under_row(
            div()
                .debug_selector(move || format!("{key} effect"))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words),
        )
    }))
    .children(
        row.said
            .map(|said| under_row(fault_line(&format!("{key} said"), said.clone(), palette))),
    )
}

impl Footplate {
    /// Whether a yard is open in the window: it was read, or it is away
    /// (never reached, or gone since). The first run has none.
    pub(crate) fn yard_open(&self) -> bool {
        self.first_run.is_none() && (self.model.is_some() || self.down.is_some())
    }

    /// Whether the open yard answers, or is away for the moment and asked
    /// again ([`Footplate::reconnecting`]).
    pub(crate) fn answers_or_tries(&self) -> bool {
        self.down.is_none() || self.reconnecting()
    }

    /// The entries the window lists now ([`listed`]).
    pub(crate) fn yard_entries(&self) -> Vec<YardEntry> {
        listed(Facts {
            held: self.answers_or_tries(),
            providers: self.model.as_ref().is_some_and(Model::providers_offered),
            telemetry: self.telemetry_offered(),
            login: self.login_offered(),
            operator: self.model.as_ref().is_some_and(Model::is_operator),
            pairing: self.model.as_ref().is_some_and(Model::pair_offered),
            edge: self.model.as_ref().is_some_and(Model::edge_offered),
            routing_kept: self.agents_entry == YardEntry::Routing,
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
        agents_you_count(style, self.yard_switch_shown(&model::YARD_SWITCHES[0]))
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
                    .max_w(px(build_column(
                        self.panel_spots.window().width,
                        self.settings.rem().into(),
                    ))),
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

    /// The open yard, as the button that opens another: its mark in its own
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
        let status = status_line(&self.switch_now(), &self.standing(), palette);
        let state = yard_head(status.words, None, status.under.map(str::to_string));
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
            .child(yard_mark(&self.yard, palette).debug_selector(|| "yard head dot".to_string()))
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
                    .active(|el| el.bg(palette.open))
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
    /// and the line they know about you, with the yard's switches in a
    /// group of their own. A yard of this machine is read and set through the
    /// yardr of its home; one at an address keeps its style and about line
    /// where it runs, and the page says whose they are, read-only. A
    /// switch turns there only where Settings told its key. The styles
    /// are `listed` one under the other where the pane has no room for them
    /// side by side.
    pub(crate) fn agents_you_page(
        &self,
        listed: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let switch_for = self.switch_for();
        let operator = self.model.as_ref().is_some_and(Model::is_operator);
        // They turn by the yard's call, so on a yard at an address too, where
        // the page's own rows are read-only. An entry that names no yard
        // home changes nothing.
        let switches = self.yard_switches_group(palette, cx);
        let page = match switch_for {
            SwitchFor::NoHome => setting_note(
                "agents no home",
                "This entry names no yard home: nothing is read or changed.",
                palette,
            ),
            SwitchFor::Near(_) if operator => self.operator_group(listed, palette, cx),
            SwitchFor::Far | SwitchFor::Near(_) => {
                setting_note("agents read only", self.read_only_words(), palette)
            }
        };
        page_of(std::iter::once(page).chain(switches))
    }

    /// The group of the operator's own settings: the style, which is saved
    /// as it is picked, and the line about them; or, before they are read,
    /// what the read came to.
    fn operator_group(&self, listed: bool, palette: Palette, cx: &mut Context<Self>) -> Div {
        let group = group("agents you", palette);
        if !self.operator_read {
            // Why they could not be read, or why yardr is not there to run:
            // either is tried again.
            let said = match (&self.operator_said, &self.switch_note) {
                (Some(said), _) => Some(said),
                (None, Some(note)) if self.switch_program.is_none() && !self.switch_reading => {
                    Some(note)
                }
                (None, _) => None,
            };
            let row = |help: Option<AnyElement>, control: AnyElement| {
                field_row(
                    "agents style band",
                    WORKING_STYLE,
                    help,
                    control,
                    (true, false),
                    palette,
                )
            };
            return match said {
                Some(said) => group
                    .child(noted(row(
                        None,
                        button_bezel("agents again", "Try Again")
                            .on_click(cx.listener(|this, _, _, cx| this.operator_retry(cx)))
                            .into_any_element(),
                    )))
                    .child(under_row(fault_line("agents said", said.clone(), palette))),
                None => group.child(row(
                    Some(setting_help(
                        "agents asking",
                        "Asking yardr how agents work with you\u{2026}",
                        palette,
                    )),
                    div().into_any_element(),
                )),
            };
        }
        let chosen = self.operator_style;
        let busy = self.operator_busy.is_some();
        let codes = setup::STYLES.map(|(key, ..)| format!("agents style {key}"));
        let labels = codes
            .iter()
            .zip(setup::STYLES)
            .map(|(code, (_, label, _))| (code.as_str(), label));
        let styles = match listed {
            true => {
                let rows = labels.enumerate().map(|(at, (code, label))| {
                    let selector = code.to_string();
                    div()
                        .id(SharedString::from(selector.clone()))
                        .debug_selector(move || selector)
                        .min_h(rems(1.75))
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(RADIUS_CONTROL))
                        .hover(|style| style.bg(palette.under_pointer(false)))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.pick_operator_style(at, cx)),
                        )
                        .child(
                            Icon::new(IconName::Check)
                                .xsmall()
                                .flex_none()
                                .when(at != chosen, |el| el.invisible()),
                        )
                        .child(label)
                });
                div()
                    .debug_selector(|| "agents style list".to_string())
                    .children(rows)
                    .into_any_element()
            }
            false => {
                let segments: Vec<_> = labels.map(|(code, label)| (code, label, None)).collect();
                segmented(
                    "agents style",
                    &segments,
                    chosen,
                    cx.listener(|this, at: &usize, _, cx| this.pick_operator_style(*at, cx)),
                )
                .into_any_element()
            }
        };
        let said = |about: bool| {
            let said = self.operator_said.as_ref()?;
            (self.operator_about_said == about).then(|| {
                under_row(match self.operator_refused {
                    true => fault_line("agents said", said.clone(), palette),
                    false => setting_note("agents said", said.clone(), palette),
                })
            })
        };
        let mut acts = Vec::new();
        if self.operator_about_typed(cx) {
            acts.push(save_button(
                "agents save",
                busy,
                cx.listener(|this, _, _, cx| this.save_operator_about(cx)),
            ));
        }
        group
            .child(
                field_row(
                    "agents style band",
                    WORKING_STYLE,
                    Some(setting_help(
                        "agents style help",
                        setup::STYLES[chosen].2,
                        palette,
                    )),
                    div().when(busy, |el| el.opacity(0.5)).child(styles),
                    (true, true),
                    palette,
                )
                .py_3(),
            )
            .children(said(false))
            .child(typed_row(
                "agents about band",
                "About you",
                "One line that every agent of this yard knows about you",
                div()
                    .debug_selector(|| "agents about".to_string())
                    .child(kit_input(&self.operator_about)),
                acts,
                false,
                palette,
            ))
            .children(said(true))
    }

    /// The words a window that changes nothing of Agents & you reads.
    fn read_only_words(&self) -> String {
        format!(
            "Set by the operator on {}, with yardr settings set.",
            self.yard
        )
    }

    /// Start at login's page: the one switch, with what it starts, and what
    /// came of it.
    pub(crate) fn start_at_login_page(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        page_of([self.login_card(palette, cx)])
    }

    /// Connection's page: the yard's web view and its run base. Of the one
    /// yard the environment names neither is kept, and the page says so.
    pub(crate) fn connection_page(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        if self.settings.yard(&self.yard).is_none() {
            return page_of([setting_note("connection unkept", UNKEPT, palette)]);
        }
        let rows = group("connection rows", palette)
            .children(self.view_setting(palette, cx))
            .children(self.run_setting(palette, cx));
        // Both are kept in this machine's settings: what keeps a change from
        // the file is said here too.
        let unkept = self
            .unkept
            .as_ref()
            .map(|why| fault_line("connection said", format!("Not kept: {why}"), palette));
        page_of(std::iter::once(rows).chain(unkept))
    }

    /// The shown yard's web view, on the Yard view's Connection. A yard
    /// reached by pairing opens its pages once this names the address that
    /// yard's view is reached by.
    pub(crate) fn view_setting(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let entry = self.settings.yard(&self.yard)?;
        let help = match entry.usual_view(&self.env.socket) {
            Some(_) => "Where a note's pages open",
            None => {
                "Where a note's pages open. A yard behind the edge takes its browser address, https://<edge>/y/<name>/. Empty means no web view."
            }
        };
        Some(address_row(
            AddressRow {
                key: "view",
                label: WEB_VIEW,
                help,
                field: &self.view,
                typed: self.view.read(cx).value().to_string(),
                kept: &entry.web_view,
                effect: entry.view(&self.env.socket).map(str::to_string),
                none: "no web view",
                said: self.view_said.as_ref(),
            },
            true,
            palette,
            cx.listener(|this, _, window, cx| this.submit_view(window, cx)),
            cx.listener(|this, _, window, cx| this.usual_view(window, cx)),
        ))
    }

    /// The shown yard's run base, on the Yard view's Connection.
    pub(crate) fn run_setting(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let entry = self.settings.yard(&self.yard)?;
        let base = match entry.run_base.trim() {
            "" => self.run_usual(),
            kept => kept.to_string(),
        };
        Some(address_row(
            AddressRow {
                key: "run",
                label: "Run base",
                help: "Where a note's live pages run: the web view's host, unless another is set",
                field: &self.run,
                typed: self.run.read(cx).value().to_string(),
                kept: &entry.run_base,
                effect: (!base.is_empty()).then_some(base),
                none: "no run base",
                said: self.run_said.as_ref(),
            },
            false,
            palette,
            cx.listener(|this, _, window, cx| this.submit_run(window, cx)),
            cx.listener(|this, _, window, cx| this.usual_run(window, cx)),
        ))
    }

    /// Whether the web view's field holds another address than is kept.
    pub(crate) fn view_typed(&self, cx: &App) -> bool {
        let kept = self.settings.yard(&self.yard).map(|yard| &yard.web_view);
        kept.is_some_and(|kept| kept.trim() != self.view.read(cx).value().trim())
    }

    /// Whether the run base's field holds another address than is kept.
    pub(crate) fn run_typed(&self, cx: &App) -> bool {
        let kept = self.settings.yard(&self.yard).map(|yard| &yard.run_base);
        kept.is_some_and(|kept| kept.trim() != self.run.read(cx).value().trim())
    }

    /// Esc in one of the view's typed fields: what is typed stays in it, and
    /// leaving it this way keeps nothing, as Esc never did.
    pub(crate) fn escape_yard_field(&mut self, window: &Window, cx: &App) {
        self.yard_field_escaped = self.in_yard_field(window, cx);
    }

    /// Whether one of the view's typed fields has the keys.
    pub(crate) fn in_yard_field(&self, window: &Window, cx: &App) -> bool {
        [&self.view, &self.run, &self.operator_about]
            .into_iter()
            .any(|field| field.focus_handle(cx).is_focused(window))
    }

    /// Whether a field of the view that lost the keys was left by the person,
    /// which keeps what is typed: not by Esc, and not by the window's going
    /// behind another.
    pub(crate) fn yard_field_left(&mut self, window: &Window) -> bool {
        !std::mem::take(&mut self.yard_field_escaped) && window.is_window_active()
    }

    /// Whether the line about the operator is another than the yard keeps.
    pub(crate) fn operator_about_typed(&self, cx: &App) -> bool {
        self.operator_read
            && self.operator_kept.note.trim() != self.operator_about.read(cx).value().trim()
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

    /// Telemetry's page, for the operator's window alone on a yard that
    /// serves the calls. The switch with its state, and under it the consent
    /// words it is turned on under, which stay in view as a switch's
    /// sentence does. While it is on, the install id with a copy of it, and
    /// the next request with how its data is deleted, the last of the
    /// consent words, over the payload as the yard returns it. Nothing turns
    /// on without the press. Where the yard refused the change from where
    /// the window reaches it, the page says so first and the state, the id
    /// and the payload stand read-only, with the yard's web view to change
    /// the switch in. Where the preview could not be read, why, with Try
    /// Again.
    pub(crate) fn telemetry_page(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(model) = self.model.as_ref() else {
            return page_of([setting_note(
                "telemetry closed",
                "The yard is not open yet.",
                palette,
            )]);
        };
        let rows = group("telemetry rows", palette);
        let Some(preview) = model.telemetry_preview() else {
            let notice = model.telemetry_notice();
            let row = |help: Option<AnyElement>| {
                field_row(
                    "telemetry band",
                    TELEMETRY,
                    help,
                    button_bezel("telemetry again", "Try Again")
                        .on_click(cx.listener(|this, _, _, cx| this.telemetry_retry(cx))),
                    (true, false),
                    palette,
                )
            };
            return page_of([match notice {
                Some(notice) => rows.child(noted(row(None))).child(under_row(fault_line(
                    "telemetry notice",
                    begun(notice),
                    palette,
                ))),
                None => rows.child(row(Some(setting_help(
                    "telemetry notice",
                    "Reading the telemetry switch\u{2026}",
                    palette,
                )))),
            }]);
        };
        let on = preview.telemetry == "on";
        let read_only = model.telemetry_read_only();
        let help = match self.telemetry_busy.filter(|_| !read_only) {
            Some(turning) => setting_help(
                "telemetry busy",
                match turning {
                    true => "Turning on\u{2026}",
                    false => "Turning off\u{2026}",
                },
                palette,
            ),
            None => setting_help(
                "telemetry state",
                capital(&model::telemetry_state(preview)),
                palette,
            ),
        };
        let control = match (read_only, self.telemetry_page_url()) {
            (false, _) => {
                let tip = match on {
                    true => "Turn Off",
                    false => "Turn On",
                };
                switch(
                    "telemetry",
                    self.telemetry_busy.unwrap_or(on),
                    Some(tip_of(tip, None)),
                    cx.listener(move |this, _: &bool, window, cx| {
                        // The kit's Switch takes the focus with a press: the
                        // window's keys go back to the window.
                        window.focus(&this.focus, cx);
                        this.telemetry_turn(!on, cx);
                    }),
                )
                .into_any_element()
            }
            (true, Some(url)) => {
                let open = self.means.open.clone();
                tipped(
                    button_bezel("telemetry open", "Open"),
                    "telemetry open",
                    tip_words("Opens the yard's telemetry page in your browser"),
                )
                .on_click(move |_, _, cx| (open)(&url, cx))
                .into_any_element()
            }
            (true, None) => div().into_any_element(),
        };
        let consent = div()
            .debug_selector(|| "telemetry consent".to_string())
            .flex()
            .flex_col()
            .gap_2()
            .child(setting_note(
                "telemetry questions",
                model::TELEMETRY_QUESTIONS,
                palette,
            ))
            .child(setting_note(
                "telemetry profile",
                model::TELEMETRY_PROFILE,
                palette,
            ))
            .child(setting_note(
                "telemetry id words",
                model::TELEMETRY_ID_SENTENCE,
                palette,
            ));
        let rows = rows
            .child(noted(field_row(
                "telemetry band",
                TELEMETRY,
                Some(help),
                control,
                (true, false),
                palette,
            )))
            .children(
                self.telemetry_said
                    .clone()
                    .map(|said| under_row(fault_line("telemetry said", said, palette))),
            )
            .child(under_row(consent));
        let first = read_only
            .then(|| setting_note("telemetry read only", model::TELEMETRY_READ_ONLY, palette));
        let sent = on.then(|| self.telemetry_sent(preview, palette, cx));
        page_of(first.into_iter().chain([rows]).chain(sent))
    }

    /// What a yard whose telemetry is on sends: the install id and the next
    /// request.
    fn telemetry_sent(
        &self,
        preview: &TelemetryPreview,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let named = !preview.install_id.is_empty();
        let id = named.then(|| {
            let copied = self.telemetry_copied.as_deref() == Some(preview.install_id.as_str());
            field_row(
                "telemetry id band",
                "Install ID",
                Some(
                    code_value(preview.install_id.clone(), palette, cx)
                        .debug_selector(|| "telemetry id".to_string())
                        .into_any_element(),
                ),
                button_bezel(
                    "telemetry copy",
                    match copied {
                        true => "Copied",
                        false => "Copy",
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| this.telemetry_copy(cx))),
                (true, false),
                palette,
            )
        });
        let batch = match model::telemetry_payload(preview) {
            Some(payload) => div()
                .debug_selector(|| "telemetry payload".to_string())
                .child(select::text(
                    select::key(("telemetry", "payload", &payload)),
                    super::ask::fenced(&payload),
                    &self.selection,
                )),
            None => setting_note(
                "telemetry no batch",
                capital(&model::telemetry_no_batch(&preview.no_batch)),
                palette,
            ),
        };
        group("telemetry sent", palette)
            .children(id)
            .child(noted(field_row(
                "telemetry next band",
                "Next request",
                Some(setting_help(
                    "telemetry next",
                    capital(&model::telemetry_next_request(preview)),
                    palette,
                )),
                div(),
                (!named, false),
                palette,
            )))
            .child(under_row(setting_note(
                "telemetry deletion",
                model::TELEMETRY_DELETION,
                palette,
            )))
            .child(under_row(batch))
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
                    Group::People,
                    vec![
                        YardEntry::Teammates,
                        YardEntry::Grants,
                        YardEntry::PairPhone,
                        YardEntry::Edge,
                    ],
                ),
                (
                    Group::ThisYard,
                    vec![
                        YardEntry::Depots,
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
    fn the_view_has_twelve_entries_and_a_step_goes_round_the_ones_listed() {
        assert_eq!(
            YardEntry::ALL.map(YardEntry::title),
            [
                "Providers",
                "Agent Groups",
                "Routing",
                "Agents & You",
                "Teammates",
                "Grants",
                "Pair a Phone",
                "Reach From Anywhere",
                "Depots",
                "Connection",
                "Telemetry",
                "Start at Login"
            ]
        );
        assert_eq!(YardEntry::default(), YardEntry::Providers);
        let all = YardEntry::ALL;
        let mut entry = YardEntry::Providers;
        let mut seen = Vec::new();
        for _ in 0..13 {
            entry = step(&all, entry, 1);
            seen.push(entry);
        }
        assert_eq!(
            seen,
            [
                YardEntry::Groups,
                YardEntry::Routing,
                YardEntry::AgentsYou,
                YardEntry::Teammates,
                YardEntry::Grants,
                YardEntry::PairPhone,
                YardEntry::Edge,
                YardEntry::Depots,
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
            AgentsYou, Connection, Depots, Edge, Grants, Groups, PairPhone, Providers, Routing,
            StartAtLogin, Teammates, Telemetry,
        };
        let facts = |held, providers, telemetry| Facts {
            held,
            providers,
            telemetry,
            login: false,
            operator: false,
            pairing: false,
            edge: false,
            routing_kept: false,
        };
        let near = |held, providers, telemetry| Facts {
            login: true,
            ..facts(held, providers, telemetry)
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
        // Routing stays where it was picked, and its page says why it has
        // nothing; not while the yard is away.
        let kept = |held| Facts {
            routing_kept: true,
            ..facts(held, false, false)
        };
        assert_eq!(listed(kept(true)), [Routing, AgentsYou, Connection]);
        assert_eq!(listed(kept(false)), [AgentsYou, Connection]);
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
        // A yard of this machine whose system has a service manager: all of
        // these, Start at login last, and it stays while the yard is away.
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
        // The people, what the agents may call and the depots are the
        // operator's to read, the pairing where the yard is this machine's besides, and
        // none of them while the yard is away.
        let operator = |held, pairing| {
            listed(Facts {
                operator: true,
                pairing,
                ..facts(held, false, false)
            })
        };
        assert_eq!(
            operator(true, true),
            [AgentsYou, Teammates, Grants, PairPhone, Depots, Connection]
        );
        assert_eq!(
            operator(true, false),
            [AgentsYou, Teammates, Grants, Depots, Connection]
        );
        assert_eq!(operator(false, true), [AgentsYou, Connection]);
        // The edge's stands under the pairing's, where that is offered too.
        let edge = |held| {
            listed(Facts {
                operator: true,
                pairing: true,
                edge: true,
                ..facts(held, false, false)
            })
        };
        assert_eq!(
            edge(true),
            [
                AgentsYou, Teammates, Grants, PairPhone, Edge, Depots, Connection
            ]
        );
        assert_eq!(edge(false), [AgentsYou, Connection]);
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
            Some("Show Me, shell cards off")
        );
        assert_eq!(
            agents_you_count(Some(3), Some(true)).as_deref(),
            Some("Just Report, shell cards on")
        );
        assert_eq!(agents_you_count(Some(0), None).as_deref(), Some("Guide Me"));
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

    /// The address in effect is said where its field does not: over what is
    /// typed and not kept, and where there is none.
    #[test]
    fn an_address_in_effect_is_said_where_its_field_does_not() {
        let said =
            |typed: &str, kept: &str, effect| effect_words(typed, kept, effect, "no web view");
        let (usual, set) = ("http://localhost:8788", "https://my.yardr.dev/y/far/");
        assert_eq!(said("", "", Some(usual)), None);
        assert_eq!(said(set, set, Some(set)), None);
        let in_effect = |base: &str| Some(format!("In effect: {base}"));
        assert_eq!(said("http", "", Some(usual)), in_effect(usual));
        assert_eq!(said("", set, Some(set)), in_effect(set));
        assert_eq!(said("", "", None), in_effect("no web view"));
        assert_eq!(said("http", "", None), in_effect("no web view"));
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
            "this machine \u{b7} this run's socket \u{b7} Stopped"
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
            head(&member, "Running \u{b7} You are not its operator"),
            "plantime — member of ana's yard \u{b7} my.yardr.dev · signed in as \
             chris@example.com \u{b7} Running \u{b7} You are not its operator"
        );
        // A yard the environment names is told whole in its name, with no
        // reach of its own.
        assert_eq!(
            yard_head("the yard at airy.local:8789".into(), None, None),
            "the yard at airy.local:8789"
        );
    }

    #[test]
    fn agents_and_you_keeps_a_line_s_room_for_the_operator_alone() {
        assert!(YardEntry::AgentsYou.keeps_line(true));
        assert!(!YardEntry::AgentsYou.keeps_line(false));
        for operator in [true, false] {
            assert!(YardEntry::Telemetry.keeps_line(operator));
            assert!(!YardEntry::Connection.keeps_line(operator));
        }
    }
}
