//! The rail's Yard item and the view it opens, which the code calls the
//! Agents view: a list column of the pages the window can use, and the
//! chosen page beside it, as Decide's card stands beside its list. The item
//! stands at the rail's foot with one mark, a dot where something needs the
//! person. The view is configuration, not a mode of work: a group's switch
//! changes its limit, and Connection edits this machine's web view and run
//! base settings for the open yard.
//!
//! "Providers" is the page of [`super::providers`]; "Agent Groups" and
//! "Routing" are this module's. Their rows stand in one container, a line
//! between two of them ([`page_group`], [`page_row`]), under the heads of
//! their columns; the code calls such a row a band, as in `agents_band`, the
//! one the keys act on. "Agent Groups" has a row for each group the yard's
//! `Groups` call answers that an agent runs in (runner `herdr`), in the
//! store's order, with its ⋯ and its switch at the end, then a short
//! "Crew" section from `Providers`. "Routing" has the yard-wide routes of
//! `Routes` (the ones with no depot), by stage in the order `Flows` serves
//! its stages: the stages are rows under the entry in the list column, over
//! the depots, whose pages are [`super::routing`]'s, and the page is the one
//! picked, each route a row whose links are read left to right, each saying
//! what the yard says it would do with a bead now (`Routes`' `now`), and the
//! head says who takes a plain task. The rules are plain functions of the
//! reads, tested with no screen.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Display;
use std::rc::Rc;

use chrono::{DateTime, TimeZone, Utc};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, ClipboardItem, Context, DismissEvent, Div, ElementId,
    Entity, FocusHandle, Focusable, FontWeight, MouseButton, MouseDownEvent, Pixels, Point,
    ScrollHandle, SharedString, Size, Stateful, Subscription, WeakEntity, Window, canvas, deferred,
    div, prelude::*, px, rems,
};
use gpui_kit::base::actions::SelectDown;
use gpui_kit::base::{Align, Placement, Positioner};
use gpui_kit::component::{
    ActiveTheme, Disableable, IconName, Selectable, Side, Sizable, WindowExt as _,
    button::{Button, ButtonVariants},
    dialog::DialogEntrance,
    input::{InputEvent, InputState},
    kbd::Kbd,
    menu::{PopupMenu, PopupMenuItem},
    switch::Switch,
};

use super::add_yard::in_dialog;
use super::chrome::{RAIL_AWAY, rail_tile, row_shell, setting_stacks};
use super::keys::{FORM_CONTEXT, MAC, Row, row, spell};
use super::layer::Layer;
use super::metrics::{
    AGENTS_LIST, HEAD_INSET, LIST_INSET, PANE_SIDE, RADIUS_CARD, ROW_LAMP, ROW_TWO, TABLE_MAX,
    ledger_fits, pane_width_at,
};
use super::motion;
use super::providers::{
    ASKING, DEFAULT_MODEL, Lamp, Next, PageActs, Use, blocks, counted, crew, kind_fix, label, lamp,
    ledger_layout, meta_line, provider_bar_keys, provider_menu_entries, providers_available, quiet,
    when,
};
use super::routing::{RoutingAt, group_is, set_aside_words, whose_words};
use super::state::Left;
use super::ui::{
    self, Choice, Picker, Tip, input as kit_input, promise_row, select as kit_select, tip_of,
    tip_words, tipped_row, yard_glyph,
};
use super::words::{begun, capital};
use super::yard::{self, YardEntry, step};
use super::{FocusNext, FocusPrevious, Footplate};
use crate::api::{
    FlowDepot, Group, GroupChange, LinkNow, ProviderKind, ProviderStatus, Providers, Route, WAIT,
};
use crate::model::{self, Model, Need, Notice, NoticeAct, StepCard, Undo};
use crate::names;
use crate::select::{self, Tooltip};
use crate::settings::Section;
use crate::theme::{
    Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_SECTION, TYPE_TITLE,
};

/// What a group's prompt says where it names none.
const NO_PROMPT: &str = "No prompt";

/// What a paused group says under its name.
const PAUSED: &str = "Paused";

/// What the Agent Groups page says of a yard with no agent group.
const NO_GROUPS: &str = "This yard has no agent groups yet.";

/// The heading over the crew members, who run a harness and are no group's.
const CREW: &str = "Crew";
/// What became of a change whose group or route the yard no longer has.
const NOT_SAVED: &str = "your change was not saved";

/// The runner of a group whose sessions an agent runs in: the groups the
/// Agent Groups entry lists. A script's (`exec`), a person's (`manual`) and
/// a peer's are not listed there.
pub(crate) const AGENT_RUNNER: &str = "herdr";

/// The room at a band's right end, in rems: an agent group's ⋯ and its
/// switch with the gap between them (28, 10 and the kit's small switch, 28).
/// A band that has neither (a crew member's) keeps it empty, so that its
/// columns stand where a group's do.
pub(crate) const BAND_END: f32 = (DOTS + END_GAP + SWITCH_WIDE) / 16.;

/// A band's ⋯ room, in pixels, and the gap between it and the switch.
pub(crate) const DOTS: f32 = 28.;
pub(crate) const END_GAP: f32 = 10.;

/// A band's switch width, in pixels: the kit's small `Switch` (28 by 16).
const SWITCH_WIDE: f32 = 28.;

/// The gap between two bands of a page whose bands stand apart. The rows of one container have
/// none: a line parts them.
const CARDS_GAP: f32 = 6.;

/// The popover a refused pull opens at the switch, and the menu of a ⋯, in
/// pixels: the popover's width, and how far under its control each hangs,
/// clear of the notch.
pub(crate) const WHY_WIDE: f32 = 290.;
const HANG: f32 = 10.;
const HANG_MARGIN: f32 = 8.;

/// About how high a popover is, in pixels, which says on which side of its
/// control it will stand ([`PanelSpots::hang`]): one that says why, one that
/// asks, and one with fields.
pub(crate) const WHY_TALL: f32 = 110.;
pub(crate) const CONFIRM_TALL: f32 = 120.;
pub(crate) const EDIT_TALL: f32 = 330.;

/// The key hint bar at the page's foot, in pixels (look.md's 32).
pub(crate) const FOOT_HIGH: f32 = 32.;

/// The columns of an agent group's row: the least each has, and its share of
/// what the row has over those, so that they stand in one place down the
/// page at every width. The name's holds the mark before it.
const COLUMNS: [(&str, f32, f32); 4] = [
    ("Name", 12.5, 0.34),
    ("Harness", 6., 0.1),
    ("Model", 13., 0.32),
    ("Prompt", 9., 0.24),
];

/// A field's label and display value, with the whole value where the words
/// shown are only its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Field {
    label: &'static str,
    value: String,
    /// The full text behind a shortened display value, such as a prompt's
    /// file name and the path it came from.
    tooltip: Option<String>,
}

impl Field {
    fn new(label: &'static str, value: impl Into<String>) -> Field {
        Field {
            label,
            value: value.into(),
            tooltip: None,
        }
    }
}

/// What the item says under the pointer: its name with its key, and how
/// many kinds need the person where any do; where the yard is away, that
/// in the modes' tiles' words, after its name, since it still opens.
pub(crate) fn tip(live: bool, needing: usize, pairing: bool) -> Tip {
    let named = tip_of("Yard", Some(spell("secondary-shift-y", MAC)));
    let mut says = Vec::new();
    match needing {
        0 => {}
        1 => says.push("1 needs you".to_string()),
        n => says.push(format!("{n} need you")),
    }
    if pairing {
        says.push("a phone is being paired".to_string());
    }
    match (live, says.is_empty()) {
        (false, _) => named.help(RAIL_AWAY),
        (true, true) => named,
        (true, false) => named.help(says.join(" \u{b7} ")),
    }
}

/// Whether the item carries its dot: a kind needs the person and the yard
/// can be asked. What was read of a yard that is away says nothing of it.
/// The view's "Providers" entry carries the same dot, for the same reason.
pub(crate) fn marked(live: bool, needing: usize) -> bool {
    live && needing > 0
}

/// Whether a page's quiet line says the yard is asked: while a read is out,
/// and before any read where no notice says why there are no rows.
pub(crate) fn asking(out: bool, read: bool, notice: bool) -> bool {
    out || (!read && !notice)
}

/// The line under the Providers entry's name: how many providers are in
/// use and how many things need the person. None where there is neither.
pub(crate) fn providers_count(in_use: usize, needing: usize) -> Option<String> {
    let used = (in_use > 0).then(|| format!("{in_use} in use"));
    let need = match needing {
        0 => None,
        1 => Some("1 needs you".to_string()),
        n => Some(format!("{n} need you")),
    };
    joined(used, need)
}

/// The line under the Agent Groups entry's name, and the quiet words of its
/// page's head: how many groups, and how many of them are paused. None for a
/// yard with no group, which the page says.
pub(crate) fn groups_count(groups: usize, paused: usize) -> Option<String> {
    let all = (groups > 0).then(|| counted(groups, "group", "groups"));
    joined(all, (paused > 0).then(|| format!("{paused} paused")))
}

/// Two parts of a count line in one, where there are two.
fn joined(first: Option<String>, second: Option<String>) -> Option<String> {
    match (first, second) {
        (Some(first), Some(second)) => Some(format!("{first}, {second}")),
        (first, second) => first.or(second),
    }
}

/// Whether a group is paused. An agent group is paused by its limit of 0
/// alone, as the yard counts it: a switch's pause sets the limit and
/// remembers nothing, and the status, read after the groups, says the same
/// of it a moment later. Another group is paused where its limit is 0 and
/// the yard remembers the limit it was paused from (`yardr provider off`),
/// or the status names it.
pub(crate) fn group_paused(group: &Group, status: Option<&ProviderStatus>) -> bool {
    match agent_group(group) {
        true => group.limit == 0,
        false => {
            (group.limit == 0 && group.paused_limit.is_some())
                || status.is_some_and(|status| status.paused.iter().any(|p| p.group == group.name))
        }
    }
}

/// Whether a group's switch stands on: where the window pulled it and the
/// yard has not answered, as it was pulled; else as the group was read.
pub(crate) fn switch_on(
    group: &Group,
    status: Option<&ProviderStatus>,
    pulled: Option<&(String, bool)>,
) -> bool {
    match pulled {
        Some((name, on)) if *name == group.name => *on,
        _ => !group_paused(group, status),
    }
}

/// What a group's switch says under the pointer: how many of its sessions
/// run at once, or, paused, how many will once it is pulled on.
pub(crate) fn switch_tip(group: &Group) -> String {
    match group.limit {
        0 => format!(
            "paused \u{b7} {} at once when on",
            group.paused_limit.filter(|limit| *limit > 0).unwrap_or(1)
        ),
        n => format!("{n} at once"),
    }
}

/// What the popover of a refused pull says first: where the group went back
/// to, as it was read.
pub(crate) fn went_back(name: &str, on: bool) -> String {
    match on {
        true => format!("{name} went back to running"),
        false => format!("{name} went back to paused"),
    }
}

/// What the popover of a pull whose answer was lost says first: the call may
/// have reached the yard, so the group is not said to have gone back, and the
/// groups are read again to see where it stands.
pub(crate) fn may_not_have_changed(name: &str) -> String {
    format!("{name} may not have changed; reading it again")
}

/// The command the menu's Copy Command puts on the clipboard. The name is
/// the yard's text and the command is pasted into a shell, so a name with
/// anything but letters, digits and `._-` is single-quoted (and one that
/// begins with `-` is, so it is never taken as a flag).
pub(crate) fn group_command(name: &str) -> String {
    format!("yardr group show {}", shell_word(name))
}

/// A name of the yard's as a word of a command pasted into a shell: as it
/// is where it has nothing but letters, digits and `._-` (and does not
/// begin with `-`, so it is never taken as a flag), else single-quoted.
pub(crate) fn shell_word(name: &str) -> String {
    let plain = !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    match plain {
        true => name.to_string(),
        false => format!("'{}'", name.replace('\'', "'\\''")),
    }
}

/// The harness kind a group runs: the one its config names, or the one
/// `Providers` lists it under (the yard's default).
pub(crate) fn group_kind<'a>(group: &Group, providers: &'a Providers) -> Option<&'a ProviderKind> {
    providers
        .kinds
        .iter()
        .find(|kind| match group.config.kind.as_str() {
            "" => kind.groups.iter().any(|used| used.name == group.name),
            named => kind.kind == named,
        })
}

/// The fix a refused pull's popover offers: the step its harness kind needs
/// first where that is a sign-in or an install, as the kind's Providers band
/// offers it (with the open card that stands for it), and the words of its
/// button (`Sign in to Kimi…`). None where the kind needs neither, or is not
/// known.
pub(crate) fn group_fix(
    group: &Group,
    providers: Option<&Providers>,
    needing: &[Need],
    status: Option<&ProviderStatus>,
    cards: &[StepCard],
) -> Option<(String, Next, String)> {
    kind_fix(group_kind(group, providers?)?, needing, status, cards)
}

/// Where a step of the keys goes from the band `at` of the bands `names`,
/// `by` one way or the other: the next or the previous band; the first (or
/// the last) where none is walked to; and none past either end, where the
/// step goes on to the next or the previous entry of the view, so that the
/// keys walk every band and still reach the other entries.
pub(crate) fn walk<'a>(names: &[&'a str], at: Option<&str>, by: isize) -> Option<&'a str> {
    let next = match names.iter().position(|name| Some(*name) == at) {
        Some(place) => place as isize + by,
        None if by < 0 => names.len() as isize - 1,
        None => 0,
    };
    usize::try_from(next)
        .ok()
        .and_then(|next| names.get(next).copied())
}

/// The menu's items, each with its key (look.md: a key written ⌘ on macOS
/// reads Ctrl elsewhere): Edit… first, which Enter opens on the band walked
/// to, then Edit Prompt…, which opens the prompt's editor
/// (`group_prompt.rs`) and stands disabled for a group that names none.
pub(crate) fn menu_items() -> [(&'static str, &'static str, String); 3] {
    [
        ("edit", "Edit\u{2026}", spell(EDIT_KEY, MAC)),
        // No key: it is the menu's alone.
        ("prompt", "Edit Prompt\u{2026}", String::new()),
        ("copy", "Copy Command", spell("secondary-c", MAC)),
    ]
}

/// The key that opens a band's Edit, which its menu and the key hint bar
/// name.
pub(crate) const EDIT_KEY: &str = "enter";

/// The key that undoes the last save of a group's settings, or Routing's
/// last change, which the key hint bar names, and the line that stands in
/// the bar's place.
pub(crate) const UNDO_KEY: &str = "secondary-z";

/// What the Agent groups page's foot says while the last save of a group's
/// settings can still be taken back and the window draws no key hints: the
/// bar named that undo, and with no bar nothing else would say that the
/// save can be put back, or by which key.
pub(crate) fn group_undo_line(group: &str, key: &str) -> String {
    format!("The change to {group} can be taken back with {key}")
}

/// The selector of the quiet line a page's foot keeps of its key hint bar
/// where the window draws none: that the last save can be taken back.
pub(crate) const UNDO_PROMISE: &str = "promise agents undo";

/// What the Edit panel's foot says over Save where the change is weighty:
/// more than an effort alone or a limit alone changes what each session of
/// the group runs, which the save is sent `weighed` for.
pub(crate) const WEIGHT_LINE: &str = "code: changes what each session the group starts runs";

/// What a group's model, or its effort, is called where it names none: its
/// harness's own applies.
pub(crate) const HARNESS_DEFAULT: &str = "harness default";

/// What a group's login is called where it names no user: the yard's own,
/// the operator's.
const YARD_LOGIN: &str = "the yard's own";

/// The settings of a group the Edit panel changes, as read or as edited:
/// each config key empty where the group names none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    pub model: String,
    pub effort: String,
    pub login_for: String,
    pub limit: i64,
}

impl Settings {
    pub fn of(group: &Group) -> Settings {
        Settings {
            model: group.config.model.clone(),
            effort: group.config.effort.clone(),
            login_for: group.config.login_for.clone(),
            limit: group.limit,
        }
    }

    /// The config keys, by the name the yard writes them under.
    fn keys(&self) -> [(&'static str, &str); 3] {
        [
            ("model", self.model.as_str()),
            ("effort", self.effort.as_str()),
            ("login_for", self.login_for.as_str()),
        ]
    }
}

/// What one save of a group's settings sends (`PutGroupSettings`): the keys
/// it writes and those it removes, the limit where it changes, the group as
/// it was read for each of those (`expect`: a key not set is left out), and
/// whether it is weighty.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GroupEdit {
    pub set: Vec<(&'static str, String)>,
    pub unset: Vec<&'static str>,
    pub limit: Option<i64>,
    pub expect: serde_json::Value,
    pub weighed: bool,
}

/// The save that takes a group from `read` to `now`, with the changed keys
/// alone; none where nothing changed. It is weighty where more than an
/// effort alone or a limit alone changes, as the yard weighs it. A value
/// typed with space round it is saved without.
pub(crate) fn group_edit(read: &Settings, now: &Settings) -> Option<GroupEdit> {
    let mut edit = GroupEdit {
        set: Vec::new(),
        unset: Vec::new(),
        limit: None,
        expect: serde_json::json!({}),
        weighed: false,
    };
    let mut changed: Vec<&str> = Vec::new();
    for ((key, was), (_, is)) in read.keys().into_iter().zip(now.keys()) {
        let is = is.trim();
        if was == is {
            continue;
        }
        changed.push(key);
        match is.is_empty() {
            true => edit.unset.push(key),
            false => edit.set.push((key, is.to_string())),
        }
        if !was.is_empty() {
            edit.expect[key] = serde_json::json!(was);
        }
    }
    if read.limit != now.limit {
        changed.push("limit");
        edit.limit = Some(now.limit);
        edit.expect["limit"] = serde_json::json!(read.limit);
    }
    edit.weighed = !matches!(changed.as_slice(), ["effort"] | ["limit"]);
    (!changed.is_empty()).then_some(edit)
}

/// The save that puts back what a save changed, from the yard's answer to
/// it: the `was` values over the `is` ones, the keys that moved alone, so
/// that an undo of an effort alone weighs nothing either.
pub(crate) fn undo_edit(change: &GroupChange) -> Option<GroupEdit> {
    group_edit(&Settings::of(&change.is), &Settings::of(&change.was))
}

/// A setting as the panel's foot says it: a config key's value, or what
/// applies where it names none.
fn setting_words(key: &str, value: &str) -> String {
    match (key, value.trim()) {
        ("login_for", "") => YARD_LOGIN.to_string(),
        (_, "") => HARNESS_DEFAULT.to_string(),
        (_, value) => value.to_string(),
    }
}

/// What the Edit panel's foot lists: each setting that changed, by its
/// label, as it was read and as it is now.
pub(crate) fn edit_rows(read: &Settings, now: &Settings) -> Vec<(&'static str, String, String)> {
    let mut rows: Vec<(&'static str, String, String)> = read
        .keys()
        .into_iter()
        .zip(now.keys())
        .filter(|((_, was), (_, is))| *was != is.trim())
        .map(|((key, was), (_, is))| {
            let label = match key {
                "model" => "Model",
                "effort" => "Effort",
                _ => "Login",
            };
            (label, setting_words(key, was), setting_words(key, is))
        })
        .collect();
    if read.limit != now.limit {
        rows.push(("# Agents", read.limit.to_string(), now.limit.to_string()));
    }
    rows
}

/// What the Model picker offers: the harness's default, then the models its
/// agent lists, with the group's own first where the list lacks it.
pub(crate) fn model_choices(current: &str, listed: &[String]) -> Vec<String> {
    let mut choices = vec![String::new()];
    if !current.is_empty() && !listed.iter().any(|model| model == current) {
        choices.push(current.to_string());
    }
    choices.extend(listed.iter().cloned());
    choices
}

/// The effort levels a harness kind takes, as yardr's file of the kind lists
/// them (`yardr harness show <kind>`, read at yardr 0.24.4): none for a
/// kind a group of which takes no effort, and None for a kind not known
/// here, whose Effort stays a field to type in. The yard, not this table,
/// decides: it refuses a level the kind lacks and names those it has.
pub(crate) fn effort_levels(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "claude" | "agy" => &["low", "medium", "high", "xhigh", "max"],
        "codex" => &["low", "medium", "high", "xhigh", "max", "ultra"],
        "muse" => &[
            "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra",
        ],
        "grok" | "kimi" | "opencode" | "pi" | "copilot" | "kiro" => &[],
        _ => return None,
    })
}

/// What the Effort picker offers: the harness's default, then the kind's
/// levels, with the group's own first where the levels lack it.
pub(crate) fn effort_choices(current: &str, levels: &[&str]) -> Vec<String> {
    let levels: Vec<String> = levels.iter().map(|level| level.to_string()).collect();
    model_choices(current, &levels)
}

/// What the Login picker offers: the yard's own, then each user of the yard,
/// with the group's own first where the yard's list lacks it.
pub(crate) fn login_choices(current: &str, users: &[String]) -> Vec<String> {
    model_choices(current, users)
}

/// Where a save of the settings of `what` (`the group`, a crew member) did
/// not go, as the panel's foot says it, and whether it is a refusal (in
/// red): the yard's words where it said no or the call was never sent; where
/// the call got no answer, that it may or may not have saved. The edge's `no_answer` is a `Refused` too, but
/// it sent the call down the link and heard nothing back, so it is the
/// second kind: away and busy, answered before the call was sent, are the
/// first.
pub(crate) fn save_failed_words(err: &crate::api::Error, what: &str) -> (String, bool) {
    match err {
        crate::api::Error::Refused { .. } if !err.may_have_run() => (err.to_string(), true),
        crate::api::Error::Slow { sent: false, .. } => (err.to_string(), true),
        _ => (
            format!("{err}: it may or may not have saved; {what} is read again"),
            false,
        ),
    }
}

/// One save of a group's settings by the yard's client.
pub(crate) fn send_edit(
    client: &crate::api::Client,
    group: &str,
    edit: GroupEdit,
    me: &str,
) -> Result<GroupChange, crate::api::Error> {
    let set: Vec<(&str, &str)> = (edit.set.iter())
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    client.put_group_settings(
        group,
        &set,
        &edit.unset,
        edit.limit,
        edit.expect,
        me,
        edit.weighed,
    )
}

/// The Edit panel's pickers, in the order they are told their choices.
const PICKS: [Pick; 3] = [Pick::Model, Pick::Login, Pick::Effort];
/// What the Effort line says for a kind a group of which takes none.
const NO_EFFORT: &str = "not taken by this harness";

/// One of the Edit panel's pickers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    Model,
    Login,
    Effort,
}

impl Pick {
    /// Its field's selector, which its rows' selectors start with.
    fn field(self) -> &'static str {
        match self {
            Pick::Model => "agents edit model",
            Pick::Login => "agents edit login",
            Pick::Effort => "agents edit effort",
        }
    }

    /// The config key it sets, by which its choices are said.
    fn key(self) -> &'static str {
        match self {
            Pick::Model => "model",
            Pick::Login => "login_for",
            Pick::Effort => "effort",
        }
    }
}

/// A group's Edit panel while it stands: the group, its settings as read
/// when it opened (what the save is held to) and as edited so far (the
/// effort is the window's field, [`GroupFields`]'s), whether the save is
/// with the yard, and what the foot says of the last save that did not go,
/// in red where the yard refused it. `open_asked` is a picker whose list is
/// to open once the panel is drawn: the shot's, which has no pointer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GroupDraft {
    /// Distinguishes this open from a later edit of the same group, whose
    /// draft a pending save must not close or mark as refused.
    pub generation: u64,
    pub group: String,
    pub read: Settings,
    pub now: Settings,
    pub prompt: String,
    pub open_asked: Option<Pick>,
    pub sending: bool,
    pub said: Option<(String, bool)>,
}

/// One choice of a picker of the Edit panel, as [`Choice`] lists it: the
/// value the setting takes (empty for the harness's own or the yard's),
/// the words its row and its field say ([`setting_words`]), and the selector
/// its row is found by in a test (`agents edit model pick <value>`, `pick
/// default` for the empty one).
fn group_choice(pick: Pick, value: &str) -> Choice {
    let selector = match value.is_empty() {
        true => format!("{} pick default", pick.field()),
        false => format!("{} pick {value}", pick.field()),
    };
    Choice::new(value, setting_words(pick.key(), value), selector)
}

/// The Edit panel's controls that are the kit's and hold state of their
/// own: the Model, Login and Effort Selects ([`Picker`]), the Effort field
/// of a kind whose levels are not known ([`effort_levels`]), and `synced`,
/// the panel whose group's effort the field holds. They are made
/// once, when a panel is first drawn, since the kit makes its states with
/// a window.
pub(crate) struct GroupFields {
    pub model: Picker,
    pub login: Picker,
    pub effort_pick: Picker,
    pub effort: Entity<InputState>,
    synced: Option<u64>,
}

impl GroupFields {
    fn picker(&self, pick: Pick) -> &Picker {
        match pick {
            Pick::Model => &self.model,
            Pick::Login => &self.login,
            Pick::Effort => &self.effort_pick,
        }
    }

    fn picker_mut(&mut self, pick: Pick) -> &mut Picker {
        match pick {
            Pick::Model => &mut self.model,
            Pick::Login => &mut self.login,
            Pick::Effort => &mut self.effort_pick,
        }
    }
}

/// A group's harness as its band says it: the label of the kind a herdr
/// group runs (the kind it names, or, where it names none, the one `Providers`
/// lists it under, the yard's default), and the runner where it is not a herdr
/// group or the kind is not known.
pub(crate) fn harness_words(group: &Group, providers: Option<&Providers>) -> String {
    let kind = match (group.runner.as_str(), group.config.kind.as_str()) {
        ("herdr", "") => providers.and_then(|providers| {
            providers
                .kinds
                .iter()
                .find(|kind| kind.groups.iter().any(|used| used.name == group.name))
                .map(|kind| kind.kind.as_str())
        }),
        ("herdr", kind) => Some(kind),
        _ => None,
    };
    match kind {
        Some(kind) => providers
            .and_then(|providers| providers.kinds.iter().find(|known| known.kind == kind))
            .map_or(kind, label)
            .to_string(),
        None => group.runner.clone(),
    }
}

/// The file a prompt is read from as its band names it: the config's path
/// by its last part (`roles/builder.md` is `builder.md`), and none where the
/// group names no prompt.
pub(crate) fn prompt_words(path: &str) -> String {
    match path.rsplit(['/', '\\']).next().unwrap_or_default() {
        "" => NO_PROMPT.to_string(),
        name => name.to_string(),
    }
}

/// An agent group's model, or that its harness's default is.
pub(crate) fn group_model(group: &Group) -> &str {
    match group.config.model.as_str() {
        "" => DEFAULT_MODEL,
        model => model,
    }
}

/// A group's fields as its band reads them, each a label and the value under
/// it: the harness; a herdr group's model and prompt, a manual group's
/// members. A script or a peer has its runner alone. How many sessions it
/// runs at once is its switch's tooltip, and whose login it runs on is its
/// edit's to show, not the band's.
pub(crate) fn group_fields(group: &Group, providers: Option<&Providers>) -> Vec<Field> {
    let herdr = group.runner == "herdr";
    let mut fields = vec![Field::new("Harness", harness_words(group, providers))];
    if herdr {
        fields.push(Field::new("Model", group_model(group)));
        fields.push(Field {
            label: "Prompt",
            value: prompt_words(&group.config.prompt),
            tooltip: (!group.config.prompt.is_empty()).then(|| group.config.prompt.clone()),
        });
    } else if !group.members.is_empty() {
        fields.push(Field::new("Members", group.members.join(", ")));
    }
    fields
}

/// Whether a group is one an agent runs in, which the Agent groups entry
/// lists and counts.
pub(crate) fn agent_group(group: &Group) -> bool {
    group.runner == AGENT_RUNNER
}

/// A crew member's fields: its harness and the model it asks for.
fn crew_fields(used: &Use<'_>) -> Vec<Field> {
    vec![
        Field::new("Harness", label(used.kind)),
        Field::new("Model", used.model_words()),
    ]
}

/// The stages of the flows the yard serves, each once, in the order of their
/// first place: the depots in the served order, each flow's stages in travel
/// order.
pub(crate) fn stage_order(depots: &[FlowDepot]) -> Vec<&str> {
    let mut order: Vec<&str> = Vec::new();
    for stage in depots
        .iter()
        .flat_map(|depot| &depot.flows)
        .flat_map(|flow| &flow.stages)
    {
        if !order.contains(&stage.stage.as_str()) {
            order.push(&stage.stage);
        }
    }
    order
}

/// The yard defaults among `routes` (those with no depot) by stage: the
/// stages `order` names first, in that order, then those it does not, by
/// name; and each stage's routes in the order the yard tries them, which is
/// the order it answers them in.
pub(crate) fn by_stage<'a>(
    routes: impl IntoIterator<Item = &'a Route>,
    order: &[&str],
) -> Vec<(&'a str, Vec<&'a Route>)> {
    let mut stages: Vec<(&str, Vec<&Route>)> = Vec::new();
    for route in routes.into_iter().filter(|route| route.is_default()) {
        match stages.iter_mut().find(|(stage, _)| *stage == route.stage) {
            Some((_, rows)) => rows.push(route),
            None => stages.push((&route.stage, vec![route])),
        }
    }
    let place = |stage: &str| order.iter().position(|known| *known == stage);
    stages.sort_by(|(a, _), (b, _)| match (place(a), place(b)) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.cmp(b),
    });
    stages
}

/// The yard-wide routes, by stage ([`by_stage`]), whoever they go to, but for
/// a seat's, which names a role and is no stage's.
pub(crate) fn routed(model: &Model) -> Vec<(&str, Vec<&Route>)> {
    let routes = model.routes().unwrap_or_default().iter();
    by_stage(
        routes.filter(|route| route.role.is_empty()),
        &stage_order(model.depots()),
    )
}

/// The stage the Routing entry shows: the one picked, where the routes
/// still have it, else the first they have; none where they have none.
pub(crate) fn shown_stage<'a>(
    stages: &[(&'a str, Vec<&Route>)],
    picked: Option<&str>,
) -> Option<&'a str> {
    stages
        .iter()
        .find(|(stage, _)| Some(*stage) == picked)
        .or(stages.first())
        .map(|(stage, _)| *stage)
}

/// How many of `groups` an agent runs in, and how many of those are paused:
/// what the Agent groups entry and its head count.
pub(crate) fn agent_counts(groups: &[Group], status: Option<&ProviderStatus>) -> (usize, usize) {
    let agents: Vec<&Group> = groups.iter().filter(|group| agent_group(group)).collect();
    let paused = agents
        .iter()
        .filter(|group| group_paused(group, status))
        .count();
    (agents.len(), paused)
}

/// What a route takes, in the yard's words (`yardr route list`'s and
/// `group show`'s): the bead type, the labels, the priorities, whose beads,
/// each as the route sets it and joined by a middle dot; "any bead" where it
/// sets none. A route that names no originator takes the operator's beads
/// alone, which is the yard's rule for every route and so is not said; one
/// that takes `any` originator says nothing of it either, since every bead
/// it could see is one.
pub(crate) fn filters_words(route: &Route) -> String {
    let mut parts = asks_words(route);
    if let Some(who) = (route.originator.as_deref()).filter(|who| !who.is_empty() && *who != "any")
    {
        parts.push(format!("originator {who}"));
    }
    match parts.is_empty() {
        true => ANY_BEAD.to_string(),
        false => parts.join(" \u{b7} "),
    }
}

/// What a route takes but for whose beads, which its row says beside it: a
/// plain task where it asks for nothing.
pub(crate) fn takes_what(route: &Route) -> String {
    match asks_words(route) {
        parts if parts.is_empty() => PLAIN.to_string(),
        parts => parts.join(" \u{b7} "),
    }
}

/// What a route asks of a bead itself: its type, its labels, its priority.
fn asks_words(route: &Route) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(bead_type) = route.bead_type.as_deref().filter(|word| !word.is_empty()) {
        parts.push(format!("type {bead_type}"));
    }
    let labels: Vec<&str> = route
        .label
        .iter()
        .chain(&route.and_labels)
        .map(String::as_str)
        .filter(|label| !label.is_empty())
        .collect();
    match labels.as_slice() {
        [] => {}
        [one] => parts.push(format!("label {one}")),
        many => parts.push(format!("labels {}", many.join(", "))),
    }
    match route.bead_priority {
        Some(0) => parts.push("P0 beads".to_string()),
        Some(urgent) => parts.push(format!("P0-P{urgent} beads")),
        None => {}
    }
    parts
}

/// One link of a route as its band draws it: the group, the condition it is
/// taken under as typed, what the yard says it would do now, and the yard's
/// why, which only its tooltip says.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Rung<'a> {
    pub group: &'a str,
    /// The condition as typed; empty where the link always holds.
    pub when: &'a str,
    pub state: LinkState,
    /// Why the yard says the link is held, used up or not known; empty
    /// where it says nothing.
    pub why: &'a str,
}

/// A route's links left to right, in the order the yard tries them: the
/// first group and each group tried after it, each with what the yard's
/// `now` says of the link at its place (not of the group by name, which may
/// stand twice). The chain ends at a `wait` link where the route has one,
/// and links after it are never tried, so they are not drawn; nor is the
/// wait itself. A link past the last one `now` judges is quiet, and every
/// link of a route the yard says nothing of now (one from before `now`) is
/// unread.
pub(crate) fn ladder<'a, Tz: TimeZone>(route: &'a Route, at: &DateTime<Tz>) -> Vec<Rung<'a>>
where
    Tz::Offset: Display,
{
    route
        .links()
        .take_while(|(group, _)| *group != WAIT)
        .enumerate()
        .map(|(place, (group, when))| {
            let judged = route.now.get(place);
            Rung {
                group,
                when,
                state: match (route.now.is_empty(), judged) {
                    // The yard judges a template by its own name, which is
                    // no group: that says nothing of the depots'.
                    (true, _) => LinkState::Unread,
                    _ if by_template(group) => LinkState::Unread,
                    (false, None) => LinkState::Quiet,
                    (false, Some(link)) => link_state(link, at),
                },
                why: judged
                    .filter(|_| !by_template(group))
                    .map_or("", |link| link.why.as_str()),
            }
        })
        .collect()
}

/// What the yard says a link of a route would do with a bead now.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LinkState {
    /// Its condition holds: the link takes the bead.
    Takes,
    /// Its condition fails, in the drawing's short words ([`held_words`]).
    Held(String),
    /// The group is paused: its condition is not read, and the chain goes
    /// on.
    Paused,
    /// A window of the group's provider is used up until the time (empty
    /// where the provider said none).
    UsedUp(String),
    /// The yard holds no answer it can judge by, or says a state this
    /// window does not know.
    Unknown,
    /// Past the last link the yard judges: the chain never reaches it now.
    Quiet,
    /// The yard says nothing of now (one from before `now`).
    Unread,
}

impl LinkState {
    /// The line under the link's group; none for a link the yard does not
    /// judge.
    pub fn words(&self) -> Option<String> {
        match self {
            LinkState::Takes => Some("Takes now".to_string()),
            LinkState::Held(words) if words.is_empty() => Some("Held".to_string()),
            LinkState::Held(words) => Some(format!("Held \u{b7} {words}")),
            LinkState::Paused => Some(PAUSED.to_string()),
            LinkState::UsedUp(until) if until.is_empty() => Some("Used up".to_string()),
            LinkState::UsedUp(until) => Some(format!("Used up until {until}")),
            LinkState::Unknown => Some("Not known now".to_string()),
            LinkState::Quiet | LinkState::Unread => None,
        }
    }

    /// The link's mark: a dot where it takes, the fault's where its
    /// provider's limit is used up, and a ring where it is held, paused or
    /// not known, since a route that holds as it was written to is no fault;
    /// none where the yard does not judge it.
    pub fn lamp(&self) -> Option<Lamp> {
        match self {
            LinkState::Takes => Some(Lamp::Ok),
            LinkState::UsedUp(_) => Some(Lamp::Failed),
            LinkState::Held(_) => Some(Lamp::Next),
            LinkState::Paused => Some(Lamp::Paused),
            LinkState::Unknown => Some(Lamp::Off),
            LinkState::Quiet | LinkState::Unread => None,
        }
    }
}

/// What one entry of a route's `now` says of its link: a used-up window's
/// reset in the window's local time (`at` is now, in that zone).
pub(crate) fn link_state<Tz: TimeZone>(link: &LinkNow, at: &DateTime<Tz>) -> LinkState
where
    Tz::Offset: Display,
{
    match link.state.as_str() {
        "takes" => LinkState::Takes,
        "held" => LinkState::Held(held_words(&link.why)),
        "paused" => LinkState::Paused,
        "used_up" => LinkState::UsedUp(when(&link.resets_at, at)),
        _ => LinkState::Unknown,
    }
}

/// A held link's condition in the drawing's words (the frame's H5), from
/// the dispatcher's own sentence: `<who>'s <window> window is N% used, the
/// route asks under <want>`. A comparison against the window's target reads
/// `<window> over pace` (`Weekly over pace`), a plain one `<window> N%`
/// (`5h 95%`); a window of the machine's is named with it, since `load`
/// alone says nothing (`machine load 82%`). Of several failed comparisons,
/// joined by `; `, the first. Any other sentence is shown as the yard gives
/// it.
pub(crate) fn held_words(why: &str) -> String {
    let first = why.split("; ").next().unwrap_or_default();
    let shortened = first.split_once(" window is ").and_then(|(head, rest)| {
        let window = match head.split_once("'s ") {
            Some(("machine", window)) => format!("machine {window}"),
            Some((_, window)) => window.to_string(),
            None => head.to_string(),
        };
        let (used, want) = rest.split_once("% used, the route asks under ")?;
        used.parse::<f64>().ok()?;
        (!window.is_empty()).then(|| match want.starts_with("target") {
            true => format!("{window} over pace"),
            false => format!("{window} {used}%"),
        })
    });
    shortened.unwrap_or_else(|| why.to_string())
}

/// What stands under the pointer on a link: the condition as typed, then
/// what the yard said of it now; none where it has neither.
pub(crate) fn link_tip(when: &str, why: &str) -> Option<(String, String)> {
    let now = match why.is_empty() {
        true => String::new(),
        false => format!("now: {why}"),
    };
    (!when.is_empty() || !now.is_empty()).then(|| (when.to_string(), now))
}

/// The yard's words of a route that sets no filter ([`filters_words`]).
const ANY_BEAD: &str = "any bead";

/// A bead that no filter has an eye for, as every page of Routing says it.
pub(crate) const PLAIN: &str = "a plain task";

/// What a route takes as its band says it: the yard's words, with a route
/// that sets nothing read as the drawing reads it.
pub(crate) fn takes_words(route: &Route) -> String {
    match filters_words(route) {
        words if words == ANY_BEAD => PLAIN.to_string(),
        words => words,
    }
}

/// Who takes a plain task in a stage now: the answer of the Routing page's
/// head (the frame's H4) and the lamp of the stage's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlainTask {
    /// The group of the link that takes it.
    Takes(String),
    /// The route names each depot's own group by a template, which the yard
    /// says nothing of.
    ByDepot,
    /// The chain ends at a link the yard cannot judge.
    NotKnown,
    /// The chain ends at its `wait`, or runs out with none taking.
    Waits,
    /// No route of the stage takes one of the operator's.
    NoRoute,
}

impl PlainTask {
    /// The words of the page's head, and of the stage's row under the
    /// pointer. `everyones` says that the route takes every person's and not
    /// the operator's alone.
    pub fn words(&self, everyones: bool) -> String {
        let whose = match everyones {
            true => "everyone's plain tasks",
            false => "the operator's plain tasks",
        };
        match self {
            PlainTask::Takes(group) => format!("{whose} go to {group}"),
            PlainTask::ByDepot => format!("{whose} go to each depot's own group"),
            PlainTask::NotKnown => format!("who takes {whose} is not known"),
            PlainTask::Waits => format!("{whose} wait"),
            PlainTask::NoRoute => "no route takes the operator's plain tasks".to_string(),
        }
    }

    /// The mark of the stage's row: a dot where a group takes it, else a
    /// ring. A task that waits does so as its route was written, which is no
    /// fault of the yard's.
    pub fn lamp(&self) -> Lamp {
        match self {
            PlainTask::Takes(_) => Lamp::Ok,
            PlainTask::Waits => Lamp::Next,
            PlainTask::ByDepot | PlainTask::NotKnown | PlainTask::NoRoute => Lamp::Off,
        }
    }
}

/// Whether a route names a group by a template that each depot fills in with
/// its own name.
pub(crate) fn by_template(group: &str) -> bool {
    group.contains("{depot}")
}

/// Whether a route takes a plain task of `operator`'s, as the yard judges who
/// works a stage: a bead of type task at P2 with no label. A route that names
/// the operator takes theirs as one that names nobody does.
fn takes_plain(route: &Route, operator: &str) -> bool {
    fn word(word: &Option<String>) -> &str {
        word.as_deref().unwrap_or_default()
    }
    let who = word(&route.originator);
    ["", "task"].contains(&word(&route.bead_type))
        && word(&route.label).is_empty()
        && route.and_labels.is_empty()
        && route.bead_priority.is_none_or(|urgent| urgent >= 2)
        && (["", "any"].contains(&who) || who == operator)
}

/// Who takes a plain task of the operator's among a stage's `routes`, in the
/// order the yard tries them, and whether that route takes everyone's: the
/// first route that takes one ([`takes_plain`]), and what its `now` ends at.
/// None where the yard says nothing of now (one from before `now`), so that
/// the head says nothing of it.
pub(crate) fn plain_task(routes: &[&Route], operator: &str) -> Option<(PlainTask, bool)> {
    if routes.iter().all(|route| route.now.is_empty()) {
        return None;
    }
    let Some(route) = routes.iter().find(|route| takes_plain(route, operator)) else {
        return Some((PlainTask::NoRoute, false));
    };
    let everyones = route.originator.as_deref() == Some("any");
    let answer = match route.now.iter().find(|link| link.state == "takes") {
        Some(link) if by_template(&link.group) => PlainTask::ByDepot,
        Some(link) => PlainTask::Takes(link.group.clone()),
        None => match route.now.last()?.state.as_str() {
            "waits" | "held" | "paused" | "used_up" => PlainTask::Waits,
            _ => PlainTask::NotKnown,
        },
    };
    Some((answer, everyones))
}

/// The quiet words of the Routing page's head: how many routes the stage
/// has, and who takes a plain task in it now where the yard says.
pub(crate) fn stage_words(routes: &[&Route], operator: &str) -> String {
    let count = counted(routes.len(), "route", "routes");
    match plain_task(routes, operator) {
        Some((answer, everyones)) => format!("{count}, {}", answer.words(everyones)),
        None => count,
    }
}

/// The group a route's Show Group opens Agent groups at: the first of
/// its links that is one of `agents`, the bands Agent groups draws, else
/// its first group.
pub(crate) fn route_group<'a>(route: &'a Route, agents: &[String]) -> &'a str {
    route
        .links()
        .map(|(group, _)| group)
        .find(|group| agents.iter().any(|agent| agent == group))
        .unwrap_or(&route.group)
}

/// The command a yard-wide route's Copy Command puts on the clipboard: every
/// route as the yard lists them, since `route list` narrows by a depot alone.
pub(crate) const ROUTES_COMMAND: &str = "yardr route list";

/// The key a route's ⋯ menu is kept open by, among the Agents view's
/// menus.
pub(crate) fn route_menu_key(route: &str) -> String {
    format!("route {route}")
}

/// The route menu's items, each with its key and whether a separator
/// stands over it: Show Group and Copy Command, then Edit Links…, which
/// Enter opens on the route walked to, and over a separator Delete Route…,
/// in red, whose popover asks first.
pub(crate) fn route_menu_items() -> [(&'static str, &'static str, String, bool); 4] {
    [
        ("group", "Show Group", spell("g", MAC), false),
        ("copy", "Copy Command", spell("secondary-c", MAC), false),
        ("edit", "Edit Links\u{2026}", spell(EDIT_KEY, MAC), false),
        (
            "delete",
            "Delete Route\u{2026}",
            spell(super::route_edit::DELETE_KEY, MAC),
            true,
        ),
    ]
}

/// How a row of a page stands among the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowState {
    Rest,
    /// Its menu or its panel stands open.
    Chosen,
    /// The keys act on it: walked to, or pressed.
    Walked,
}

impl RowState {
    pub(crate) fn of(walked: bool, open: bool) -> RowState {
        match (walked, open) {
            (true, _) => RowState::Walked,
            (false, true) => RowState::Chosen,
            (false, false) => RowState::Rest,
        }
    }
}

/// The container the rows of a page stand in, as wide as the pane and never
/// so wide that the eye loses a row between two cells.
pub(crate) fn page_group(id: &str, palette: Palette) -> Div {
    ui::group(id, palette)
        .flex_none()
        .max_w(rems(TABLE_MAX / 16.))
}

/// A row of a [`page_group`]: [`ui::group_row`] filled as `state` has it,
/// with a bar at its leading edge where the keys act on it (`{selector}
/// walked`). `takes` says that it takes a press, which the pointer over it
/// then shows. The first and the last round their fill inside the container's
/// corners.
pub(crate) fn page_row(
    selector: String,
    (first, last): (bool, bool),
    state: RowState,
    takes: bool,
    palette: Palette,
) -> Stateful<Div> {
    let walked = format!("{selector} walked");
    let chosen = state != RowState::Rest;
    ui::group_row(selector, first, palette)
        .py(px(ROW_PAD))
        .when(first, |el| el.rounded_t(px(RADIUS_CARD - 1.)))
        .when(last, |el| el.rounded_b(px(RADIUS_CARD - 1.)))
        .when(chosen, |el| el.bg(palette.open))
        .when(takes, |el| {
            el.hover(move |style| style.bg(palette.under_pointer(chosen)))
                .active(move |style| style.bg(palette.open))
        })
        .when(state == RowState::Walked, |el| {
            el.child(
                div()
                    .debug_selector(move || walked)
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(WALK_BAR))
                    .bg(palette.accent),
            )
        })
}

/// The room over and under a row's words, which keeps one of two lines at
/// the height of one of one, and the bar of the row the keys act on, in
/// pixels.
const ROW_PAD: f32 = 6.;
const WALK_BAR: f32 = 2.;

/// How far a page scrolls so that a row stands in its room, the top and the
/// bottom of each: not at all where it does, and to the row's top where the
/// room is less than the row.
fn into_view((top, bottom): (f32, f32), (above, below): (f32, f32)) -> f32 {
    match (top < above, bottom > below) {
        (false, true) => (below - bottom).max(above - top),
        (true, _) => above - top,
        (false, false) => 0.,
    }
}

/// Moves `scroll` by as little as brings the row that stands at `row` in view,
/// or to its top for the `first` one, which comes with what stands over it.
fn bring(scroll: &ScrollHandle, first: bool, row: Bounds<Pixels>, window: &Window) {
    let room = scroll.bounds();
    let by = into_view(
        (row.top().into(), row.bottom().into()),
        (room.top().into(), room.bottom().into()),
    );
    let at = scroll.offset();
    let to = match first {
        true => px(0.),
        false => at.y + px(by),
    };
    if to != at.y {
        scroll.set_offset(gpui::point(at.x, to));
        window.request_animation_frame();
    }
}

/// What stands in the chosen row of a list for the one frame after it was
/// chosen by a key or from another place: it brings the row in view
/// ([`bring`]).
pub(crate) fn brings_in_view(scroll: &ScrollHandle, first: bool) -> impl IntoElement + use<> {
    let scroll = scroll.clone();
    canvas(
        move |row: Bounds<Pixels>, window, _| bring(&scroll, first, row, window),
        |_, _, _, _| (),
    )
    .absolute()
    .inset_0()
}

/// `room` shared out among `columns`, each its least and its share of what
/// is over them, in one unit. None where the room is less than the leasts.
pub(crate) fn share_out<const N: usize>(room: f32, columns: [(f32, f32); N]) -> Option<[f32; N]> {
    let least: f32 = columns.iter().map(|(least, _)| least).sum();
    let shares: f32 = columns.iter().map(|(_, share)| share).sum();
    let over = room - least;
    (over >= 0.).then(|| columns.map(|(least, share)| least + over * share / shares))
}

/// How the rows of the Agent Groups page stand in a pane.
#[derive(Clone, Copy, Debug, PartialEq)]
enum GroupLayout {
    /// One line: the widths of the name, the harness, the model and the
    /// prompt, in rems, under heads said once.
    Line([f32; 4]),
    /// Two lines: the name and the controls, then the harness, the model and
    /// the prompt in these widths.
    Two([f32; 3]),
    /// Three lines, where the columns have no room: the model, the longest of
    /// the three, has the last to itself, so that every row is as high.
    Three,
}

/// [`GroupLayout`] for a pane `pane` pixels wide at the text size `rem`, on
/// one line where `line` ([`ledger_fits`]) says it has the room. The longest
/// name is `longest` chars, which has what the row has over before any other
/// column does.
fn group_layout(pane: f32, rem: f32, line: bool, longest: usize) -> GroupLayout {
    let [name, harness, model, prompt] = COLUMNS.map(|(_, least, share)| (least, share));
    let inside = ((pane - 2. * PANE_SIDE) / rem).min(TABLE_MAX / 16.) - (2. + 2. * ROW_SIDE) / rem;
    let one = inside - BAND_END - 4. * CELL_GAP;
    let others = harness.0 + model.0 + prompt.0;
    let whole = MARK_ROOM + longest as f32 * NAME_CHAR * TYPE_LABEL;
    let name = (whole.min(one - others).max(name.0), name.1);
    if let Some(widths) = line
        .then(|| share_out(one, [name, harness, model, prompt]))
        .flatten()
    {
        return GroupLayout::Line(widths);
    }
    match share_out(inside - MARK_ROOM - 2. * CELL_GAP, [harness, model, prompt]) {
        Some(widths) => GroupLayout::Two(widths),
        None => GroupLayout::Three,
    }
}

/// About how wide a char of a name is, as a share of its size: more than the
/// window's face needs for the lower case and dashes names are in.
pub(crate) const NAME_CHAR: f32 = 0.6;

/// The room at a row's sides, as [`ui::group_row`] has it, in pixels.
const ROW_SIDE: f32 = 16.;

/// In rems: the gap between two cells, the box a row's mark stands in, and
/// that box with the gap after it.
pub(crate) const CELL_GAP: f32 = 0.75;
pub(crate) const MARK_BOX: f32 = ROW_LAMP / 16.;
pub(crate) const MARK_ROOM: f32 = MARK_BOX + CELL_GAP;

/// The line of the words beside a name, in rems: it has as much under its
/// baseline as the name's 1.25 has, at the two sizes.
const UNDER_BESIDE: f32 = 1.25 - 0.7 * (TYPE_LABEL - TYPE_META);

/// An agent group or a crew member as a row of its page.
struct GroupRow<'a> {
    /// What the row's debug selectors stand under.
    selector: String,
    name: &'a str,
    mark: Lamp,
    /// The words under the name, and whether they are of a fault.
    under: Option<(&'static str, bool)>,
    /// Its words are quiet: the group is paused.
    quiet: bool,
    fields: Vec<Field>,
    /// Its controls, or the empty room of one that has none.
    end: AnyElement,
    /// It takes a press.
    takes: bool,
    state: RowState,
    /// Whether it is the first and the last of its container.
    ends: (bool, bool),
}

/// Draws a [`GroupRow`]: a mark by shape, the name in the window's face, what
/// it runs in cells, and the controls at the end.
fn group_row_drawn(
    row: GroupRow<'_>,
    layout: GroupLayout,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    let selector = row.selector;
    let ink = match row.quiet {
        true => palette.faint,
        false => palette.text,
    };
    let (text_selector, name_selector) =
        (format!("{selector} name text"), format!("{selector} name"));
    let name = div()
        .debug_selector(move || text_selector)
        .min_w_0()
        .truncate()
        .text_color(ink)
        .text_size(rems(TYPE_LABEL))
        .line_height(rems(1.25))
        .child(row.name.to_string());
    let one = matches!(layout, GroupLayout::Line(_));
    let under = row.under.map(|(words, fault)| {
        let selector = format!("{selector} under");
        div()
            .debug_selector(move || selector)
            .flex_none()
            .whitespace_nowrap()
            .text_size(rems(TYPE_META))
            // Beside the name it stands on the name's baseline: gpui sets the
            // two by their boxes, whose feet are the same way under them.
            .line_height(rems(match one {
                true => 1.,
                false => UNDER_BESIDE,
            }))
            .text_color(match fault {
                true => palette.warn,
                false => palette.faint,
            })
            .child(words)
    });
    let whole = row.name.to_string();
    let name_cell = div()
        .id(SharedString::from(name_selector.clone()))
        .debug_selector(move || name_selector)
        .min_w_0()
        .flex()
        .items_center()
        .gap(rems(CELL_GAP))
        .map(|cell| match layout {
            GroupLayout::Line([width, ..]) => cell.flex_none().w(rems(width)),
            _ => cell.flex_1(),
        })
        .child(
            div()
                .flex_none()
                .w(rems(MARK_BOX))
                .child(lamp(row.mark, palette)),
        )
        .child(
            div()
                .min_w_0()
                .flex()
                .map(|el| match one {
                    true => el.flex_1().flex_col(),
                    false => el.items_end().gap_2(),
                })
                .child(name)
                .children(under),
        )
        .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx));
    let widths = match layout {
        GroupLayout::Line([_, harness, model, prompt]) => Some([harness, model, prompt]),
        GroupLayout::Two(widths) => Some(widths),
        GroupLayout::Three => None,
    };
    let three = widths.is_none();
    let cells = row.fields.into_iter().map(|field| {
        let width = widths.map(|[harness, model, prompt]| match field.label {
            "Harness" => harness,
            "Model" => model,
            "Prompt" => prompt,
            // Members, which stand over the model's and the prompt's.
            _ => model + CELL_GAP + prompt,
        });
        let harness = COLUMNS[1].1;
        let width = width.or((field.label == "Harness").then_some(harness));
        let last = three && field.label == "Model";
        // Under the name they are what it is made of, and quieter than it.
        let ink = match one {
            true => ink,
            false => palette.faint,
        };
        (
            last,
            field_cell(&selector, field, width, ink, mono, palette),
        )
    });
    let (last, cells): (Vec<_>, Vec<_>) = cells.partition(|(last, _)| *last);
    let (last, cells) = [last, cells]
        .map(|cells| cells.into_iter().map(|(_, cell)| cell))
        .into();
    let shell = page_row(selector.clone(), row.ends, row.state, row.takes, palette);
    match one {
        true => shell.child(name_cell).children(cells).child(row.end),
        false => shell.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(rems(CELL_GAP))
                        .child(name_cell)
                        .child(row.end),
                )
                .child(
                    div()
                        .pl(rems(MARK_ROOM))
                        .flex()
                        .gap_x(rems(CELL_GAP))
                        .children(cells),
                )
                .when(three, |el| {
                    el.child(div().pl(rems(MARK_ROOM)).flex().children(last))
                }),
        ),
    }
}

/// The heads of the page's columns, over its first row where the rows are of
/// one line. The name's stands over the names and not over their marks.
fn group_heads_drawn(layout: GroupLayout, palette: Palette) -> Option<Div> {
    let GroupLayout::Line(widths) = layout else {
        return None;
    };
    let mut cells = vec![(SharedString::default(), rems(MARK_BOX).into())];
    for ((words, ..), width) in COLUMNS.into_iter().zip(widths) {
        let width = match words {
            "Name" => width - MARK_ROOM,
            _ => width,
        };
        cells.push((words.into(), rems(width).into()));
    }
    Some(ui::group_heads(cells, palette))
}

/// A cell of a row: the value alone, since its column's head says what it is,
/// or its file's extension and its maker's name do. It ends in an ellipsis
/// where the column is narrower, and the whole stands under the pointer. A
/// model and a file are in the code face; a harness, and the words for none,
/// are the window's.
fn field_cell(
    selector: &str,
    field: Field,
    width: Option<f32>,
    ink: gpui::Rgba,
    mono: Option<&SharedString>,
    palette: Palette,
) -> AnyElement {
    let none = [DEFAULT_MODEL, NO_PROMPT].contains(&field.value.as_str());
    let code = !none && field.label != "Harness";
    let whole = field.tooltip.unwrap_or_else(|| field.value.clone());
    let selector = format!("{selector} {}", field.label.to_lowercase());
    let value_selector = format!("{selector} value");
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .map(|el| match width {
            Some(width) => el.flex_none().w(rems(width)),
            // The rest of its line, and no more.
            None => el.flex_1().min_w_0(),
        })
        .child(
            div()
                .debug_selector(move || value_selector)
                .min_w_0()
                .truncate()
                .text_color(match none {
                    true => palette.faint,
                    false => ink,
                })
                .text_size(rems(TYPE_CODE))
                .line_height(rems(1.25))
                .when_some(mono.filter(|_| code).cloned(), |el, mono| {
                    el.font_family(mono)
                })
                .child(field.value),
        )
        .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
        .into_any_element()
}

/// The room a band that only reads keeps at its right end for the controls
/// that edit it ([`BAND_END`]).
fn end_room() -> AnyElement {
    div().flex_none().w(rems(BAND_END)).into_any_element()
}

/// What a page knows of the read it draws: whether it is out, whether any
/// answer came, why the last failed, and whether the yard has no such call.
struct Read<'a> {
    out: bool,
    read: bool,
    notice: Option<&'a str>,
    unserved: bool,
}

/// The quiet lines a list read leaves above its bands: that the yard is
/// asked, that the read failed in its words, or `too_old`, that the yard has
/// no such call, in plain words and no red. `selector` is what the first
/// stands under.
fn read_lines(
    body: Stateful<Div>,
    selector: &'static str,
    too_old: &str,
    read: Read<'_>,
    palette: Palette,
    extra_gap: f32,
) -> Stateful<Div> {
    let mut body = body;
    if read.unserved {
        return body.child(quiet("agents too old", too_old.to_string(), palette).mb(px(extra_gap)));
    }
    if asking(read.out, read.read, read.notice.is_some()) {
        body = body.child(quiet(selector, ASKING.to_string(), palette).mb(px(extra_gap)));
    }
    if let Some(notice) = read.notice {
        body = body.child(quiet("agents notice", begun(notice), palette).mb(px(extra_gap)));
    }
    body
}

impl Footplate {
    /// Whether the Yard view stands where the conversation is: it was
    /// opened, and a yard is open, every window's, answering or away. It
    /// stands on as another is shown, with that one's entries, which are
    /// [`Footplate::yard_entries`]'s.
    pub(crate) fn agents_shown(&self) -> bool {
        self.agents_open && self.yard_open()
    }

    /// Shows the Agents view where the conversation is, or what was open
    /// again, as a press on its item does. Opening it asks the yard, which
    /// shows what it last read meanwhile; one sheet stands at a time, so the
    /// settings shut. While it shows the window holds the keys, and esc
    /// goes back.
    pub(crate) fn toggle_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_search(window, cx);
        self.shut_menu();
        let opening = !self.agents_shown();
        if opening && !self.yard_open() {
            return;
        }
        self.agents_open = opening;
        self.agents_row_to = opening;
        self.leave_page(cx);
        // One sheet stands at a time.
        self.home_open = false;
        self.settings_open = false;
        self.pages.open = false;
        self.sheet_changed(cx);
        // The operator's pages read the yard as they open; nothing else of
        // the view asks it.
        if opening
            && self.down.is_none()
            && self.model.as_ref().is_some_and(Model::providers_offered)
        {
            self.change(cx, Model::ask_agents);
        }
        let conversation = self.model.as_ref().and_then(|m| m.selected_conversation());
        let focus = match conversation {
            Some(_) if !self.sheet_open() => self.line.focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The page that showed is left, for another or with the view, and
    /// `yard_entry` is the one that shows from here on: what the last act
    /// left goes, and the walk with it. An Edit panel with a change in it, or
    /// whose save is with the yard, waits for its page to be back instead:
    /// nothing typed goes with a press that did not ask for it.
    pub(crate) fn leave_page(&mut self, cx: &App) {
        let group = (self.group_edit_changed(cx))
            .then(|| self.agents_editing.take())
            .flatten();
        let route = (self.route_edit_changed(cx))
            .then(|| self.agents_route_editing.take())
            .flatten();
        self.next_provider_act();
        self.agents_editing = group;
        self.agents_route_editing = route;
        self.agents_band = None;
        // The row it hangs from comes in view with it.
        self.agents_group_scroll_to = match self.yard_entry() {
            YardEntry::Groups => (self.agents_editing.as_ref()).map(|draft| draft.group.clone()),
            YardEntry::Routing => (self.agents_route_editing.as_ref())
                .and_then(|draft| draft.id())
                .map(str::to_string),
            _ => None,
        };
    }

    /// The keys act on the row `name` of the page that was come to, which
    /// comes in view; not where an Edit panel waited on that page, which has
    /// the keys and whose own row does.
    pub(crate) fn arrive_at(&mut self, name: Option<String>) {
        if !self.group_panel_shown() && !self.route_panel_shown() {
            self.agents_group_scroll_to = name.clone();
            self.agents_band = name;
        }
    }

    /// The yard was read again: an Edit panel whose group, route or stage it
    /// no longer has is let go of, as there is no row for it to hang from and
    /// nothing to save it to. It would hold its page's keys with nothing
    /// drawn. What was changed in it is said not to be saved.
    pub(crate) fn drop_lost_panels(&mut self, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let group = (self.agents_editing.as_ref())
            .filter(|draft| {
                let read = model.groups();
                let there = |group: &Group| group.name == draft.group && agent_group(group);
                !draft.sending && read.is_some_and(|groups| !groups.iter().any(there))
            })
            .map(|draft| draft.group.clone());
        let route = (self.agents_route_editing.as_ref())
            .filter(|draft| {
                let there = |routes: &[&Route]| {
                    (draft.id()).is_none_or(|id| routes.iter().any(|route| route.id == id))
                };
                let read = model.routes().is_some() && model.groups().is_some();
                !draft.sending
                    && read
                    && !(routed(model).iter())
                        .any(|(stage, routes)| *stage == draft.stage && there(routes))
            })
            .map(|draft| match draft.read {
                Some(_) => format!("the route you were editing in {} is gone", draft.stage),
                None => format!("{} has no routes any more", draft.stage),
            });
        if let Some(name) = group {
            if self.group_edit_changed(cx) {
                let gone = format!("{name} is no group of this yard any more");
                self.notice(format!("{gone}: {NOT_SAVED}"), cx);
            }
            self.let_group_edit_go(cx);
        }
        if let Some(gone) = route {
            if self.route_edit_changed(cx) {
                self.notice(format!("{gone}: {NOT_SAVED}"), cx);
            }
            self.let_route_edit_go(cx);
        }
    }

    /// The Edit panel goes though nobody pressed anything: the yard answered.
    /// In view it leaves the keys to its page; one that waits holds none, and
    /// the person has them elsewhere, in a letter perhaps.
    fn let_group_edit_go(&mut self, cx: &mut Context<Self>) {
        match self.group_panel_shown() {
            true => self.shut_group_edit(None, cx),
            false => self.agents_editing = None,
        }
    }

    /// Whether a group's Edit panel is in view: one stands open, and so does
    /// its page. One that was left with changes in it waits there.
    pub(crate) fn group_panel_shown(&self) -> bool {
        self.agents_editing.is_some() && self.agent_groups_shown()
    }

    /// Whether the group's Edit panel holds a change, or its save is with the
    /// yard.
    fn group_edit_changed(&self, cx: &App) -> bool {
        (self.agents_editing.as_ref())
            .zip(self.draft_now(cx))
            .is_some_and(|(draft, now)| draft.sending || now != draft.read)
    }

    /// Whether a press at `at` that shuts the Edit panel in view would take a
    /// change with it that the press did not ask to drop: one on the rail or
    /// the list is on its way to another page, and the panel waits.
    fn press_leaves_page(&self, at: Point<Pixels>, window: &Window, cx: &App) -> bool {
        let wide = window.viewport_size().width;
        let pane = pane_width_at(AGENTS_LIST, wide, window.rem_size().into());
        at.x < wide - px(pane) && (self.group_edit_changed(cx) || self.route_edit_changed(cx))
    }

    /// Whether something stands over the Edit panel in view, Go to… or the
    /// shortcuts: a press is its own then, and shuts no panel under it.
    fn over_panel(&self) -> bool {
        self.covered() || self.app_menu.is_open() || self.show_keys || self.about.is_some()
    }

    /// Whether the Agent groups entry stands in the view: its keys walk its
    /// bands and pull their switches.
    pub(crate) fn agent_groups_shown(&self) -> bool {
        self.agents_shown() && self.yard_entry() == YardEntry::Groups
    }

    /// Whether the Providers entry stands in the view.
    pub(crate) fn providers_shown(&self) -> bool {
        self.agents_shown() && self.yard_entry() == YardEntry::Providers
    }

    /// The names of the bands the keys walk, in the page's order.
    pub(crate) fn agent_group_names(&self) -> Vec<String> {
        (self
            .model
            .as_ref()
            .and_then(Model::groups)
            .unwrap_or_default())
        .iter()
        .filter(|group| agent_group(group))
        .map(|group| group.name.clone())
        .collect()
    }

    /// Each act on the page ends what the last one left: a refused pull's
    /// popover, and an open menu.
    pub(crate) fn next_act(&mut self) {
        self.next_provider_act();
    }

    /// The bands the keys walk on the entry shown, in the page's order: the
    /// agent groups by name on Agent groups, the Providers bands by their
    /// menu's key, the routes of the stage shown on Routing, and none on
    /// Connection, which has no bands.
    fn walked_names(&self, entry: YardEntry) -> Vec<String> {
        match entry {
            YardEntry::Groups => self.agent_group_names(),
            YardEntry::Providers => (self.provider_band_acts().into_iter())
                .map(|band| band.key)
                .collect(),
            YardEntry::Routing => match self.depot_routed() {
                Some(_) => self.stage_keys(),
                None => self.route_ids(),
            },
            YardEntry::Depots => self.depot_names(),
            YardEntry::AgentsYou
            | YardEntry::Teammates
            | YardEntry::Grants
            | YardEntry::PairPhone
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => Vec::new(),
        }
    }

    /// The routes of the stage the Routing entry shows, by id, in the
    /// page's order: the bands its keys walk.
    pub(crate) fn route_ids(&self) -> Vec<String> {
        let (Some(model), Some(shown)) = (self.model.as_ref(), self.routing_stage()) else {
            return Vec::new();
        };
        (routed(model).into_iter())
            .find(|(stage, _)| *stage == shown)
            .map(|(_, routes)| routes.iter().map(|route| route.id.clone()).collect())
            .unwrap_or_default()
    }

    /// The route walked to, or whose menu stands open, on Routing, with the
    /// stage it stands in.
    pub(crate) fn acted_route(&self) -> Option<(Route, String)> {
        if self.yard_entry() != YardEntry::Routing {
            return None;
        }
        self.shown_route(&self.acted_band()?)
    }

    /// ↑ and ↓ on Routing and on Depots: the row before or after the one
    /// walked to, the first or the last where none is, and no further past
    /// either end.
    pub(crate) fn step_rows(&mut self, by: isize, cx: &mut Context<Self>) {
        self.next_act();
        let names = self.walked_names(self.yard_entry());
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Some(band) = walk(&names, self.agents_band.as_deref(), by) {
            self.agents_band = Some(band.to_string());
        }
        // Its row comes in view as it is walked to.
        self.agents_group_scroll_to = self.agents_band.clone();
        cx.notify();
    }

    /// A route's ⋯ menu stands open, or shuts again: one at a time, with
    /// every other menu of the view.
    pub(crate) fn toggle_route_menu(&mut self, id: &str, cx: &mut Context<Self>) {
        let key = route_menu_key(id);
        let open = self.providers_menu.as_deref() == Some(key.as_str());
        self.next_act();
        if !open {
            self.providers_menu = Some(key);
        }
        cx.notify();
    }

    /// Copy Command on a yard-wide route: [`ROUTES_COMMAND`] on the clipboard.
    pub(crate) fn copy_route_command(&mut self, cx: &mut Context<Self>) {
        self.next_act();
        cx.write_to_clipboard(ClipboardItem::new_string(ROUTES_COMMAND.to_string()));
        cx.notify();
    }

    /// Agent groups, standing at the band of the group `name`, walked to
    /// and scrolled into view: Show its groups on a provider and Show its
    /// group on a route.
    pub(crate) fn show_group(&mut self, name: &str, cx: &mut Context<Self>) {
        self.agents_entry = YardEntry::Groups;
        self.agents_row_to = true;
        self.leave_page(cx);
        self.arrive_at(Some(name.to_string()));
        cx.notify();
    }

    /// Tab and shift-tab in the view: on Agent groups and Providers the next
    /// or the previous band ([`walk`]), and past its first or last band, or
    /// on Routing, the next or the previous entry, round the ends. Arriving
    /// on an entry with bands the walk stands on its first band, or its last
    /// coming back.
    pub(crate) fn step_agents(&mut self, by: isize, cx: &mut Context<Self>) {
        // Tab stays in an open Edit panel (`step`): the walk would shut it.
        if self.group_panel_shown() || self.route_panel_shown() {
            return;
        }
        self.screen_open = None;
        self.next_act();
        let names = self.walked_names(self.yard_entry());
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Some(band) = walk(&names, self.agents_band.as_deref(), by) {
            self.agents_band = Some(band.to_string());
            // Its row comes in view as it is walked to.
            self.agents_group_scroll_to = Some(band.to_string());
            cx.notify();
            return;
        }
        // Routing's list has pages of its own, each walked before the next
        // entry.
        let places = match self.yard_entry() {
            YardEntry::Routing => self.routing_places(),
            _ => Vec::new(),
        };
        let next = (self.routing_at())
            .and_then(|at| places.iter().position(|place| *place == at))
            .and_then(|at| at.checked_add_signed(by.signum()))
            .and_then(|at| places.get(at));
        match next {
            Some(next) => self.show_routing(next.clone(), cx),
            None => {
                self.agents_entry = step(&self.yard_entries(), self.yard_entry(), by.signum());
                if self.yard_entry() == YardEntry::Routing
                    && let Some(place) = match (by < 0, self.routing_places()) {
                        (false, places) => places.first().cloned(),
                        (true, places) => places.last().cloned(),
                    }
                {
                    self.show_routing(place, cx);
                }
                self.leave_page(cx);
            }
        }
        self.agents_row_to = true;
        let names = self.walked_names(self.yard_entry());
        self.arrive_at(match by < 0 {
            false => names.first().cloned(),
            true => names.last().cloned(),
        });
        cx.notify();
    }

    /// The band the keys act on: the one walked to, else the one whose menu
    /// stands open, on the entry shown.
    pub(crate) fn acted_band(&self) -> Option<String> {
        let names = self.walked_names(self.yard_entry());
        self.agents_band
            .clone()
            .or_else(|| match self.yard_entry() {
                YardEntry::Groups => (self.providers_menu.as_deref())
                    .and_then(|key| key.strip_prefix("group "))
                    .map(str::to_string),
                YardEntry::Routing => (self.providers_menu.as_deref())
                    .and_then(|key| key.strip_prefix("route ").or(key.strip_prefix("stage ")))
                    .map(str::to_string),
                _ => self.providers_menu.clone(),
            })
            .filter(|name| names.contains(name))
    }

    /// Space: the band walked to has its switch pulled, an agent group's or
    /// a provider's of one kind.
    pub(crate) fn pull_walked(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.acted_band() else {
            return;
        };
        if self.yard_entry() == YardEntry::Providers {
            let acts = self.provider_band_acts();
            let Some((kind, read)) = acts
                .iter()
                .find(|band| band.key == name)
                .and_then(|band| band.switch.clone())
            else {
                return;
            };
            let on = match self.providers_pulled.as_ref() {
                Some((pulled, on)) if *pulled == kind => *on,
                _ => read,
            };
            return self.pull_provider(&kind, !on, cx);
        }
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let Some(group) = (model.groups().unwrap_or_default())
            .iter()
            .find(|group| group.name == name)
        else {
            return;
        };
        let on = switch_on(group, model.provider_status(), self.agents_pulled.as_ref());
        self.pull_group(&name, !on, cx);
    }

    /// G: on Providers the walked band's groups, on Routing the walked
    /// route's group, as each menu's item.
    pub(crate) fn show_walked_groups(&mut self, cx: &mut Context<Self>) {
        match self.yard_entry() {
            YardEntry::Providers => {
                if let Some(key) = self.acted_band() {
                    self.show_provider_groups(&key, cx);
                }
            }
            YardEntry::Routing => {
                if let Some((route, _)) = self.acted_route() {
                    let group = route_group(&route, &self.agent_group_names()).to_string();
                    self.show_group(&group, cx);
                } else if let Some(group) = self
                    .acted_stage()
                    .and_then(|stage| self.stage_group(&stage))
                {
                    self.show_group(&group, cx);
                }
            }
            YardEntry::Groups
            | YardEntry::AgentsYou
            | YardEntry::Teammates
            | YardEntry::Grants
            | YardEntry::PairPhone
            | YardEntry::Depots
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => {}
        }
    }

    /// `.`: the walked band's ⋯ menu opens, or shuts again (the frame's H7).
    pub(crate) fn walked_menu(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.agents_band.clone() else {
            return;
        };
        if !self.walked_names(self.yard_entry()).contains(&name) {
            return;
        }
        match self.yard_entry() {
            YardEntry::Providers => self.toggle_providers_menu(&name, cx),
            YardEntry::Groups => self.toggle_group_menu(&name, cx),
            YardEntry::Routing if self.depot_routed().is_some() => {
                self.toggle_stage_menu(&name, cx)
            }
            YardEntry::Routing => self.toggle_route_menu(&name, cx),
            YardEntry::Depots => self.toggle_depot_menu(&name, cx),
            YardEntry::AgentsYou
            | YardEntry::Teammates
            | YardEntry::Grants
            | YardEntry::PairPhone
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => {}
        }
        if self.providers_menu.is_some() {
            self.menu_select_first = true;
        }
    }

    /// ⌘R (Ctrl+R) on Providers: Ask its limits again.
    pub(crate) fn walked_limits(&mut self, cx: &mut Context<Self>) {
        if self.yard_entry() == YardEntry::Providers {
            self.ask_limits_again(cx);
        }
    }

    /// ⌘⌫ (Ctrl+Backspace) on Providers: the walked band's Remove sign-in…,
    /// where it offers one; on Routing the walked route's Delete Route…;
    /// either popover asks before anything goes.
    pub(crate) fn walked_remove(&mut self, cx: &mut Context<Self>) {
        if self.yard_entry() == YardEntry::Routing {
            return self.walked_delete_route(cx);
        }
        if self.yard_entry() == YardEntry::Depots {
            return self.walked_remove_depot(cx);
        }
        if self.yard_entry() != YardEntry::Providers {
            return;
        }
        let Some(key) = self.acted_band() else {
            return;
        };
        let acts = self.provider_band_acts();
        if let Some((kind, _)) = acts
            .iter()
            .find(|band| band.key == key)
            .and_then(|band| band.removes.first())
        {
            let kind = kind.clone();
            self.confirm_remove(&kind, cx);
        }
    }

    /// Copy (⌘C, Ctrl+C) on the Agent groups and Routing entries: the
    /// walked band's command, as its menu's item; false where no band is
    /// walked to, and the window's own copy goes on.
    pub(crate) fn copy_walked(&mut self, cx: &mut Context<Self>) -> bool {
        // A panel or a question over the bands is no band's to be copied
        // from, and what is written in it stays.
        if !matches!(self.layer_over(), Some(Layer::Yard | Layer::Menu)) {
            return false;
        }
        if self.agents_shown() && self.acted_route().is_some() {
            self.copy_route_command(cx);
            return true;
        }
        if self.agents_shown() && self.acted_stage().is_some() {
            self.copy_depot_command(cx);
            return true;
        }
        match self
            .agent_groups_shown()
            .then(|| self.acted_band())
            .flatten()
        {
            Some(name) => {
                self.copy_group_command(&name, cx);
                true
            }
            None => false,
        }
    }

    /// A group's ⋯ menu stands open, or shuts again: one at a time, with
    /// the Providers bands' menus.
    pub(crate) fn toggle_group_menu(&mut self, name: &str, cx: &mut Context<Self>) {
        let key = menu_key(name);
        let open = self.providers_menu.as_deref() == Some(key.as_str());
        self.next_act();
        if !open {
            self.providers_menu = Some(key);
        }
        cx.notify();
    }

    /// A pull of a group's switch: it stands as pulled at once, and the yard
    /// is asked to pause or resume the group, with no card and no question.
    /// Nothing while a pull is out, or where the model asks nothing (a
    /// window not the operator's, a group not read).
    pub(crate) fn pull_group(&mut self, name: &str, on: bool, cx: &mut Context<Self>) {
        self.next_act();
        if self.agents_pulled.is_some() {
            cx.notify();
            return;
        }
        let effects = (self.model.as_ref()).map_or_else(Vec::new, |m| m.pull_group(name, on));
        if !effects.is_empty() {
            self.agents_pulled = Some((name.to_string(), on));
            self.change(cx, move |_| effects);
        }
        cx.notify();
    }

    /// The yard's answer to a pull of the open yard's: the switch stands as
    /// the group now reads; a refusal, or a call that got no answer, leaves
    /// it as it was read and says why at the band, until the next act. A
    /// call whose answer was lost (`model::answer_lost`: the edge heard
    /// nothing back, the wait ran out after the call went, the connection
    /// went, the answer could not be read) may have run, so the groups are
    /// read again, as a save's are, and the switch stands as they say; the
    /// band keeps the error's words, under a first line that says the group
    /// may not have changed.
    pub(crate) fn group_pulled(
        &mut self,
        session: u64,
        name: &str,
        refused: Option<crate::api::Error>,
        cx: &mut Context<Self>,
    ) {
        if session != self.session {
            return;
        }
        if self
            .agents_pulled
            .as_ref()
            .is_some_and(|(out, _)| out == name)
        {
            self.agents_pulled = None;
        }
        if let Some(err) = refused {
            let lost = crate::model::answer_lost(&err);
            self.agents_failed = Some((name.to_string(), err.to_string(), lost));
            if lost {
                self.change(cx, Model::reread_groups);
            }
        }
        cx.notify();
    }

    /// The Agent groups page's key hint bar, each key with its word: while
    /// an Edit panel stands its keys alone (esc cancels, and Enter saves
    /// once something changed); else the walk, the pull, the Edit and a new
    /// group, with the undo of the last save, naming its group, while it can
    /// be taken back.
    pub(crate) fn group_bar_keys(&self, cx: &App) -> Vec<Row> {
        if let Some(draft) = self.agents_editing.as_ref() {
            let changed =
                (self.draft_now(cx)).is_some_and(|now| group_edit(&draft.read, &now).is_some());
            let mut keys = vec![row("escape", "cancel", MAC)];
            if changed {
                keys.push(row(EDIT_KEY, "save", MAC));
            }
            return keys;
        }
        let mut keys = vec![
            row("tab", "switch", MAC),
            row("space", "pull", MAC),
            row(EDIT_KEY, "edit", MAC),
        ];
        if self.makes_groups() {
            keys.push(row("n", "new group", MAC));
        }
        if let Some(saved) = self.agents_saved.as_ref() {
            keys.push(row(UNDO_KEY, &format!("undo {}", saved.is.name), MAC));
        }
        keys
    }

    /// Enter on Agent groups: the Edit panel's Save where one stands open,
    /// else the Edit of the band walked to (or whose menu stands open).
    pub(crate) fn edit_walked(&mut self, cx: &mut Context<Self>) {
        // Nor under a prompt's editor, which may keep a panel of its own.
        if !self.agent_groups_shown() || self.group_prompt_shown() {
            return;
        }
        if self.agents_editing.is_some() {
            return self.save_group_edit(cx);
        }
        if let Some(name) = self.acted_band() {
            self.edit_group(&name, cx);
        }
    }

    /// Edit… on a group: its panel floats under its band with the group's
    /// settings as read, which the save is held to. Nothing where the window
    /// is not the operator's or the group is not read.
    pub(crate) fn edit_group(&mut self, name: &str, cx: &mut Context<Self>) {
        self.next_act();
        let Some(model) = self.model.as_ref().filter(|model| model.is_operator()) else {
            return;
        };
        let Some(group) = (model.groups().unwrap_or_default())
            .iter()
            .find(|group| group.name == name && agent_group(group))
        else {
            return;
        };
        self.agents_edit_generation = self.agents_edit_generation.wrapping_add(1);
        let read = Settings::of(group);
        self.agents_editing = Some(GroupDraft {
            generation: self.agents_edit_generation,
            group: name.to_string(),
            now: read.clone(),
            read,
            prompt: group.config.prompt.clone(),
            open_asked: None,
            sending: false,
            said: None,
        });
        // The Effort field takes the group's effort as the panel is next
        // drawn (`sync_group_fields`): the kit's field is set with a window.
        cx.notify();
    }

    /// The effort levels of the kind the edited group runs: the kind it
    /// names, or the one `Providers` lists it under. None where the kind is
    /// not known, whose Effort is a field to type in.
    pub(crate) fn edit_effort_levels(&self) -> Option<&'static [&'static str]> {
        let draft = self.agents_editing.as_ref()?;
        let model = self.model.as_ref()?;
        let group = (model.groups()?.iter()).find(|group| group.name == draft.group)?;
        let listed = (model.providers())
            .and_then(|providers| group_kind(group, providers))
            .map(|kind| kind.kind.as_str());
        effort_levels(listed.unwrap_or(group.config.kind.as_str()))
    }

    /// The Edit panel's settings as they stand: the draft's, with the
    /// effort typed in its field once the field holds this panel's, where
    /// the Effort is a field (a picked level is the draft's already).
    pub(crate) fn draft_now(&self, cx: &App) -> Option<Settings> {
        let draft = self.agents_editing.as_ref()?;
        let typed = (self.agents_fields.as_ref())
            .filter(|_| self.edit_effort_levels().is_none())
            .filter(|fields| fields.synced == Some(draft.generation))
            .map(|fields| fields.effort.read(cx).value().to_string());
        Some(Settings {
            effort: typed.unwrap_or_else(|| draft.now.effort.clone()),
            ..draft.now.clone()
        })
    }

    /// At the start of each frame where a group's Edit panel stands: the
    /// kit's controls made where they are not yet, the Effort field given
    /// the group's effort where it holds another panel's, each Select given
    /// its choices and the chosen one where they changed, and a list asked
    /// open opened once the panel stands drawn.
    pub(crate) fn sync_group_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.agents_editing.as_ref() else {
            return;
        };
        let (generation, effort) = (draft.generation, draft.read.effort.clone());
        let picks = PICKS.map(|pick| self.group_pick_choices(pick, cx));
        let make_pick = |pick: Pick| {
            move |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
                Picker::new(
                    searchable,
                    move |this, value, window, cx| {
                        this.pick_setting(pick, value, cx);
                        window.focus(&this.focus, cx);
                    },
                    window,
                    cx,
                )
            }
        };
        let mut fields = self
            .agents_fields
            .take()
            .unwrap_or_else(|| self.group_fields(window, cx));
        if fields.synced != Some(generation) {
            fields.synced = Some(generation);
            fields
                .effort
                .update(cx, |field, cx| field.set_value(effort, window, cx));
        }
        for (pick, choices) in PICKS.into_iter().zip(picks) {
            let Some((choices, chosen)) = choices else {
                continue;
            };
            let items: Vec<Choice> = (choices.iter())
                .map(|choice| group_choice(pick, choice))
                .collect();
            fields
                .picker_mut(pick)
                .sync(items, &chosen, make_pick(pick), window, cx);
        }
        // A list asked open opens in the frame that draws its panel, which
        // is one whose ⋯ was drawn before (`kit_hang`).
        let drawn = |draft: &GroupDraft| {
            self.panel_spots
                .drawn(&format!("agents group {} edit", draft.group))
        };
        let asked = (self.agents_editing.as_mut())
            .filter(|draft| drawn(draft))
            .and_then(|draft| draft.open_asked.take());
        if let Some(pick) = asked {
            fields.picker(pick).open_later(window, cx);
        }
        self.agents_fields = Some(fields);
    }

    /// The kit's controls of the Edit panel, made once: a pick in either
    /// Select sets its setting and hands the keys back to the window, so
    /// that Enter saves and esc shuts the panel as before the pick; Enter in
    /// the Effort field saves, and what is typed there redraws the foot.
    fn group_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) -> GroupFields {
        let select = |pick: Pick, window: &mut Window, cx: &mut Context<Self>| {
            Picker::new(
                false,
                move |this, value, window, cx| {
                    this.pick_setting(pick, value, cx);
                    window.focus(&this.focus, cx);
                },
                window,
                cx,
            )
        };
        let model = select(Pick::Model, window, cx);
        let login = select(Pick::Login, window, cx);
        let effort_pick = select(Pick::Effort, window, cx);
        let effort = cx.new(|cx| InputState::new(window, cx).placeholder(HARNESS_DEFAULT));
        cx.subscribe_in(
            &effort,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.save_group_edit(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        GroupFields {
            model,
            login,
            effort_pick,
            effort,
            synced: None,
        }
    }

    /// The picker of the Edit panel whose list stands open, if one does.
    pub(crate) fn group_list_open(&self, cx: &App) -> Option<Pick> {
        let fields = (self.agents_fields.as_ref()).filter(|_| self.group_panel_shown())?;
        PICKS
            .into_iter()
            .find(|pick| fields.picker(*pick).is_open(cx))
    }

    /// The Edit panel shuts with nothing saved: Cancel, esc, a press
    /// outside it. The field that held the focus is not drawn any more, so
    /// the window takes the keys again.
    pub(crate) fn shut_group_edit(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if self.agents_editing.take().is_none() {
            return;
        }
        let focus = self.focus.clone();
        match window {
            Some(window) => window.focus(&focus, cx),
            None => {
                let handle = self.handle;
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                });
            }
        }
        cx.notify();
    }

    /// What a picker of the open Edit panel offers, in its list's order,
    /// and what stands chosen: the models the group's harness lists, or the
    /// yard's users, each with the group's own first where it is not
    /// among them. The kit's Select is given these at each frame.
    pub(crate) fn group_pick_choices(&self, pick: Pick, cx: &App) -> Option<(Vec<String>, String)> {
        let draft = self.agents_editing.as_ref()?;
        let now = self.draft_now(cx)?;
        let model = self.model.as_ref()?;
        Some(match pick {
            Pick::Model => {
                let listed = (model.groups())
                    .and_then(|groups| groups.iter().find(|group| group.name == draft.group))
                    .zip(model.providers())
                    .and_then(|(group, providers)| group_kind(group, providers))
                    .map(|kind| kind.models.clone())
                    .unwrap_or_default();
                (model_choices(&draft.read.model, &listed), now.model)
            }
            Pick::Login => (
                login_choices(&draft.read.login_for, model.user_names()),
                now.login_for,
            ),
            Pick::Effort => (
                effort_choices(&draft.read.effort, self.edit_effort_levels()?),
                now.effort,
            ),
        })
    }

    /// A choice of a picker of the Edit panel: the model or the login, empty
    /// for the harness's own or the yard's. The kit's list shuts itself.
    pub(crate) fn pick_setting(&mut self, pick: Pick, value: String, cx: &mut Context<Self>) {
        if let Some(draft) = self.agents_editing.as_mut() {
            match pick {
                Pick::Model => draft.now.model = value,
                Pick::Login => draft.now.login_for = value,
                Pick::Effort => draft.now.effort = value,
            }
            cx.notify();
        }
    }

    /// The # Agents stepper: one more or one fewer, and never under 1.
    fn step_limit(&mut self, by: i64, cx: &mut Context<Self>) {
        if let Some(draft) = self.agents_editing.as_mut() {
            let next = draft.now.limit + by;
            if next >= 1 {
                draft.now.limit = next;
            }
            cx.notify();
        }
    }

    /// Save on the Edit panel: the changed settings alone, at once, with no
    /// card, no review and no unlock, held to the group as the panel read
    /// it, and `weighed` where the change is weighty, as the foot's line
    /// says. Nothing while nothing changed or a save is with the yard.
    pub(crate) fn save_group_edit(&mut self, cx: &mut Context<Self>) {
        let Some(now) = self.draft_now(cx) else {
            return;
        };
        let Some(draft) = self.agents_editing.as_mut() else {
            return;
        };
        if draft.sending {
            return;
        }
        let Some(edit) = group_edit(&draft.read, &now) else {
            return;
        };
        draft.sending = true;
        draft.said = None;
        let group = draft.group.clone();
        let generation = draft.generation;
        let session = self.session;
        self.ask_in(
            session,
            cx,
            {
                let group = group.clone();
                move |client, me| send_edit(client, &group, edit, me)
            },
            move |this, answered, cx| {
                if this.session != session {
                    return;
                }
                this.change_in(session, cx, |m| m.group_settings_read(&answered));
                let mine = (this.agents_editing.as_ref())
                    .is_some_and(|draft| draft.generation == generation);
                match answered {
                    Ok(change) => {
                        // The yard accepts a retry when it already holds
                        // the requested values. That answer has no change
                        // to undo, so replace the previous undo with none.
                        this.agents_saved = undo_edit(&change).map(|_| change);
                        let saved = Notice::done(format!("{group} saved"));
                        let saved = match this.agents_saved.is_some() {
                            true => saved.with(NoticeAct::Undo(Undo::Group)),
                            false => saved,
                        };
                        this.say_in(session, saved, cx);
                        if mine {
                            this.let_group_edit_go(cx);
                        }
                    }
                    Err(err) => {
                        let (words, refused) = save_failed_words(&err, "the group");
                        // The panel says it at its foot. Where it is not in
                        // view the person is told where they are.
                        if !(mine && this.group_panel_shown()) {
                            let said = match refused {
                                true => format!("{group} was not saved: {words}"),
                                false => format!("{group}: {words}"),
                            };
                            this.notice_in(session, said, cx);
                        }
                        if mine && let Some(draft) = this.agents_editing.as_mut() {
                            draft.sending = false;
                            draft.said = Some((words, refused));
                        }
                        if !refused {
                            this.change_in(session, cx, Model::reread_groups);
                        }
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// ⌘Z (Ctrl+Z) on the Agents view: the last save of the Edit panel
    /// written back, once: the values it changed as they were, held to the
    /// group as the save left it. A refusal, or a call with no answer, is
    /// said at the band.
    pub(crate) fn undo_group_save(&mut self, cx: &mut Context<Self>) {
        self.drop_stale_undo();
        let Some(change) = self.agents_saved.take() else {
            cx.notify();
            return;
        };
        self.group_toast_done(cx);
        self.next_act();
        let Some(edit) = undo_edit(&change) else {
            cx.notify();
            return;
        };
        let group = change.is.name.clone();
        let session = self.session;
        self.ask_in(
            session,
            cx,
            {
                let group = group.clone();
                move |client, me| send_edit(client, &group, edit, me)
            },
            move |this, answered, cx| {
                if this.session != session {
                    return;
                }
                this.change_in(session, cx, |m| m.group_settings_read(&answered));
                if answered.is_ok() {
                    let words = format!("{group} is as it was");
                    this.say_in(session, Notice::done(words), cx);
                }
                if let Err(err) = answered {
                    let (words, refused) = save_failed_words(&err, "the group");
                    // The toast's Undo can be pressed from any view: where
                    // the group's row is not drawn, the refusal is said there.
                    if !this.agent_groups_shown() {
                        let said = format!("{group} was not put back: {words}");
                        this.notice_in(session, said, cx);
                    }
                    this.agents_group_scroll_to = Some(group.clone());
                    this.agents_undo_failed = Some((group, words));
                    if !refused {
                        this.change_in(session, cx, Model::reread_groups);
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// The toast that offers to take a group's save back goes once it has
    /// been, by whichever way, or cannot be any more.
    fn group_toast_done(&mut self, cx: &mut Context<Self>) {
        let offers = (self.model.as_ref())
            .is_some_and(|m| m.notice.act == Some(NoticeAct::Undo(Undo::Group)));
        if offers {
            self.notice(String::new(), cx);
        }
    }

    /// The undo of the last save stands only while the group reads as that
    /// save left it: a read that says otherwise (another change since, the
    /// group gone) drops it.
    pub(crate) fn drop_stale_undo(&mut self) {
        let Some(saved) = self.agents_saved.as_ref() else {
            return;
        };
        let stands = (self.model.as_ref())
            .and_then(|model| model.groups())
            .and_then(|groups| groups.iter().find(|group| group.name == saved.is.name))
            .is_some_and(|group| Settings::of(group) == Settings::of(&saved.is));
        if !stands {
            self.agents_saved = None;
            // The toast that offered it says only what was saved.
            if let Some(model) = self.model.as_mut()
                && model.notice.act == Some(NoticeAct::Undo(Undo::Group))
            {
                model.notice.act = None;
            }
        }
    }

    /// The `agents-groups-edit` shot: builders' Edit panel open, its model
    /// changed to the frame's other Claude model, as a press would leave it
    /// (a shot has no pointer); `agents-groups-edit-model` the same with
    /// its Model's list open over the panel; and `agents-groups-saved`, the
    /// page after builders' limit was saved, which its foot says can be
    /// taken back. Posed once, when the groups are first read.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_group_edit(&mut self, cx: &mut Context<Self>) {
        let state = std::env::var("FOOTPLATE_SHOT");
        let open = match state.as_deref() {
            Ok("agents-groups-edit") => false,
            Ok("agents-groups-edit-model") => true,
            Ok("agents-groups-saved") => {
                let groups = self.model.as_ref().and_then(|model| model.groups());
                let is = groups.and_then(|all| all.iter().find(|group| group.name == "builders"));
                self.agents_saved = is.map(|is| GroupChange {
                    was: Group {
                        limit: is.limit - 1,
                        ..is.clone()
                    },
                    is: is.clone(),
                });
                if let Some(model) = self.model.as_mut() {
                    model.notice =
                        Notice::done("builders saved".into()).with(NoticeAct::Undo(Undo::Group));
                }
                return;
            }
            _ => return,
        };
        if self.agents_editing.is_some() {
            return;
        }
        self.edit_group("builders", cx);
        self.pick_setting(Pick::Model, "claude-opus-5-5".to_string(), cx);
        if open && let Some(draft) = self.agents_editing.as_mut() {
            draft.open_asked = Some(Pick::Model);
        }
    }

    /// Copy Command: `yardr group show <name>` on the clipboard.
    pub(crate) fn copy_group_command(&mut self, name: &str, cx: &mut Context<Self>) {
        self.next_act();
        cx.write_to_clipboard(ClipboardItem::new_string(group_command(name)));
        cx.notify();
    }

    /// The rail's Yard, at its foot over Settings, for every window with a
    /// yard open: its glyph over its word, as every tile of the rail. Its one
    /// mark is a small dot in the accent at the tile's top right, where a
    /// kind needs the person or a phone is being paired. It stays live while
    /// the yard is away, since the view lists what needs no answer then, but
    /// with no dot: what it last read says nothing of a yard that cannot be
    /// asked.
    pub(crate) fn agents_tile(
        &self,
        needing: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let live = self.down.is_none();
        let pairing = live && self.phone_pairing().is_some();
        rail_tile(
            "agents tile",
            yard_glyph(palette.text).into_any_element(),
            "Yard",
            self.agents_shown(),
            // The view stands while the yard is away, so the tile is a press.
            true,
            (marked(live, needing) || pairing).then_some(palette.accent),
            tip(live, needing, pairing),
            palette,
        )
        .on_click(cx.listener(|this, _, window, cx| this.toggle_agents(window, cx)))
    }

    /// The view's list: the entries the window lists ([`Footplate::yard_entries`])
    /// in the list column's rows, the
    /// chosen one filled as the open row of a mode's list is, a press on one
    /// showing it, each with what it holds counted under its name in quiet
    /// words once the yard has answered. "Providers" carries the rail item's
    /// dot at its right end where a kind needs the person. While "Routing"
    /// shows, its stages stand under it, each with its count of routes, and
    /// a press on one shows its routes.
    ///
    /// The rows stand in a scroll of their own and not in the modes' list
    /// body: that one tracks the handle which keeps where the modes' lists
    /// stood, and a list of three rows would take that to the top, so the
    /// list of the mode under the view would stand there when it is shut.
    /// Over them stands the head every list column starts with.
    pub(crate) fn agents_list(
        &self,
        model: Option<&Model>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let live = self.down.is_none();
        let now = chrono::Utc::now();
        let needing = model.map_or(0, |model| model.providers_needing(&now).len());
        let dot = marked(live, needing);
        let status = model.and_then(Model::provider_status);
        let count = |entry: YardEntry| -> Option<String> {
            match entry {
                YardEntry::AgentsYou => return self.agents_you_words(),
                YardEntry::Telemetry => return self.telemetry_words(),
                YardEntry::StartAtLogin => return self.start_at_login_words(),
                _ => {}
            }
            let model = model?;
            match entry {
                YardEntry::Providers => model
                    .providers()
                    .and_then(|providers| providers_count(blocks(providers).len(), needing)),
                YardEntry::Groups => model.groups().and_then(|groups| {
                    let (agents, paused) = agent_counts(groups, status);
                    groups_count(agents, paused)
                }),
                YardEntry::Routing => super::routing::routing_words(model),
                YardEntry::Teammates | YardEntry::Grants | YardEntry::PairPhone => {
                    self.people_words(entry, model)
                }
                YardEntry::Depots => self.depots_words(model),
                YardEntry::AgentsYou
                | YardEntry::Connection
                | YardEntry::Telemetry
                | YardEntry::StartAtLogin => None,
            }
        };
        // A pairing that is open says so at its group's head, where the
        // rail's dot leads.
        let pairing = self.phone_pairing().is_some();
        let shown = self.yard_entry();
        // Of an entry and the row chosen under it, that row alone is filled.
        let staged = shown == YardEntry::Routing && self.routing_at().is_some();
        let operator = model.is_some_and(Model::is_operator);
        let mut rows: Vec<AnyElement> = Vec::new();
        // The filled row, chosen by a key or from another place, comes in
        // view, the first with its head.
        let to_row = |filled: bool, first: bool| {
            (filled && self.agents_row_to).then(|| brings_in_view(&self.agents_rows, first))
        };
        for (group, entries) in yard::grouped(&self.yard_entries()) {
            rows.push(
                ui::section_label(group.key(), group.title(), palette)
                    .px(px(HEAD_INSET))
                    .when(group == yard::Group::People && pairing, |el| {
                        el.flex().items_center().justify_between().child(
                            div()
                                .debug_selector(|| "row pairing dot".to_string())
                                .flex_none()
                                // Under the dot of the rows, whose ground is
                                // set in from the column's edge.
                                .mr(px(LIST_INSET))
                                .size(px(ROW_LAMP))
                                .rounded_full()
                                .bg(palette.accent),
                        )
                    })
                    .into_any_element(),
            );
            for entry in entries {
                let id = entry.row();
                let count_selector = format!("{id} count");
                let filled = shown == entry && !(staged && entry == YardEntry::Routing);
                let words = count(entry).map(|words| capital(&words));
                let two = words.is_some() || entry.keeps_line(operator);
                // The line under the name is cut where the column is too
                // narrow for it, so the row says it whole under the pointer.
                let row = row_shell(id.clone(), filled, palette);
                let row = match &words {
                    Some(words) => tipped_row(row, &id, tip_words(words.clone())),
                    None => row,
                };
                let in_view = to_row(filled, rows.len() == 1);
                rows.push(
                    row.when(two, |el| el.min_h(px(ROW_TWO)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.agents_entry = entry;
                            this.screen_open = None;
                            // A menu or a popover stands over its band: it
                            // goes with the entry, and so does the walk.
                            this.leave_page(cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(rems(TYPE_LABEL))
                                        .child(entry.title()),
                                )
                                .children(words.map(|words| {
                                    meta_line(words, palette)
                                        .truncate()
                                        .debug_selector(move || count_selector)
                                })),
                        )
                        .when(entry == YardEntry::Providers && dot, |el| {
                            el.child(
                                div()
                                    .debug_selector(|| "agents entry dot".to_string())
                                    .flex_none()
                                    .size(px(ROW_LAMP))
                                    .rounded_full()
                                    .bg(palette.accent),
                            )
                        })
                        .children(in_view)
                        .into_any_element(),
                );
                if entry == YardEntry::Routing
                    && staged
                    && let Some(model) = model
                {
                    let in_view = || to_row(true, false).map(IntoElement::into_any_element);
                    rows.extend(self.routing_rows(model, in_view, palette, cx));
                }
            }
        }
        ui::scrolls(
            div()
                .id("agents rows")
                .debug_selector(|| "agents rows".to_string())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.agents_rows)
                .pb_2()
                .children(rows),
            &self.agents_rows,
        )
    }

    /// A stage's row under "Routing", set in under its entry: the mark of
    /// who takes a plain task there now (none from a yard before `now`),
    /// which the row says in words under the pointer, what the stage is called
    /// (`called`), and how many routes it has; filled where it is the
    /// stage shown, and a press shows it.
    pub(crate) fn stage_row(
        &self,
        (stage, called): (&str, &str),
        routes: &[&Route],
        shown: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = format!("agents stage {stage}");
        let count_selector = format!("{id} count");
        let lamp_selector = format!("{id} lamp");
        let answer = plain_task(routes, self.model.as_ref().map_or("", Model::operator));
        let picked = stage.to_string();
        let row = row_shell(id.clone(), shown, palette);
        let row = match (&answer, names::real(called, stage)) {
            (Some((answer, everyones)), _) => {
                let tip = tip_words(capital(&answer.words(*everyones)));
                let tip = super::arrivals::names_id(tip, called, stage);
                tipped_row(row, &id, tip)
            }
            (None, Some(real)) => tipped_row(row, &id, tip_words(real)),
            (None, None) => row,
        };
        row.pl(px(STAGE_INDENT))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.show_routing(RoutingAt::Wide(picked.clone()), cx)
            }))
            .children(answer.map(|(answer, _)| {
                let state = answer.lamp();
                let selector = format!("{lamp_selector} {state:?}");
                lamp(state, palette).debug_selector(move || selector.clone())
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_LABEL))
                    .child(called.to_string()),
            )
            .child(
                div()
                    .debug_selector(move || count_selector.clone())
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(routes.len().to_string()),
            )
    }

    /// The chosen entry's pane, beside the list column and to the window's
    /// right edge, as a mode's pane stands beside its list (Decide's
    /// Grants): a head with the entry's name and its counts as pills at the
    /// right, then what the yard last read as the entry shows it, as one
    /// column that scrolls. It starts at the window's top as a mode's pane
    /// does, its head in the title bar's strip: the column beside it has the
    /// band that keeps the traffic lights clear. It has no way back of its
    /// own: esc, the rail's item, the gear, a mode or a row shut the view;
    /// and no foot. `pane` is its width in pixels and `rem` the window's
    /// rem, which say whether a provider's band has the room for its one
    /// line or, as at the window's floor, lets its name block take what the
    /// line leaves; and the groups' names column the room its bands leave.
    pub(crate) fn talk_agents(
        &self,
        model: Option<&Model>,
        pane: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let entry = self.yard_entry();
        let narrow = !ledger_fits(pane, rem);
        // People & Access are panes of their own, with their own heads.
        if let (Some(people), Some(model)) = (entry.people(), model) {
            return self.talk_people(model, &people, (pane, rem), palette, cx);
        }
        // Agents & you's page and Connection's are no read of the yard: they
        // stand with no model, as while the yard is away, and have no counts
        // and no keys.
        if entry == YardEntry::Routing {
            return self.talk_routing(model, !narrow, palette, cx);
        }
        let model = match (entry, model) {
            (
                YardEntry::AgentsYou
                | YardEntry::Connection
                | YardEntry::Telemetry
                | YardEntry::StartAtLogin,
                _,
            )
            | (_, None) => {
                let (entry, page) = match entry {
                    YardEntry::AgentsYou => {
                        let listed = setting_stacks(pane, rem);
                        (entry, self.agents_you_page(listed, palette, cx))
                    }
                    YardEntry::Telemetry => (entry, self.telemetry_page(palette, cx)),
                    YardEntry::StartAtLogin => (entry, self.start_at_login_page(palette, cx)),
                    _ => (YardEntry::Connection, self.connection_page(palette, cx)),
                };
                let body = self.pane_body(entry).children(page);
                let head = ui::pane_head("agents", entry.title(), palette);
                return self.pane_frame(head, body, None);
            }
            (_, Some(model)) => model,
        };
        let now = chrono::Local::now();
        let needing = model.providers_needing(&now.with_timezone(&Utc));
        let providers = model.providers();
        let status = model.provider_status();
        let mut head = ui::pane_head("agents", entry.title(), palette);
        if let (YardEntry::Groups, Some(groups)) = (entry, model.groups()) {
            let (agents, paused) = agent_counts(groups, status);
            if let Some(words) = groups_count(agents, paused) {
                head = head.quiet(words);
            }
        }
        if entry == YardEntry::Providers {
            head = match needing.len() {
                0 => head,
                1 => head.quiet("1 needs you"),
                n => head.quiet(format!("{n} need you")),
            };
        }
        if entry == YardEntry::Groups
            && let Some(button) = self.new_group_button("agents new group", cx)
        {
            head = head.trail(button);
        }
        if entry == YardEntry::Depots {
            head = head.tip(super::depots::depots_tip());
            if let Some(button) = self.depots_button(cx) {
                head = head.trail(button);
            }
        }
        let body = self.pane_body(entry);
        let body = match entry {
            YardEntry::Providers => {
                // The quiet line, over what was read or alone before any
                // read; and a read that failed says so over what it left, in
                // plain words and no red. What the status
                // says needs the person stands before the yard has answered
                // `Providers`, which runs its agents and takes its time: the
                // rail's dot says so already.
                let mut body = body;
                if asking(
                    model.providers_asking(),
                    providers.is_some(),
                    model.providers_notice().is_some(),
                ) {
                    body = body.child(quiet("providers asking", ASKING.to_string(), palette));
                }
                if let Some(notice) = model.providers_notice() {
                    body = body.child(quiet("providers notice", begun(notice), palette));
                }
                if let Some(notice) = model.provider_status_notice() {
                    body = body.child(quiet("providers status notice", begun(notice), palette));
                }
                let failed = self.providers_failed.as_ref().and_then(|(kind, step)| {
                    let words = model.provider_step_refused(kind)?;
                    Some((kind.as_str(), *step, words))
                });
                providers_available(
                    body,
                    model,
                    &needing,
                    providers,
                    status,
                    ledger_layout(pane, rem),
                    PageActs {
                        open: self
                            .providers_menu
                            .as_deref()
                            .filter(|key| self.menu_at_dots(key)),
                        pressed: self
                            .providers_menu
                            .as_deref()
                            .filter(|key| self.menu_at_pointer(key)),
                        menu: self.open_menu.as_ref().map(|open| &open.menu),
                        spots: &self.panel_spots,
                        confirm: self.providers_confirm.as_deref(),
                        failed,
                        pulled: self.providers_pulled.as_ref(),
                        focused: self.agents_band.as_deref(),
                    },
                    |key, first, cx| {
                        (self.agents_group_scroll_to.as_deref() == Some(key)).then(|| {
                            self.brought_in_view(&self.agents_providers_scroll, first, cx)
                                .into_any_element()
                        })
                    },
                    palette,
                    cx,
                )
            }
            YardEntry::Groups => {
                let names = (model.groups().unwrap_or_default().iter())
                    .filter(|group| agent_group(group))
                    .map(|group| group.name.chars().count());
                let layout = group_layout(pane, rem, !narrow, names.max().unwrap_or(0));
                self.groups_page(body, model, layout, palette, cx)
            }
            YardEntry::Depots => self.depots_page(body, model, (pane, rem), palette, cx),
            YardEntry::Routing
            | YardEntry::AgentsYou
            | YardEntry::Teammates
            | YardEntry::Grants
            | YardEntry::PairPhone
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => body,
        };
        // The key hint bar: the keys that act on the page, where any does,
        // while the window draws its key hints. Where it draws none the
        // pane's body has the bar's height, and the cheatsheet has the keys;
        // what the bar said that is no key hint, that the last save can
        // still be taken back, stays as a quiet line where the bar stood.
        let foot = match entry {
            _ if !self.hints() => self
                .undo_promise(entry, model)
                .map(|words| undo_foot(words, palette)),
            YardEntry::Groups => (model.groups())
                .is_some_and(|groups| groups.iter().any(agent_group))
                .then(|| key_bar(&self.group_bar_keys(cx), palette)),
            YardEntry::Providers => {
                let acts = self.provider_band_acts();
                let keys = provider_bar_keys(&acts, self.acted_band().as_deref(), MAC);
                (!keys.is_empty()).then(|| key_bar(&keys, palette))
            }
            YardEntry::Depots => {
                let keys = self.depot_bar_keys();
                (!keys.is_empty()).then(|| key_bar(&keys, palette))
            }
            YardEntry::Routing
            | YardEntry::AgentsYou
            | YardEntry::Teammates
            | YardEntry::Grants
            | YardEntry::PairPhone
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => None,
        };
        let foot = foot.map(|foot| self.foot_clear(foot));
        self.pane_frame(head, body, foot)
    }

    /// Routing's pane: a stage of the yard-wide routes or a depot, under a
    /// head that says where it stands and what is there, or why there is
    /// neither (`routing_state`).
    fn talk_routing(
        &self,
        model: Option<&Model>,
        line: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let entry = YardEntry::Routing;
        let at = self.routing_at();
        let mut head = ui::pane_head("agents", entry.title(), palette);
        if let Some(model) = model {
            match &at {
                Some(RoutingAt::Wide(stage)) => {
                    let stages = routed(model);
                    let routes = stages.iter().find(|(name, _)| name == stage);
                    let ids: Vec<&str> = stages.iter().map(|(name, _)| *name).collect();
                    let called = (ids.iter().position(|name| name == stage))
                        .map(|at| names::wide(model.depots(), &ids).swap_remove(at))
                        .unwrap_or_else(|| stage.clone());
                    let lead = crumbs(&[entry.title(), "Yard-Wide", &called], palette);
                    let key = "agents head called".to_string();
                    head = ui::pane_head("agents", "", palette)
                        .lead(ui::named(lead, key, &called, stage))
                        .quiet(stage_words(
                            routes.map_or(&[], |(_, routes)| routes),
                            model.operator(),
                        ));
                    if model.is_operator() {
                        head = head.trail(self.new_route_button(palette, cx));
                    }
                }
                Some(RoutingAt::Depot(depot)) => head = self.routed_head(model, depot, palette),
                None => {}
            }
        }
        let (body, listed) = self.routing_state(self.pane_body(entry), model, palette, cx);
        let body = match (model.filter(|_| listed), &at) {
            (Some(model), Some(RoutingAt::Depot(depot))) => {
                self.depot_page(body, model, depot, line, palette, cx)
            }
            (Some(model), Some(RoutingAt::Wide(_))) => {
                self.routing_page(body, model, line, palette, cx)
            }
            _ => body,
        };
        let keyed = !self.walked_names(entry).is_empty()
            || self.route_panel_shown()
            || self.agents_route_saved.is_some();
        let foot = match (self.hints(), model) {
            (true, _) => keyed.then(|| key_bar(&self.route_bar_keys(cx), palette)),
            (false, Some(model)) => self
                .undo_promise(entry, model)
                .map(|words| undo_foot(words, palette)),
            (false, None) => None,
        };
        let foot = foot.map(|foot| self.foot_clear(foot));
        self.pane_frame(head, body, foot)
    }

    /// What the page's foot keeps of its key hint bar where the window draws
    /// none: that the last save can still be taken back, and by which key.
    /// It stands exactly while the bar would name that undo: the page lists
    /// what its keys act on, and no panel or popover stands open with keys
    /// of its own. A save's undo is one press of that key and nothing else
    /// in the window, so with neither a bar nor this line a person would
    /// not know that a save just made can be put back.
    fn undo_promise(&self, entry: YardEntry, model: &Model) -> Option<String> {
        match entry {
            YardEntry::Groups => {
                let listed = (model.groups()).is_some_and(|groups| groups.iter().any(agent_group));
                let saved = self.agents_saved.as_ref()?;
                (listed && self.agents_editing.is_none())
                    .then(|| group_undo_line(&saved.is.name, &spell(UNDO_KEY, MAC)))
            }
            YardEntry::Routing => self.route_undo_promise(),
            YardEntry::Depots => self.depot_undo_promise(),
            YardEntry::Providers
            | YardEntry::AgentsYou
            | YardEntry::Teammates
            | YardEntry::Grants
            | YardEntry::PairPhone
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => None,
        }
    }

    /// The scrolling column an entry's page stands in. Each entry's has an
    /// id of its own, so that a scroll in one is not carried to the other.
    fn pane_body(&self, entry: YardEntry) -> Stateful<Div> {
        div()
            .id(("agents pane", entry as usize))
            .debug_selector(|| "agents pane".to_string())
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .map(|el| match entry {
                YardEntry::Groups => el.track_scroll(&self.agents_groups_scroll),
                YardEntry::Providers => el.track_scroll(&self.agents_providers_scroll),
                YardEntry::Routing => el.track_scroll(&self.agents_routes_scroll),
                YardEntry::Depots => el.track_scroll(&self.depots.scroll),
                _ => el,
            })
            .px(px(PANE_SIDE))
            .py_5()
            .flex()
            .flex_col()
            // The rows of the groups, of the providers and of a stage's routes
            // stand in one container, and each other page's bands apart.
            .map(|el| match entry {
                YardEntry::Groups
                | YardEntry::Providers
                | YardEntry::Routing
                | YardEntry::Depots => el,
                _ => el.gap(px(CARDS_GAP)),
            })
    }

    /// The pane round an entry's page: its head, the page, and its key hint
    /// bar where it has one.
    fn pane_frame(&self, head: ui::PaneHead, body: Stateful<Div>, foot: Option<Div>) -> Div {
        div()
            .debug_selector(|| "agents content".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(head)
            .child(body)
            .children(foot)
    }
}

/// The page's foot where the window draws no key hints and the last save
/// can still be taken back: the one sentence of the bar that is no key
/// hint, as a quiet line (`ui::promise_row`) under the bar's hairline and
/// in its place. A bar high, and taller where a narrow pane wraps the line.
fn undo_foot(words: String, palette: Palette) -> Div {
    div()
        .flex_none()
        .min_h(px(FOOT_HIGH))
        .flex()
        .items_center()
        .px(px(PANE_SIDE))
        .border_t_1()
        .border_color(palette.line)
        .child(promise_row(words, UNDO_PROMISE, palette).min_w_0())
}

/// The page's foot (look.md's key hint bar): one line under a hairline,
/// each key that acts on the page now in a kit `Kbd` with its word after it.
fn key_bar(keys: &[Row], palette: Palette) -> Div {
    key_bar_of("agents", keys, palette)
}

/// A page's key hint bar, its selectors under `page` (`<page> keys`, and
/// `<page> key <code>` for each): the Agents view's and Decide's.
pub(crate) fn key_bar_of(page: &'static str, keys: &[Row], palette: Palette) -> Div {
    div()
        .debug_selector(move || format!("{page} keys"))
        .overflow_hidden()
        .flex_none()
        .h(px(FOOT_HIGH))
        .flex()
        .items_center()
        .gap_4()
        .px(px(PANE_SIDE))
        .border_t_1()
        .border_color(palette.line)
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .children(keys.iter().map(|key| {
            let selector = format!("{page} key {}", key.code);
            div()
                .debug_selector(move || selector.clone())
                .flex()
                .items_center()
                .gap_1()
                .child(Kbd::label(key.keys.clone()))
                .child(key.what.clone())
        }))
}

/// A page's key hint bar that wraps its keys onto another row when the pane
/// is too narrow for one, keeping each key and its whole label visible.
pub(crate) fn key_bar_wrapped_of(page: &'static str, keys: &[Row], palette: Palette) -> Div {
    div()
        .debug_selector(move || format!("{page} keys"))
        .flex_none()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .px(px(PANE_SIDE))
        .border_t_1()
        .border_color(palette.line)
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .children(keys.iter().map(|key| {
            let selector = format!("{page} key {}", key.code);
            div()
                .debug_selector(move || selector.clone())
                .flex_none()
                .h(px(FOOT_HIGH))
                .flex()
                .items_center()
                .gap_1()
                .whitespace_nowrap()
                .child(Kbd::label(key.keys.clone()))
                .child(key.what.clone())
        }))
}

/// The gap between a fitted bar's keys: narrower than the Agents view's,
/// as Decide's frames draw their longer bar.
const FIT_GAP: f32 = 8.;

/// A key hint bar that holds what fits of its keys and drops the rest
/// whole, from the end, never half a key: the keys wrap in a box one bar
/// high, and the lines past the first are clipped. Decide's bar, whose keys
/// may outrun a narrow pane; the caller may add what stands at its right.
pub(crate) fn key_bar_fitted(page: &'static str, keys: &[Row], palette: Palette) -> Div {
    div()
        .debug_selector(move || format!("{page} keys"))
        .overflow_hidden()
        .flex_none()
        .h(px(FOOT_HIGH))
        .flex()
        .items_center()
        .gap(px(FIT_GAP))
        .px(px(PANE_SIDE))
        .border_t_1()
        .border_color(palette.line)
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(FOOT_HIGH))
                .overflow_hidden()
                .flex()
                .flex_wrap()
                .gap_x_4()
                .children(keys.iter().map(|key| {
                    let selector = format!("{page} key {}", key.code);
                    div()
                        .debug_selector(move || selector.clone())
                        .flex_none()
                        .h(px(FOOT_HIGH))
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(Kbd::label(key.keys.clone()))
                        .child(key.what.clone())
                })),
        )
}

/// What a popover asks: the name its selectors stand under, the question in
/// words, and where it hangs ([`PanelSpots::hang`]). It is [`WHY_WIDE`] wide
/// and holds its question alone, but where a caller says otherwise.
pub(crate) struct Question {
    selector: String,
    question: String,
    body: Option<AnyElement>,
    wide: f32,
    hang: Hang,
    held: bool,
}

impl Question {
    pub(crate) fn new(selector: String, question: String, hang: Hang) -> Question {
        Question {
            selector,
            question,
            body: None,
            wide: WHY_WIDE,
            hang,
            held: false,
        }
    }

    /// Whether the act waits: it is drawn off, and the question stands.
    pub(crate) fn held(mut self, held: bool) -> Question {
        self.held = held;
        self
    }

    /// Another width, in pixels.
    pub(crate) fn wide(mut self, wide: f32) -> Question {
        self.wide = wide;
        self
    }

    /// What stands under the question, where one string does not say it all.
    pub(crate) fn body(mut self, body: impl IntoElement) -> Question {
        self.body = Some(body.into_any_element());
        self
    }
}

/// The popover that asks before what cannot be undone or needs the person's
/// word, at the control that opened it (look.md: confirm only what cannot be
/// undone, as a popover): the one question, with Cancel and the act, which
/// acts at once: in red where it takes something away (`danger`), filled
/// where it does not. Cancel and a press outside it call `cancel`, asking
/// nothing; the act calls `confirm`. Its selectors stand under the
/// question's (`<selector> cancel`, `<selector> <word>`). Remove sign-in…,
/// Delete Route… and Shell cards' Turn on… are this one popover.
#[allow(clippy::too_many_arguments)]
pub(crate) fn confirm_popover(
    ask: Question,
    word: &'static str,
    verb: &'static str,
    danger: bool,
    palette: Palette,
    cx: &mut Context<Footplate>,
    cancel: fn(&mut Footplate, &mut Context<Footplate>),
    confirm: impl Fn(&mut Footplate, &mut Context<Footplate>) + 'static,
) -> Div {
    let act = format!("{} {word}", ask.selector);
    let act = match danger {
        true => ui::button_danger(act, verb, palette),
        false => ui::button_filled(act, verb),
    }
    .disabled(ask.held);
    let buttons = div()
        .flex()
        .justify_end()
        .gap_2()
        .child(
            ui::button_bezel(format!("{} cancel", ask.selector), "Cancel")
                .on_click(cx.listener(move |this, _, _, cx| cancel(this, cx))),
        )
        .child(act.on_click(cx.listener(move |this, _, _, cx| confirm(this, cx))));
    question_box(ask, buttons, palette, cx, cancel)
}

/// A question over `buttons`, floating from the control it is about. A
/// press outside it calls `cancel`.
pub(crate) fn question_box(
    ask: Question,
    buttons: Div,
    palette: Palette,
    cx: &mut Context<Footplate>,
    cancel: fn(&mut Footplate, &mut Context<Footplate>),
) -> Div {
    let selector = ask.selector;
    let id = SharedString::from(selector.clone());
    let words = div()
        .id("words")
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_2p5()
        .text_color(palette.text)
        // Over more than a sentence the question is its title.
        .child(
            div()
                .flex_none()
                .when(ask.body.is_some(), |el| {
                    el.font_weight(FontWeight::SEMIBOLD)
                })
                .child(ask.question),
        )
        .children(ask.body.map(|body| div().flex_none().child(body)));
    let el = div()
        .debug_selector(move || selector.clone())
        .occlude()
        .w(px(ask.wide))
        .flex()
        .flex_col()
        .gap_2p5()
        .px_3()
        .py_2p5()
        .text_size(rems(TYPE_BODY))
        .on_mouse_down_out(cx.listener(move |this, _: &MouseDownEvent, _, cx| {
            cancel(this, cx);
            cx.stop_propagation();
        }))
        .child(words)
        .child(buttons.flex_none());
    popped(el, id, ask.hang, palette, cx)
}

/// `el` as a popover that hangs as `hang` says (look.md's float): its
/// ground and lift, no higher and no wider than the window leaves, so that
/// what of it scrolls does, and entering toward its control. Its frame is
/// `el`'s own, in an element that keeps its place while it enters.
pub(crate) fn popped(
    el: Div,
    id: impl Into<ElementId>,
    hang: Hang,
    palette: Palette,
    cx: &App,
) -> Div {
    let el = ui::floating(el, ui::Level::Pop, palette)
        .max_w(hang.most.width)
        .max_h(hang.most.height);
    div().child(motion::enter(el, id, motion::Kind::Pop, hang.side, cx))
}

impl Footplate {
    /// The "Agent Groups" page: a row for each group an agent runs in, in the
    /// store's order, each with its ⋯ and its switch at its right end, then
    /// the crew members under a heading of their own, each with its harness
    /// and its model, in the columns `layout` has the room for. Where the
    /// yard has neither, the page says so.
    fn groups_page(
        &self,
        body: Stateful<Div>,
        model: &Model,
        layout: GroupLayout,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> Stateful<Div> {
        let mono = select::mono(cx);
        let providers = model.providers();
        let status = model.provider_status();
        let now = Utc::now();
        let needing = model.providers_needing(&now);
        let cards = model.step_cards();
        let read = Read {
            out: model.groups_asking(),
            read: model.groups().is_some(),
            notice: model.groups_notice(),
            unserved: model.groups_unserved(),
        };
        let mut body = read_lines(
            body,
            "agents asking",
            model::GROUPS_TOO_OLD,
            read,
            palette,
            10.,
        );
        let groups: Vec<&Group> = (model.groups().unwrap_or_default())
            .iter()
            .filter(|group| agent_group(group))
            .collect();
        // The crew members run a harness too, and are no group's: a section
        // of their own at the end, in the same columns. They stand in what
        // `Providers` answers, so a yard that has not answered shows none.
        let crew = providers.map(crew).unwrap_or_default();
        if model.groups().is_some() && groups.is_empty() {
            body = body.child(match crew.is_empty() {
                true => ui::empty_state(
                    "agents groups none",
                    ui::bot_glyph(32., palette.faint).into_any_element(),
                    "No Agent Groups",
                    NO_GROUPS,
                    self.new_group_button("agents groups new", cx),
                    palette,
                ),
                false => quiet("agents groups none", NO_GROUPS.to_string(), palette),
            });
        }
        let count = groups.len();
        let rows: Vec<AnyElement> = groups
            .iter()
            .enumerate()
            .map(|(place, group)| {
                let name = group.name.clone();
                let on = switch_on(group, status, self.agents_pulled.as_ref());
                let failed = (self.agents_failed.as_ref())
                    .map(|(name, words, _)| (name, words))
                    .or(self
                        .agents_undo_failed
                        .as_ref()
                        .map(|(name, words)| (name, words)))
                    .filter(|(failed, _)| **failed == name)
                    .map(|(_, words)| words.as_str());
                let fix =
                    failed.and_then(|_| group_fix(group, providers, &needing, status, &cards));
                let key = menu_key(&name);
                let walked = self.agents_band.as_deref() == Some(name.as_str());
                let open = self.menu_at_pointer(&key)
                    || self.menu_at_dots(&key)
                    || (self.agents_editing.as_ref()).is_some_and(|draft| draft.group == name);
                let end = self.group_end(group, on, failed, fix, palette, cx);
                let row = group_row_drawn(
                    GroupRow {
                        selector: format!("agents group {name}"),
                        name: &group.name,
                        mark: match (failed.is_some(), on) {
                            (true, _) => Lamp::Failed,
                            (false, true) => Lamp::Ok,
                            (false, false) => Lamp::Paused,
                        },
                        under: match (failed.is_some(), on) {
                            (true, _) => Some((self.refused_short(&name, on), true)),
                            (false, true) => None,
                            (false, false) => Some((PAUSED, false)),
                        },
                        quiet: !on,
                        fields: group_fields(group, providers),
                        end,
                        takes: true,
                        state: RowState::of(walked, open),
                        ends: (
                            place == 0 && !matches!(layout, GroupLayout::Line(_)),
                            place + 1 == count,
                        ),
                    },
                    layout,
                    mono.as_ref(),
                    palette,
                )
                .when(
                    self.agents_group_scroll_to.as_deref() == Some(name.as_str()),
                    |row| {
                        row.child(self.brought_in_view(&self.agents_groups_scroll, place == 0, cx))
                    },
                )
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    match event.click_count() {
                        1 => this.press_row(&name, cx),
                        2 => this.edit_group(&name, cx),
                        // The rest of a quick run is not a press of its own.
                        _ => {}
                    }
                }));
                menu_on_right_press(row, key, cx).into_any_element()
            })
            .collect();
        if !rows.is_empty() {
            body = body.child(
                page_group("agents groups", palette)
                    .children(group_heads_drawn(layout, palette))
                    .children(rows),
            );
        }
        if !crew.is_empty() {
            let count = crew.len();
            let (headed, line) = (groups.is_empty(), matches!(layout, GroupLayout::Line(_)));
            body = body
                .child(
                    div()
                        .debug_selector(|| "agents crew".to_string())
                        .flex_none()
                        .child(ui::section_label("agents-crew", CREW, palette)),
                )
                .child(
                    page_group("agents crew rows", palette)
                        // Said once on the page: over the groups where there
                        // are any.
                        .children(group_heads_drawn(layout, palette).filter(|_| headed))
                        .children(crew.into_iter().enumerate().map(|(place, used)| {
                            group_row_drawn(
                                GroupRow {
                                    selector: format!("agents crew {}", used.name),
                                    name: used.name,
                                    mark: Lamp::Ok,
                                    under: None,
                                    quiet: false,
                                    fields: crew_fields(&used),
                                    end: end_room(),
                                    takes: false,
                                    state: RowState::Rest,
                                    ends: (place == 0 && !(headed && line), place + 1 == count),
                                },
                                layout,
                                mono.as_ref(),
                                palette,
                            )
                        })),
                );
        }
        body
    }

    /// A press on a row: the keys act on it from here on.
    fn press_row(&mut self, name: &str, cx: &mut Context<Self>) {
        self.next_act();
        self.agents_band = Some(name.to_string());
        cx.notify();
    }

    /// What stands in the row asked for (`show_group`, a walk) for the frame
    /// it is first drawn in: it moves its page's `scroll` by as little as
    /// brings the row in view, and is then done. The `first` one comes with
    /// what stands over it, the columns' heads.
    pub(crate) fn brought_in_view(
        &self,
        scroll: &ScrollHandle,
        first: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let scroll = scroll.clone();
        let view = cx.entity().downgrade();
        canvas(
            move |row: Bounds<Pixels>, window, cx| {
                bring(&scroll, first, row, window);
                cx.defer(move |cx| {
                    let _ = view.update(cx, |this, _| this.agents_group_scroll_to = None);
                });
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0()
    }

    /// The words under the name of a group whose last act failed: where it
    /// stands, which the popover at its switch says whole.
    pub(crate) fn refused_short(&self, name: &str, on: bool) -> &'static str {
        match (
            self.agents_undo_failed.as_ref(),
            self.agents_failed.as_ref(),
        ) {
            (Some((undone, _)), _) if undone == name => "Not put back",
            (_, Some((lost, _, true))) if lost == name => "May not have changed",
            _ if on => "Still running",
            _ => "Still paused",
        }
    }

    /// What the popover at a group's switch says first: for an undo the yard
    /// refused or did not answer, that it was not put back; for a pull whose
    /// answer was lost, that the group may not have changed (it may have run,
    /// and the groups are read again, so no rollback is claimed); for any
    /// other refused pull, where the group went back to.
    pub(crate) fn refused_heading(&self, name: &str, on: bool) -> String {
        match (
            self.agents_undo_failed.as_ref(),
            self.agents_failed.as_ref(),
        ) {
            (Some((undone, _)), _) if undone == name => format!("{name} was not put back"),
            (_, Some((lost, _, true))) if lost == name => may_not_have_changed(name),
            _ => went_back(name, on),
        }
    }

    /// An agent group's right end: its ⋯, with its menu floating under it
    /// while it stands open, and its switch, with the popover of a refused
    /// pull floating under it while it stands. Nothing of the page moves for
    /// either.
    fn group_end(
        &self,
        group: &Group,
        on: bool,
        failed: Option<&str>,
        fix: Option<(String, Next, String)>,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> AnyElement {
        let name = group.name.clone();
        let key = menu_key(&name);
        // The ⋯ stands selected while its menu or its band's Edit panel does
        // under it.
        let editing = (self.agents_editing.as_ref()).filter(|draft| draft.group == name);
        let open = self.menu_at_dots(&key);
        let dots = dots_control(
            format!("agents group {name} menu"),
            open || editing.is_some(),
            cx.listener({
                let name = name.clone();
                move |this, _, _, cx| this.toggle_group_menu(&name, cx)
            }),
        );
        let panel = editing.and_then(|draft| self.edit_panel(draft, palette, cx));
        let menu = open
            .then(|| self.open_menu_for(&key))
            .flatten()
            .map(|popup| menu_frame(format!("agents group {name} menu list"), popup, cx));
        let dots = kit_hang(
            dots,
            format!("agents group {name} edit"),
            &self.panel_spots,
            panel.or(menu),
        );
        let switch = switch_control(
            format!("agents group {name} switch"),
            on,
            switch_tip(group),
            Some(cx.listener({
                let name = name.clone();
                move |this, _: &bool, window, cx| {
                    // The kit's Switch focuses itself on click even with
                    // tab_stop(false); returning focus keeps Agents keys active
                    // when Tab leaves this entry.
                    window.focus(&this.focus, cx);
                    this.pull_group(&name, !on, cx);
                }
            })),
        );
        let why = failed.map(|words| {
            why_panel(
                format!("agents group {name}"),
                self.refused_heading(&name, on),
                words,
                fix,
                self.panel_spots
                    .hang(&format!("agents group {name} why"), WHY_TALL),
                palette,
                cx,
            )
        });
        let switch = kit_hang(
            // The kit's Switch takes the focus with a press of either button;
            // a right press on it is nobody's, and gives the keys back.
            div()
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                    }),
                )
                .relative()
                .flex_none()
                .child(switch),
            format!("agents group {name} why"),
            &self.panel_spots,
            why,
        );
        div()
            .flex_none()
            .w(rems(BAND_END))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(END_GAP))
            // A press on a control is not the row's.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(dots)
            .child(switch)
            .into_any_element()
    }
}

/// The Edit panel, in pixels: its width, and the width of its labels'
/// column.
pub(crate) const EDIT_WIDE: f32 = 380.;
pub(crate) const EDIT_LABEL: f32 = 64.;

/// One line of the Edit panel: its label in the meta role, `faint`, in a
/// column of its own, and the control or value beside it in the label role.
pub(crate) fn edit_line(
    label: impl IntoElement,
    control: impl IntoElement,
    palette: Palette,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2p5()
        .child(
            div()
                .flex_none()
                .w(px(EDIT_LABEL))
                .text_size(rems(TYPE_META))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(rems(TYPE_LABEL))
                .text_color(palette.text)
                .child(control),
        )
}

/// How high the kit's fields stand at one line.
const FIELD_LINE: gpui::Rems = rems(2.);

/// [`edit_line`] of a control that can be more lines high than one: its label
/// stands at the first of them.
pub(crate) fn edit_lines(label: &'static str, control: impl IntoElement, palette: Palette) -> Div {
    let first = div().h(FIELD_LINE).flex().items_center().child(label);
    edit_line(first, control, palette).items_start()
}

/// What an Edit panel is made of besides its lines (a group's, a route's and
/// a crew member's switch are the one panel): its selector, its title (what
/// it edits), where it hangs, what the selectors of its foot stand under
/// (`part`), the word of the button that saves (`act`), its width, the rows of its foot (each change by its label, as it was and as it is),
/// the weight line where the save is weighty, what the last save that did
/// not go says (in red where the yard refused it), whether Save takes a
/// press, whether a save is with the yard, and what Save and Cancel (or
/// esc, or a press outside) do.
pub(crate) struct EditShell {
    pub selector: String,
    pub title: String,
    pub hang: Hang,
    pub part: &'static str,
    pub act: &'static str,
    pub wide: f32,
    pub changes: Vec<(&'static str, String, String)>,
    pub weight: Option<&'static str>,
    pub said: Option<(String, bool)>,
    pub can_save: bool,
    pub sending: bool,
    pub save: fn(&mut Footplate, &mut Context<Footplate>),
    pub cancel: fn(&mut Footplate, Option<&mut Window>, &mut Context<Footplate>),
}

/// The Edit panel, floating from the control that opened it (look.md's
/// float, by [`kit_hang`]): its title, `lines` under one another, which
/// scroll where the window has no room for them, then its foot: each change
/// as it was → as it is, what the last save that did not go says, the
/// weight line, and Cancel and Save, the filled one, disabled while the
/// shell says it takes no press and loading while a save is with the yard.
/// A press outside it shuts it with nothing saved, but for one on the rail or
/// the list, which leaves the page: what was changed waits there.
pub(crate) fn edit_shell(
    shell: EditShell,
    lines: Div,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let mono = select::mono(cx);
    let part = shell.part;
    let changes = shell.changes.into_iter().map(|(label, was, is)| {
        let selector = format!("{part} change {label}");
        div()
            .debug_selector(move || selector.clone())
            .flex()
            .items_baseline()
            .gap_2p5()
            .child(
                div()
                    .flex_none()
                    .w(px(EDIT_LABEL))
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(label),
            )
            .child(
                div()
                    .min_w_0()
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.text)
                    .when_some(mono.clone(), |el, mono| el.font_family(mono))
                    .child(format!("{was} \u{2192} {is}")),
            )
    });
    let weight = shell.weight.map(|line| {
        div()
            .debug_selector(move || format!("{part} weight"))
            .text_size(rems(TYPE_BODY))
            .text_color(palette.faint)
            .child(line)
    });
    let said = shell.said.map(|(words, refused)| {
        div()
            .debug_selector(move || format!("{part} said"))
            .text_size(rems(TYPE_BODY))
            .text_color(match refused {
                true => palette.warn,
                false => palette.faint,
            })
            .child(words)
    });
    let told = changes.len() > 0 || said.is_some();
    let (save_act, cancel_act) = (shell.save, shell.cancel);
    let save = ui::focus_ring(
        ui::button_filled(format!("{part} {}", shell.act.to_lowercase()), shell.act),
        palette,
    )
    .disabled(!shell.can_save)
    .loading(shell.sending)
    .on_click(cx.listener(move |this, _, _, cx| save_act(this, cx)));
    let cancel = ui::focus_ring(
        ui::button_bezel(format!("{part} cancel"), "Cancel"),
        palette,
    )
    .on_click(cx.listener(move |this, _, window, cx| cancel_act(this, Some(window), cx)));
    let foot = div()
        .flex_none()
        .flex()
        .flex_col()
        .gap_1p5()
        .px_3p5()
        .py_2p5()
        .border_t_1()
        .border_color(palette.line)
        .children(told.then(|| {
            // As many words as the yard sent: past half of the panel's
            // room they scroll, and what saves and what cancels stay in
            // view, as the weight line does.
            div()
                .id("told")
                .flex_none()
                .max_h(shell.hang.most.height * 0.5)
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1p5()
                .children(changes)
                .children(said)
        }))
        .children(weight)
        .child(
            div()
                .pt_0p5()
                .flex()
                .justify_end()
                .gap_2()
                .child(cancel)
                .child(save),
        );
    let selector = shell.selector;
    let id = SharedString::from(selector.clone());
    let title_selector = format!("{selector} title");
    let title = div()
        .debug_selector(move || title_selector.clone())
        .flex_none()
        .px_3p5()
        .pt_3()
        .truncate()
        .text_size(rems(TYPE_SECTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.text)
        .child(shell.title);
    let el = div()
        .debug_selector(move || selector.clone())
        .occlude()
        .w(px(shell.wide))
        .flex()
        .flex_col()
        .text_color(palette.faint)
        .on_mouse_down_out(
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                // Two quick presses on a row open its panel: a third is the end
                // of that run and no press outside.
                if event.click_count > 2 {
                    return;
                }
                // A press outside the panel shuts its open list first, which
                // the list's own press outside does (look.md: innermost first),
                // and the panel stays. The list floats past the panel's edge,
                // so a press on it is outside the panel too. The panel is drawn
                // before the kit's list, so it hears the press first, while the
                // list still stands.
                if this.group_list_open(cx).is_none()
                    && this.route_list_open(cx).is_none()
                    && !this.run_list_open(cx)
                    && !this.over_panel()
                    && !this.press_leaves_page(event.position, window, cx)
                {
                    cancel_act(this, None, cx);
                }
            }),
        )
        .child(title)
        .child(
            lines
                .id("lines")
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2p5()
                .px_3p5()
                .pt_2p5()
                .pb_3(),
        )
        .child(foot);
    popped(el, id, shell.hang, palette, cx)
}

/// Where each control an Edit panel floats from stood when last drawn, in
/// the window, by the panel's selector: the kit's anchored layer places a
/// panel by its control's bounds, as the kit's Select places its list by
/// its field's. And how large the window was then, which bounds the panel.
#[derive(Clone, Default)]
pub(crate) struct PanelSpots {
    at: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    room: Rc<Cell<Size<Pixels>>>,
    /// How far down a Mac's traffic lights keep the window's top, nothing
    /// where it has none.
    lights: Rc<Cell<Pixels>>,
}

/// How a popover hangs from its control: on which side of it, and the most
/// it may measure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hang {
    pub side: motion::Side,
    pub most: Size<Pixels>,
}

/// How far what floats stays from the window's edges, together 16 a side.
const FLOAT_MARGIN: f32 = 16.;

/// How a popover about `tall` pixels high hangs from the control at `at` in
/// a window of `room`: under it where that has room for it, else over it
/// where that has, else where there is more, as the kit's layer places it
/// ([`kit_hang`]).
fn hang_in(at: Bounds<Pixels>, room: Size<Pixels>, tall: f32) -> Hang {
    let edge = px(HANG_MARGIN);
    let (above, below) = (at.top() - edge, room.height - edge - at.bottom());
    let side = match () {
        _ if px(tall) <= below => motion::Side::Below,
        _ if px(tall) <= above || below < above => motion::Side::Above,
        _ => motion::Side::Below,
    };
    let most = room.map(|side| (side - px(2. * FLOAT_MARGIN)).max(px(0.)));
    Hang { side, most }
}

impl PanelSpots {
    /// The window measures `room`, told at the start of each frame.
    pub(crate) fn stand_in(&self, room: Size<Pixels>) {
        self.room.set(room);
    }

    /// Whether traffic lights stand over the window's top, told at the start
    /// of each frame: they are drawn over all that floats, so what hangs
    /// from a control keeps under them.
    pub(crate) fn under_lights(&self, there: bool) {
        self.lights.set(match there {
            true => px(crate::titlebar::LIGHTS + HANG_MARGIN),
            false => px(0.),
        });
    }

    /// What the window measured at the start of this frame.
    pub(crate) fn window(&self) -> Size<Pixels> {
        self.room.get()
    }

    /// Whether the control for `selector` has stood drawn, so its floating
    /// panel draws in the current frame.
    pub(crate) fn drawn(&self, selector: &str) -> bool {
        self.at.borrow().contains_key(selector)
    }

    /// Where the control for `selector` stood when last drawn, if it has.
    pub(crate) fn spot(&self, selector: &str) -> Option<Bounds<Pixels>> {
        self.at.borrow().get(selector).copied()
    }

    /// How the panel for `selector`, about `tall` pixels high, hangs from
    /// its control. The panel is not drawn before the control has been
    /// ([`kit_hang`]), so what is said of one that has not is never seen.
    pub(crate) fn hang(&self, selector: &str, tall: f32) -> Hang {
        let (at, room) = (self.spot(selector).unwrap_or_default(), self.room.get());
        // The kit's layer has the lights' foot for the window's top edge.
        let edge = px(HANG_MARGIN);
        let lights = self.lights.get().max(edge) - edge;
        let up = gpui::point(px(0.), lights);
        let under = gpui::size(room.width, room.height - lights);
        let Hang { side, .. } = hang_in(at - up, under, tall);
        let mut most = hang_in(at, room, tall).most;
        most.height = most.height.min((under.height - 2. * edge).max(px(0.)));
        Hang { side, most }
    }

    /// The same for one that stands beside its control
    /// ([`kit_hang_beside`]), which has the window's whole height.
    pub(crate) fn hang_beside(&self, selector: &str, tall: f32) -> Hang {
        let at = self.spot(selector).unwrap_or_default();
        hang_in(at, self.room.get(), tall)
    }
}

/// The Edit panel `panel` (under `selector`) floating from the control
/// `control` stands in, by the kit's anchored layer: under it, its right
/// edge at the control's, flipped over it where the window has no room
/// below, and held inside the window. Where the control is is kept in
/// `spots` at each frame; the panel stands from the frame after the control
/// is first drawn, and a control that moves while its panel stands draws
/// once more, so that the panel follows it. Nothing of the page moves for
/// it.
pub(crate) fn kit_hang(
    control: Div,
    selector: String,
    spots: &PanelSpots,
    panel: Option<Div>,
) -> Div {
    kit_hang_aligned(control, selector, spots, panel, Align::End)
}

pub(crate) fn kit_hang_aligned(
    control: Div,
    selector: String,
    spots: &PanelSpots,
    panel: Option<Div>,
    align: Align,
) -> Div {
    kit_hang_placed(control, selector, spots, panel, Placement::Bottom, align)
}

/// [`kit_hang`] for a control at the window's left edge: the panel stands at
/// its right, their feet level, so that it grows upward from there.
pub(crate) fn kit_hang_beside(
    control: Div,
    selector: String,
    spots: &PanelSpots,
    panel: Option<Div>,
) -> Div {
    kit_hang_placed(
        control,
        selector,
        spots,
        panel,
        Placement::Right,
        Align::End,
    )
}

fn kit_hang_placed(
    control: Div,
    selector: String,
    spots: &PanelSpots,
    panel: Option<Div>,
    placement: Placement,
    align: Align,
) -> Div {
    let at = spots.spot(&selector);
    let wanted = panel.is_some();
    // One that grows upward from the window's side does so to its top.
    let top = match placement {
        Placement::Right => px(0.),
        _ => spots.lights.get(),
    };
    let mut within = Bounds::new(gpui::point(px(0.), top), spots.window());
    within.size.height -= top;
    let spots = spots.clone();
    control
        .child(
            canvas(
                move |bounds, window, _| {
                    let room = window.viewport_size();
                    let resized = spots.room.replace(room) != room;
                    let moved =
                        spots.at.borrow_mut().insert(selector.clone(), bounds) != Some(bounds);
                    if (moved || resized) && wanted {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| (),
            )
            .absolute()
            .inset_0(),
        )
        .when_some(panel.zip(at), |el, (panel, at)| {
            el.child(deferred(
                Positioner::side(at)
                    .placement(placement)
                    .align(align)
                    .offset(px(HANG))
                    .margin(px(HANG_MARGIN))
                    .boundary(within)
                    .occlude()
                    .child(panel),
            ))
        })
}

/// The menu `menu` at the pointer, `point` in the window, by the kit's
/// anchored layer, which [`kit_hang`] hangs one from its control by. The
/// layer takes the point for a control of no size and stands the menu at its
/// right, their tops level: the menu's top left corner is at the point.
/// Where the window has no room for it there the layer stands it at the
/// point's left, and near the window's foot it moves up as far as it must,
/// so that the menu is whole inside the window, 8 pixels from its edges, and
/// the point is on the menu's edge and never over one of its items. The
/// window under it keeps its place while the menu stands: the wheel scrolls
/// nothing, so that the menu stays by the row it was opened on.
pub(crate) fn kit_hang_at(
    point: Point<Pixels>,
    menu: AnyElement,
    window: &Window,
) -> impl IntoElement {
    let room = window.viewport_size();
    // A pointer stands between pixels too, and the layer draws the menu on
    // whole ones: from one, what it covers is what it draws.
    let point = point.map(|edge| edge.floor());
    deferred(
        div()
            .absolute()
            .top_0()
            .left_0()
            .w(room.width)
            .h(room.height)
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                Positioner::side(Bounds::new(point, Size::default()))
                    .placement(Placement::Right)
                    .align(Align::Start)
                    .margin(px(8.))
                    .occlude()
                    .child(menu),
            ),
    )
}

/// `row` opening its own ⋯ menu, the one `key` names, at the pointer by a
/// right press on it. A control that stands in the row keeps such a press
/// for itself by [`own_press`].
pub(crate) fn menu_on_right_press<E: InteractiveElement>(
    row: E,
    key: String,
    cx: &mut Context<Footplate>,
) -> E {
    row.on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
            this.open_menu_at(key.clone(), event.position, window, cx)
        }),
    )
}

/// `control` in a row that opens its menu by a right press
/// ([`menu_on_right_press`]): a right press on the control is not the
/// row's. It does what it did, nothing: a kit control has seen to the keys
/// by then, and the press ends here.
pub(crate) fn own_press<E: InteractiveElement>(control: E) -> E {
    control.on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
}

impl Footplate {
    /// A group's Edit panel, floating under its band from its ⋯ (look.md's
    /// float): its Model, Login and Effort each the kit's Select (the Effort
    /// the kit's field for a kind whose levels are not known), how many run at once a stepper of the kit's buttons,
    /// and its prompt's path, read only; at its foot each setting changed as
    /// it was → as it is, the weight line where the change is weighty, what
    /// the last save that did not go says, and Cancel and Save, which stands
    /// disabled while nothing changed. A press outside it shuts it with
    /// nothing saved. None until its kit controls are made, at the start of
    /// the frame (`sync_group_fields`).
    fn edit_panel(
        &self,
        draft: &GroupDraft,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> Option<Div> {
        let fields = self.agents_fields.as_ref()?;
        let mono = select::mono(cx);
        let name = draft.group.clone();
        let now = self.draft_now(cx).unwrap_or_else(|| draft.now.clone());
        let edit = group_edit(&draft.read, &now);
        // A Select of the kit's, under footplate's selector, which a test
        // presses at its centre: its list floats from the kit's own layer.
        let picker = |pick: Pick| {
            let selector = pick.field();
            div()
                .debug_selector(move || selector.to_string())
                .child(kit_select(fields.picker(pick)))
        };
        // The levels of the group's kind in a Select; where the kind takes
        // none and the group names none, a quiet line; and a field to type
        // in for a kind whose levels are not known here.
        let effort = match self.edit_effort_levels() {
            None => div()
                .debug_selector(|| "agents edit effort".to_string())
                .child(kit_input(&fields.effort)),
            Some([]) if now.effort.trim().is_empty() => div()
                .debug_selector(|| "agents edit effort none".to_string())
                .text_color(palette.faint)
                .child(NO_EFFORT),
            Some(_) => picker(Pick::Effort),
        };
        let step = |selector: &'static str, glyph: &'static str| {
            ui::focus_ring(ui::in_row(ui::button_bezel(selector, glyph)), palette)
        };
        let limit = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                step("agents edit limit less", "\u{2212}")
                    .disabled(now.limit <= 1)
                    .on_click(cx.listener(|this, _, _, cx| this.step_limit(-1, cx))),
            )
            .child(
                div()
                    .debug_selector(|| "agents edit limit".to_string())
                    .min_w(px(20.))
                    .flex()
                    .justify_center()
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.text)
                    .when_some(mono.clone(), |el, mono| el.font_family(mono))
                    .child(now.limit.to_string()),
            )
            .child(
                step("agents edit limit more", "+")
                    .on_click(cx.listener(|this, _, _, cx| this.step_limit(1, cx))),
            );
        // The prompt's file by its name, the path whole under the pointer; its
        // text is edited in the page, with the yardmaster beside it.
        let whole = draft.prompt.clone();
        let named = !draft.prompt.is_empty();
        let prompt = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("agents edit prompt")
                    .debug_selector(|| "agents edit prompt".to_string())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_CODE))
                    .text_color(match named {
                        true => palette.text,
                        false => palette.faint,
                    })
                    .when_some(mono.clone().filter(|_| named), |el, mono| {
                        el.font_family(mono)
                    })
                    .child(prompt_words(&draft.prompt))
                    .when(named, |el| {
                        el.tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
                    }),
            )
            .when(named, |el| {
                let name = name.clone();
                el.child(
                    ui::focus_ring(
                        ui::in_row(ui::button_plain(
                            "agents edit prompt text",
                            "Edit Prompt\u{2026}",
                        )),
                        palette,
                    )
                    // Its words end where the fields over it do.
                    .mr(px(-8.))
                    .disabled(draft.sending)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_panel_prompt(&name, window, cx);
                    })),
                )
            });
        let lines = div()
            .child(edit_line("Model", picker(Pick::Model), palette))
            .child(edit_line("Effort", effort, palette))
            .child(edit_line("# Agents", limit, palette))
            .child(edit_line("Login", picker(Pick::Login), palette))
            .child(edit_line("Prompt", prompt, palette));
        Some(form(edit_shell(
            EditShell {
                hang: self
                    .panel_spots
                    .hang(&format!("agents group {name} edit"), EDIT_TALL),
                selector: format!("agents group {name} edit"),
                title: format!("Edit {name}"),
                part: "agents edit",
                act: "Save",
                wide: EDIT_WIDE,
                changes: edit_rows(&draft.read, &now),
                weight: (edit.as_ref().is_some_and(|edit| edit.weighed)).then_some(WEIGHT_LINE),
                said: draft.said.clone(),
                can_save: edit.is_some() && !draft.sending,
                sending: draft.sending,
                save: |this, cx| this.save_group_edit(cx),
                cancel: |this, window, cx| this.shut_group_edit(window, cx),
            },
            lines,
            palette,
            cx,
        )))
    }
}

/// `el` as a form: Tab and Shift+Tab go round its own controls while one of
/// them has the keys, and Return and space are that control's.
pub(crate) fn form(el: Div) -> Div {
    el.key_context(FORM_CONTEXT)
        .on_action(|_: &FocusNext, window, cx| step_form(true, window, cx))
        .on_action(|_: &FocusPrevious, window, cx| step_form(false, window, cx))
}

/// The keys go to the next control of the form that stands, or the one
/// before, round its ends. The window's own order has the controls outside
/// the form too, which are passed over.
pub(crate) fn step_form(ahead: bool, window: &mut Window, cx: &mut App) {
    // No window has as many controls as this: a form without one, or one not
    // drawn yet, ends the search, and the keys are where they were.
    let was = window.focused(cx);
    for _ in 0..500 {
        match ahead {
            true => window.focus_next(cx),
            false => window.focus_prev(cx),
        }
        let inside = window.context_stack();
        if inside.iter().any(|at| at.contains(FORM_CONTEXT)) {
            return;
        }
    }
    if let Some(was) = was {
        window.focus(&was, cx);
    }
}

/// A band's ⋯ control: the kit's small ghost icon Button with the ellipsis
/// glyph, selected while its menu or its band's panel/popover stands open
/// under it. A right press on it is not its row's ([`own_press`]).
pub(crate) fn dots_control(
    selector: String,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let marker = selector.clone();
    own_press(div())
        .relative()
        .flex_none()
        .child(
            Button::new(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .ghost()
                .small()
                .icon(IconName::Ellipsis)
                .selected(selected)
                .on_click(on_click),
        )
        // Where it stands open, a zero-size marker a test finds it by
        // (`<selector> open`), out of the flow.
        .when(selected, |el| {
            el.child(
                div()
                    .absolute()
                    .size_0()
                    .debug_selector(move || format!("{marker} open")),
            )
        })
}

/// The action a [`MenuEntry`] runs when picked.
pub(crate) type MenuAct =
    Box<dyn Fn(&mut Footplate, &mut Window, &mut Context<Footplate>) + 'static>;

/// One entry of a kit `PopupMenu`: its debug selector, visible label,
/// whether a separator stands over it, whether it is destructive (red),
/// whether it is disabled, and what a press does on `Footplate`.
pub(crate) struct MenuEntry {
    pub selector: String,
    pub label: String,
    pub separated: bool,
    pub danger: bool,
    pub disabled: bool,
    pub act: MenuAct,
    pub more: MenuMore,
}

/// What few menus' entries have besides: the check of the one that stands,
/// a quiet note at the right, and the entries of the list it opens to the
/// side, where it is one that does and has no act of its own. The kit draws
/// such a row itself, from its label alone.
#[derive(Default)]
pub(crate) struct MenuMore {
    pub checked: bool,
    pub note: Option<String>,
    pub under: Vec<MenuEntry>,
}

/// How wide a menu grows with its entries, in pixels: a longer one is cut.
const MENU_WIDE: f32 = 440.;

/// The same for a menu with lists to its side, and for those lists: the two
/// stand beside each other at the window's floor.
const MENU_BESIDE: f32 = 270.;

/// How many entries of a menu stand before it scrolls.
const MENU_LONG: usize = 12;

/// What a [`MenuEntry`] shows, by which an open menu is known to be the one
/// its entries still make.
type MenuSign = (String, bool, bool, bool, bool, Option<String>);

fn menu_signs(entries: &[MenuEntry], signs: &mut Vec<MenuSign>) {
    for entry in entries {
        signs.push((
            format!("{}\n{}", entry.selector, entry.label),
            entry.separated,
            entry.danger,
            entry.disabled,
            entry.more.checked,
            entry.more.note.clone(),
        ));
        menu_signs(&entry.more.under, signs);
    }
}

/// The kit `PopupMenu` entity currently built for `Footplate::providers_menu`.
pub(crate) struct OpenMenu {
    pub key: String,
    signature: Vec<MenuSign>,
    pub menu: Entity<PopupMenu>,
    /// What has the keys once it shuts: the window for one that hangs from
    /// its ⋯, and for one at the pointer what had them at the press.
    back: FocusHandle,
    focused: bool,
    _sub: Subscription,
}

/// Builds a kit `PopupMenuItem` from a [`MenuEntry`]. `PopupMenuItem::new`
/// cannot carry a debug selector, so every item uses `PopupMenuItem::element`
/// with `.accessibility_label(label)`; `PopupMenuItem::danger()` is a no-op
/// on `ElementItem`, so destructive items set the error red on the text when
/// enabled.
fn popup_item(entry: MenuEntry, view: WeakEntity<Footplate>) -> PopupMenuItem {
    let MenuEntry {
        selector,
        label,
        danger,
        disabled,
        act,
        more,
        ..
    } = entry;
    let shown = label.clone();
    PopupMenuItem::element(move |window, cx| {
        let selector = selector.clone();
        let palette = Palette::now(window, cx);
        div()
            .debug_selector(move || selector.clone())
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .when(danger && !disabled, |el| el.text_color(palette.warn))
            .child(shown.clone())
            .when_some(more.note.clone(), |el, note| {
                el.flex().justify_between().gap_3().child(
                    div()
                        .flex_none()
                        .text_color(cx.theme().muted_foreground)
                        .child(note),
                )
            })
    })
    .accessibility_label(label)
    .checked(more.checked)
    .disabled(disabled)
    .on_click(move |_, window, cx| {
        let _ = view.update(cx, |this, cx| act(this, window, cx));
    })
}

/// Wraps a kit `PopupMenu` for [`kit_hang`] and [`kit_hang_at`]: carries the
/// menu's debug selector (`<selector> list`, or `menu at <key>`), shuts it on
/// a press outside it and stops that press from reaching the controls
/// underneath, once the menu's own `on_mouse_down_out` dismisses it. A right
/// press goes on, so that one on another row opens that row's menu, as a
/// picture's does.
pub(crate) fn menu_frame(
    selector: String,
    menu: Entity<PopupMenu>,
    cx: &mut Context<Footplate>,
) -> Div {
    div()
        .debug_selector(move || selector.clone())
        .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
            this.providers_menu = None;
            if event.button != MouseButton::Right {
                cx.stop_propagation();
            }
            cx.notify();
        }))
        .child(menu)
}

/// [`menu_frame`] for a menu over a page that stays live around it (a yard
/// card's in the settings): a press outside it shuts it and goes on to what
/// it lands on, as the card's hand-drawn menu let it, save a press on the
/// control that opened it (`opener`, where it stood), which only shuts it,
/// so that a second press on the ⋯ shuts the menu rather than opening it
/// again.
pub(crate) fn menu_frame_through(
    selector: String,
    menu: Entity<PopupMenu>,
    opener: Option<Bounds<Pixels>>,
    cx: &mut Context<Footplate>,
) -> Div {
    div()
        .debug_selector(move || selector.clone())
        .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            this.providers_menu = None;
            if opener.is_some_and(|at| at.contains(&event.position)) {
                cx.stop_propagation();
            }
            cx.notify();
        }))
        .child(menu)
}

/// Builds a kit `PopupMenu` from `entries`, returning focus to `return_focus`
/// on dismiss.
fn build_popup_menu(
    entries: Vec<MenuEntry>,
    return_focus: FocusHandle,
    view: WeakEntity<Footplate>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<PopupMenu> {
    let wide = match entries.iter().any(|entry| !entry.more.under.is_empty()) {
        true => MENU_BESIDE,
        false => MENU_WIDE,
    };
    popup_menu(entries, wide, return_focus, view, window, cx)
}

/// [`build_popup_menu`], no wider than `wide`, as its lists to the side are.
fn popup_menu(
    entries: Vec<MenuEntry>,
    wide: f32,
    return_focus: FocusHandle,
    view: WeakEntity<Footplate>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<PopupMenu> {
    PopupMenu::build(window, cx, move |mut menu, window, cx| {
        menu = menu
            .action_context(return_focus.clone())
            .check_side(Side::Right)
            .max_w(px(wide))
            .scrollable(entries.len() > MENU_LONG);
        for mut entry in entries {
            if entry.separated {
                menu = menu.separator();
            }
            let under = std::mem::take(&mut entry.more.under);
            menu = menu.item(match under.is_empty() {
                true => popup_item(entry, view.clone()),
                // The kit makes this menu the list's parent as it draws it.
                false => PopupMenuItem::submenu(
                    entry.label,
                    popup_menu(under, wide, return_focus.clone(), view.clone(), window, cx),
                ),
            });
        }
        menu
    })
}

/// A band's switch (look.md: a switch for two states, which acts at once):
/// the kit's small `Switch` with its tooltip and optional pull handler. The
/// outer div carries `<selector>` and its child `<selector> on|off`, since the
/// kit `Switch` takes no `debug_selector` of its own.
pub(crate) fn switch_control(
    selector: String,
    on: bool,
    tip: String,
    on_click: Option<impl Fn(&bool, &mut Window, &mut App) + 'static>,
) -> impl IntoElement {
    let state = format!("{selector} {}", if on { "on" } else { "off" });
    let id = SharedString::from(selector.clone());
    let switch = Switch::new(id)
        .checked(on)
        .small()
        .tab_stop(false)
        .when_some(on_click, |el, click| el.on_click(click));
    div()
        .id(SharedString::from(format!("{selector} tip")))
        .flex_none()
        .debug_selector(move || selector.clone())
        .tooltip(tip_words(tip).build())
        .child(div().debug_selector(move || state.clone()).child(switch))
}

/// The key a group's ⋯ menu is kept open by, among the Agents view's
/// menus.
pub(crate) fn menu_key(group: &str) -> String {
    format!("group {group}")
}

/// The point a menu stands at in this frame: `kept`, the one a right press
/// left, while the menu it was left for is the open one, `open` by its key.
/// None where no menu is open, and where another took its place since the
/// last frame, whose menu `built` was: that one hangs from its own ⋯.
fn point_kept(
    kept: Option<Point<Pixels>>,
    open: Option<&str>,
    built: Option<&str>,
) -> Option<Point<Pixels>> {
    let open = open?;
    kept.filter(|_| built.is_none_or(|built| built == open))
}

impl Footplate {
    /// A right press on the row whose ⋯ menu `key` names, `at` in the
    /// window: that menu, the same entries, stands at the pointer in place
    /// of whatever menu stood. The press is spent on it, so that no row
    /// round this one opens its own and the window does not take the keys.
    /// Where the row has no menu nothing opens, and the press goes on.
    pub(crate) fn open_menu_at(
        &mut self,
        key: String,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.next_act();
        self.drop_menu(window, cx);
        self.menu_select_first = false;
        self.providers_menu = Some(key.clone());
        self.menu_point = Some(at);
        if self.open_menu_spec(&key).is_some() {
            window.prevent_default();
            cx.stop_propagation();
        } else {
            self.providers_menu = None;
            self.menu_point = None;
        }
        cx.notify();
    }

    /// Whether the menu `key` names stands open at the pointer: its row
    /// says so by its edge, since its ⋯ holds no menu then.
    pub(crate) fn menu_at_pointer(&self, key: &str) -> bool {
        self.menu_point.is_some() && self.providers_menu.as_deref() == Some(key)
    }

    /// Whether the menu `key` names stands open under its ⋯, which stands
    /// pressed for it.
    pub(crate) fn menu_at_dots(&self, key: &str) -> bool {
        self.menu_point.is_none() && self.providers_menu.as_deref() == Some(key)
    }

    /// The menu that stands at the pointer, where one does: the window's
    /// one layer for it, over whatever shows, so that a row draws none.
    pub(crate) fn menu_at_layer(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let at = self.menu_point?;
        let open = self.open_menu.as_ref()?;
        let menu = menu_frame(format!("menu at {}", open.key), open.menu.clone(), cx);
        Some(kit_hang_at(at, menu.into_any_element(), window).into_any_element())
    }

    /// The open kit `PopupMenu` for `key` to hang from its ⋯, if
    /// `sync_menus` has built it; none while it stands at the pointer, where
    /// the window's own layer draws it.
    pub(crate) fn open_menu_for(&self, key: &str) -> Option<Entity<PopupMenu>> {
        self.open_menu
            .as_ref()
            .filter(|open| open.key == key && self.menu_point.is_none())
            .map(|open| open.menu.clone())
    }

    /// The kit `PopupMenu` built last goes, and the keys it holds, or gave
    /// back as it shut, go to what had them before it. Where that is drawn
    /// no more, a field of a panel the same press shut, the window has them.
    pub(crate) fn drop_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(old) = self.open_menu.take() else {
            return;
        };
        let held = old.menu.focus_handle(cx).contains_focused(window, cx);
        if held || old.back.is_focused(window) {
            let back = match self.focus.contains(&old.back, window) {
                true => old.back,
                false => self.focus.clone(),
            };
            window.focus(&back, cx);
        }
    }

    /// The entries and `panel_spots` key of the ⋯ menu currently named by
    /// `providers_menu`, if that menu stands on the visible view.
    fn open_menu_spec(&self, key: &str) -> Option<(String, Vec<MenuEntry>)> {
        if let Some(spec) = self.run_menu_spec(key) {
            return Some(spec);
        }
        // A picture's and a letter's stand at the pointer alone, whatever
        // view shows them.
        if let Some(menu) = self.picture_menu.as_ref()
            && menu.key() == key
        {
            return Some((key.to_string(), super::bead::picture_menu_entries(menu)));
        }
        if let Some(seq) = key.strip_prefix("letter ") {
            let entries = self.letter_menu_entries(seq.parse().ok()?)?;
            return Some((key.to_string(), entries));
        }
        if self.agents_shown() {
            match self.yard_entry() {
                YardEntry::Groups => {
                    let name = key.strip_prefix("group ")?;
                    // A group the yard dropped has no band to have a menu.
                    if !self.agent_group_names().iter().any(|held| held == name) {
                        return None;
                    }
                    let group = name.to_string();
                    // A group that names no prompt has none to edit.
                    let no_prompt = !(self.model.as_ref())
                        .and_then(|model| model.groups())
                        .and_then(|groups| groups.iter().find(|group| group.name == name))
                        .is_some_and(|group| !group.config.prompt.trim().is_empty());
                    let entries = menu_items()
                        .into_iter()
                        .map(|(word, label, _)| {
                            let group = group.clone();
                            MenuEntry {
                                selector: format!("agents group {name} menu {word}"),
                                label: label.to_string(),
                                separated: false,
                                danger: false,
                                disabled: word == "prompt" && no_prompt,
                                act: Box::new(move |this, _, cx| match word {
                                    "edit" => this.edit_group(&group, cx),
                                    "prompt" => this.edit_group_prompt(&group, cx),
                                    _ => this.copy_group_command(&group, cx),
                                }),
                                more: MenuMore::default(),
                            }
                        })
                        .collect();
                    return Some((format!("agents group {name} edit"), entries));
                }
                YardEntry::Routing => {
                    if let Some(stage) = key.strip_prefix("stage ") {
                        let entries = self.stage_menu(stage)?;
                        return Some((format!("routing stage {stage} edit"), entries));
                    }
                    let id = key.strip_prefix("route ")?;
                    self.shown_route(id)?;
                    let route_id = id.to_string();
                    let entries = route_menu_items()
                        .into_iter()
                        .map(|(word, label, _, separated)| {
                            let route_id = route_id.clone();
                            MenuEntry {
                                selector: format!("agents route {id} menu {word}"),
                                label: label.to_string(),
                                separated,
                                danger: word == "delete",
                                disabled: false,
                                act: Box::new(move |this, window, cx| match word {
                                    "group" => {
                                        let group =
                                            this.shown_route(&route_id).map(|(route, _)| {
                                                let agents = this.agent_group_names();
                                                route_group(&route, &agents).to_string()
                                            });
                                        if let Some(group) = group {
                                            this.show_group(&group, cx);
                                        }
                                    }
                                    "edit" => this.edit_route(&route_id, window, cx),
                                    "delete" => this.confirm_delete_route(&route_id, cx),
                                    _ => this.copy_route_command(cx),
                                }),
                                more: MenuMore::default(),
                            }
                        })
                        .collect();
                    return Some((format!("agents route {id} edit"), entries));
                }
                YardEntry::Providers => {
                    let model = self.model.as_ref()?;
                    let out = model.provider_step_out().is_some();
                    let acts = self
                        .provider_band_acts()
                        .into_iter()
                        .find(|band| band.key == key)?;
                    let entries = provider_menu_entries(&acts, out, &model.step_cards());
                    return Some((format!("providers menu {key}"), entries));
                }
                YardEntry::Depots => {
                    let name = key.strip_prefix("depot ")?;
                    return Some((format!("depot {name} edit"), self.depot_menu(name)?));
                }
                YardEntry::AgentsYou
                | YardEntry::Teammates
                | YardEntry::Grants
                | YardEntry::PairPhone
                | YardEntry::Connection
                | YardEntry::Telemetry
                | YardEntry::StartAtLogin => {}
            }
        }
        // A line's hangs from the ⋯ of its flow's head or of its card on the
        // depot's page.
        if let Some(entries) = self.line_menu(key).filter(|_| !self.sheet_open()) {
            return Some((key.to_string(), entries));
        }
        // A yard card's ⋯ menu, while the settings stand on their yards.
        if self.settings_open
            && self.settings.section == Section::Yards
            && let Some(name) = key.strip_prefix("yard ")
        {
            let listed = self.settings.yard(name)?;
            return Some((
                format!("yard menu {name}"),
                super::yards::yard_card_entries(listed, self.pair_label(listed)),
            ));
        }
        if let Some(entries) = self.triage_menu(key) {
            return Some((key.to_string(), entries));
        }
        if let Some(card) = self.decide_menu_card() {
            // It hangs from the ⋯ on the open card's quiet line, or stands at
            // the pointer over a row, which has none.
            return Some((
                super::asks::CARD_MENU.to_string(),
                super::decide::decide_menu_entries(&card),
            ));
        }
        None
    }

    /// At the start of each frame: keeps the kit `PopupMenu` entities for
    /// `providers_menu` in sync with footplate's open
    /// state, focusing each when it opens and restoring focus when dropped.
    /// A ⋯ menu a right press opened stands at its point while it is the
    /// open one ([`point_kept`]), and else hangs from its ⋯.
    pub(crate) fn sync_menus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A picture's menu always stands where the pointer was, also where
        // the press moved it from another's; shut, or with another menu in
        // its place, it is gone.
        self.menu_point = match self.picture_menu.as_ref() {
            Some(menu) if self.providers_menu.as_ref() == Some(&menu.key()) => Some(menu.at),
            _ => {
                self.picture_menu = None;
                point_kept(
                    self.menu_point,
                    self.providers_menu.as_deref(),
                    self.open_menu.as_ref().map(|open| open.key.as_str()),
                )
            }
        };
        let spec = self.providers_menu.clone().and_then(|key| {
            self.open_menu_spec(&key)
                .map(|(spot, entries)| (key, spot, entries))
        });
        match spec {
            None => {
                self.menu_select_first = false;
                // One at the pointer whose row is gone is shut for good: it
                // does not come back under the ⋯ of a row that comes back.
                if self.menu_point.take().is_some() {
                    self.providers_menu = None;
                }
                self.drop_menu(window, cx);
            }
            Some((key, spot, entries)) => {
                let mut signature = Vec::new();
                menu_signs(&entries, &mut signature);
                let same = self
                    .open_menu
                    .as_ref()
                    .is_some_and(|open| open.key == key && open.signature == signature);
                if !same {
                    let view = cx.entity().downgrade();
                    // At the pointer the keys go back to what had them, which
                    // a menu built again in its place (its entries changed)
                    // knows from the one before it.
                    let back = self
                        .menu_point
                        .and_then(|_| match self.open_menu.as_ref() {
                            Some(open) => Some(open.back.clone()),
                            None => window.focused(cx),
                        })
                        // The menu beside the line gives them back to it.
                        .unwrap_or_else(|| match self.run_menu_open() {
                            true => self.line.focus_handle(cx),
                            false => self.focus.clone(),
                        });
                    let menu = build_popup_menu(entries, back.clone(), view, window, cx);
                    let entity_key = key.clone();
                    let sub = cx.subscribe_in(
                        &menu,
                        window,
                        move |this, _, _: &DismissEvent, window, cx| {
                            if this.providers_menu.as_deref() == Some(entity_key.as_str()) {
                                this.providers_menu = None;
                                this.menu_point = None;
                                this.menu_select_first = false;
                                this.drop_menu(window, cx);
                                cx.notify();
                            }
                        },
                    );
                    self.open_menu = Some(OpenMenu {
                        key,
                        signature,
                        menu,
                        back,
                        focused: false,
                        _sub: sub,
                    });
                }
                if (self.menu_point.is_some() || self.panel_spots.drawn(&spot))
                    && let Some(open) = self.open_menu.as_mut()
                {
                    if !open.focused {
                        open.focused = true;
                        open.menu.read(cx).focus_handle(cx).focus(window, cx);
                    }
                    if self.menu_select_first {
                        self.menu_select_first = false;
                        let menu = open.menu.clone();
                        cx.defer_in(window, move |_, window, cx| {
                            let focus = menu.read(cx).focus_handle(cx);
                            focus.focus(window, cx);
                            focus.dispatch_action(&SelectDown, window, cx);
                        });
                    }
                }
            }
        }
    }

    /// At the start of each frame: keeps the kit's modal `Dialog` in sync with
    /// footplate's own `about`, `feedback` and `search` state.
    pub(crate) fn sync_dialogs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A dialog is drawn over the cheatsheet, which none is opened under
        // (`toggle_keys`): one that comes over it takes its place, and has
        // the keys.
        if self.stands(&[
            Layer::About,
            Layer::Feedback,
            Layer::Adding,
            Layer::DepotForm,
            Layer::NewGroup,
            Layer::Assign,
            Layer::Triage,
            Layer::Search,
        ]) {
            self.show_keys = false;
        }
        // Bare test windows without the kit's Root have no dialog layer.
        if window.root::<gpui_kit::base::Root>().flatten().is_none() {
            self.sync_adding(window, cx);
            self.sync_depot_form(window, cx);
            self.sync_new_group(window, cx);
            self.sync_assign(window, cx);
            self.sync_triage_form(window, cx);
            return;
        }
        self.sync_search(window, cx);
        let want = self.about.is_some()
            || self.feedback.is_some()
            || in_dialog(self.adding.as_ref())
            || self.depots.form.is_some()
            || self.new_group.is_some()
            || self.assign.is_some()
            || self.triage.form.is_some()
            || self.search.is_some();
        let open = window.has_active_dialog(cx);
        if want && !open {
            let weak = cx.entity().downgrade();
            let focus_message = self
                .about
                .is_none()
                .then(|| {
                    self.feedback
                        .as_ref()
                        .filter(|form| !form.sent)
                        .map(|form| form.message.focus_handle(cx))
                })
                .flatten()
                .or_else(|| {
                    let search = self.search.as_ref()?;
                    Some(search.state.read(cx).focus_handle(cx))
                });
            let left = Rc::new(RefCell::new(None));
            self.dialog_left = Rc::downgrade(&left);
            window.open_dialog(cx, move |dialog, window, cx| {
                let Some(view) = weak.upgrade() else {
                    return dialog;
                };
                let palette = Palette::now(window, cx);
                // A dialog is a sheet: the kit has no slot for its ground,
                // its edge or its corners.
                let dialog = dialog
                    .bg(palette.raised)
                    .border_color(palette.line)
                    .rounded(px(RADIUS_CARD));
                let this = view.read(cx);
                // The kit builds a dialog on each frame of its closing too.
                // What was shut is drawn as it was, and fades where it stands:
                // the kit's own way out slides up.
                if let Some(left) = left.borrow().as_ref() {
                    let weak = weak.clone();
                    match left {
                        Left::About(about) => {
                            this.about_dialog(dialog, about, weak, palette, window)
                        }
                        Left::Feedback(form) => {
                            this.feedback_dialog(dialog, form, weak, palette, window, cx)
                        }
                        Left::Search(search) => {
                            this.search_dialog(dialog, search, weak, palette, window, cx)
                        }
                    }
                    .entrance(DialogEntrance::Fade)
                } else if let Some(about) = this.about.as_ref() {
                    this.about_dialog(dialog, about, weak.clone(), palette, window)
                } else if let Some(form) = this.feedback.as_ref() {
                    this.feedback_dialog(dialog, form, weak.clone(), palette, window, cx)
                } else if let Some(search) = this.search.as_ref() {
                    this.search_dialog(dialog, search, weak.clone(), palette, window, cx)
                } else if in_dialog(this.adding.as_ref()) {
                    this.yard_dialog(dialog, weak.clone(), palette, window)
                } else if let Some(form) = this.depots.form.as_ref() {
                    this.depot_dialog(dialog, form, weak.clone(), palette, window)
                } else if this.new_group.is_some() {
                    view.update(cx, |this, cx| {
                        this.new_group_dialog(dialog, weak.clone(), palette, window, cx)
                    })
                } else if let Some(form) = this.assign.as_ref() {
                    this.assign_dialog(dialog, form, weak.clone(), palette, window, cx)
                } else if let Some(form) = this.triage.form.as_ref() {
                    this.triage_dialog(dialog, form, weak.clone(), palette, window, cx)
                } else {
                    dialog
                }
            });
            // A yard's fields have the keys back from the dialog, which takes
            // them as it opens.
            match focus_message {
                Some(focus) => window.focus(&focus, cx),
                None if self.about.is_none() => window.blur(cx),
                None => {}
            }
        } else if !want && open {
            window.close_dialog(cx);
            if window.focused(cx).is_none() {
                window.focus(&self.focus, cx);
            }
        } else if want
            && let Some(left) = self.dialog_left.upgrade()
            && left.take().is_some()
        {
            // Something opened before the frame that closes the dialog of what
            // was shut: the dialog stands on, with the new one in it.
            cx.notify();
        }
        self.sync_feedback(window, cx);
        self.sync_adding(window, cx);
        self.sync_depot_form(window, cx);
        self.sync_new_group(window, cx);
        self.sync_assign(window, cx);
        self.sync_triage_form(window, cx);
    }

    /// What a dialog held is shut, and is that dialog's to fade with. Not
    /// where another dialog still stands: the About card shut over the
    /// Feedback form leaves the dialog to the form. Where no dialog stands it
    /// goes at once.
    pub(super) fn leave_dialog(&self, left: Left) {
        let stands = self.about.is_some() || self.form_over();
        if !stands && let Some(slot) = self.dialog_left.upgrade() {
            slot.replace(Some(left));
        }
    }
}

/// The popover of a refused act at its band (look.md's failure at the
/// row): where the band went back to, `heading`, in red, the yard's words
/// under it, and the fix its harness needs where it needs a sign-in or an
/// install, which takes that step as the Providers band does (or opens the
/// card that stands for it). `selector` is what its selectors stand under
/// (`<selector> why`, `<selector> fix`).
pub(crate) fn why_panel(
    selector: String,
    heading: String,
    words: &str,
    fix: Option<(String, Next, String)>,
    hang: Hang,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let fix = fix.map(|(kind, next, label)| {
        let button = ui::button_bezel(format!("{selector} fix"), label);
        match next.card {
            Some((bead, ask)) => button.on_click(cx.listener(move |this, _, _, cx| {
                this.next_act();
                this.open_card(bead.clone(), ask, cx)
            })),
            None => {
                let step = next.step;
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.next_act();
                    this.change(cx, |m| m.provider_step(&kind, step));
                }))
            }
        }
    });
    let panel_selector = format!("{selector} why");
    let words_selector = format!("{selector} why words");
    let id = SharedString::from(panel_selector.clone());
    let el = div()
        .debug_selector(move || panel_selector.clone())
        .occlude()
        .w(px(WHY_WIDE))
        .px_3()
        .py_2p5()
        .flex()
        .flex_col()
        .items_start()
        .gap_1()
        .text_size(rems(TYPE_BODY))
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(rems(TYPE_LABEL))
                .text_color(palette.warn)
                .child(heading),
        )
        .child(
            div()
                .id("words")
                .debug_selector(move || words_selector.clone())
                .min_h_0()
                .max_w_full()
                .overflow_y_scroll()
                .text_color(palette.text)
                .child(words.to_string()),
        )
        .children(fix.map(|button| div().flex_none().pt_1().child(button)));
    popped(el, id, hang, palette, cx)
}

/// Where a stage's row under "Routing" starts its mark, in pixels inside the
/// row: its name stands clear of the entry's it is under.
pub(crate) const STAGE_INDENT: f32 = 24.;

/// What a route's number stands in, and its "Takes" column at the least and
/// at the most, in rems: the column is as wide as the stage's longest words
/// need between the two, so that the links stand in one place in every row of
/// the page.
const ROUTE_NUM: f32 = 1.25;
const TAKES_LEAST: f32 = 9.;
const TAKES_MOST: f32 = 16.;

/// The gap between two links of a route, either side of the `›`, and between
/// a link's mark and its group, in pixels.
const LINKS_GAP: f32 = 10.;
const LINK_MARK_GAP: f32 = 8.;

/// The "Takes" column of a stage whose longest words are `longest` chars, in
/// rems, between the least and the most.
pub(crate) fn takes_column(longest: usize) -> f32 {
    (longest as f32 * NAME_CHAR * TYPE_LABEL).clamp(TAKES_LEAST, TAKES_MOST)
}

/// The advance of one char of the code face at a rem, as a share of it; a
/// face that cannot say has the common share of a mono face.
pub(super) fn mono_share(mono: Option<&SharedString>, cx: &App) -> f32 {
    let system = cx.text_system();
    let face = gpui::font(mono.cloned().unwrap_or_else(|| ".SystemUIFont".into()));
    let rem = px(16.);
    system
        .em_advance(system.resolve_font(&face), rem)
        .map_or(0.6, |advance| f32::from(advance) / f32::from(rem))
}

/// How much sooner a crumb before the last gives way than the last.
const CRUMB_SHRINK: f32 = 1000.;

/// Where a page of Routing stands: `Routing › Yard-Wide › new`, the last of
/// `parts` the page itself, before which the others give way in a narrow
/// pane.
pub(crate) fn crumbs(parts: &[&str], palette: Palette) -> Div {
    let last = parts.len().saturating_sub(1);
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_TITLE))
        .children(parts.iter().enumerate().flat_map(|(at, part)| {
            let mark = (at > 0).then(|| {
                div()
                    .flex_none()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child("\u{203a}")
            });
            let selector = match at {
                0 => "agents title".to_string(),
                at if at == last => "agents head stage".to_string(),
                at => format!("agents head part {at}"),
            };
            let part = div()
                .debug_selector(move || selector.clone())
                .child(part.to_string())
                .map(|el| match at == last {
                    true => el.min_w_0().truncate().font_weight(FontWeight::SEMIBOLD),
                    false => el
                        .min_w_0()
                        .flex_shrink(CRUMB_SHRINK)
                        .truncate()
                        .text_color(palette.faint),
                });
            mark.into_iter().chain([part])
        }))
}

/// One link of a route: its mark, its group under `name` with the condition
/// it is taken under, and under it what the yard says it would do now and
/// what the group `is`. A link past the last one the yard judges stands quiet
/// and says nothing of now. Under the pointer, its condition and the yard's
/// why.
pub(crate) fn link_mark(
    selector: String,
    name: &str,
    rung: &Rung<'_>,
    is: Option<&str>,
    palette: Palette,
) -> Stateful<Div> {
    let state_selector = format!("{selector} state");
    let named = format!("{selector} name: {name}");
    let when_selector = format!("{selector} when: {}", rung.when);
    let tip = link_tip(rung.when, rung.why);
    let state = rung.state.words().map(|words| {
        let says = format!("{state_selector}: {words}");
        div()
            .debug_selector(move || state_selector.clone())
            // What it is goes on after a dot, which ends this one, so that no
            // line begins with it.
            .child(
                div()
                    .debug_selector(move || says.clone())
                    .child(match is.is_some() {
                        true => format!("{words} \u{b7}"),
                        false => words,
                    }),
            )
            .text_color(match rung.state {
                LinkState::UsedUp(_) => palette.warn,
                _ => palette.faint,
            })
    });
    let is = is.map(|is| {
        let says = format!("{selector} is: {is}");
        // Beside the state it goes on the line, alone it begins it.
        let words = match state.is_some() {
            true => is.to_string(),
            false => capital(is),
        };
        div()
            .debug_selector(move || says.clone())
            .text_color(palette.faint)
            .child(words)
    });
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(LINK_MARK_GAP))
        .children(rung.state.lamp().map(|state| lamp(state, palette)))
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        // A condition with no room beside the name goes under
                        // it, whole.
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .gap_x_2()
                        .line_height(rems(1.25))
                        .child(
                            div()
                                .debug_selector(move || named.clone())
                                .max_w_full()
                                .min_w_0()
                                .truncate()
                                .text_size(rems(TYPE_LABEL))
                                .text_color(match rung.state {
                                    LinkState::Quiet => palette.faint,
                                    _ => palette.text,
                                })
                                .child(name.to_string()),
                        )
                        .when(!rung.when.is_empty(), |el| {
                            el.child(
                                div()
                                    .debug_selector(move || when_selector.clone())
                                    .max_w_full()
                                    .min_w_0()
                                    .text_size(rems(TYPE_META))
                                    .line_height(rems(1.))
                                    .text_color(palette.faint)
                                    // It breaks where one comparison ends.
                                    .child(format!("while {}", rung.when.replace(',', ", "))),
                            )
                        }),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .gap_x_1()
                        .text_size(rems(TYPE_META))
                        .line_height(rems(1.))
                        .children(state)
                        .children(is),
                ),
        )
        .when_some(tip, |el, (condition, now)| {
            el.tooltip(move |window, cx| {
                let condition = condition.clone();
                let now = now.clone();
                Tooltip::element(move |_, cx| {
                    let mono = select::mono(cx);
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .when(!condition.is_empty(), |el| {
                            el.child(
                                div()
                                    .when_some(mono, |el, mono| el.font_family(mono))
                                    .child(condition.clone()),
                            )
                        })
                        .when(!now.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(now.clone()),
                            )
                        })
                })
                .build(window, cx)
            })
        })
}

/// How the rows of the Routing page stand in a pane.
#[derive(Clone, Copy)]
pub(crate) enum RouteLayout {
    /// One line: what the route takes in this width, in rems, then its links,
    /// under heads said once.
    Line(f32),
    /// Two: what it takes, then its links under it.
    Two,
}

impl Footplate {
    /// A route as a row: its number in the order the yard tries it, what it
    /// takes, its links left to right with a `›` between, and its ⋯. A press
    /// has the keys act on it and a second at once opens Edit Links…; its
    /// menu, its panel and its popover float from the ⋯, and nothing of the
    /// page moves for them.
    fn route_band(
        &self,
        (place, count): (usize, usize),
        route: &Route,
        layout: RouteLayout,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> AnyElement {
        let id = route.id.clone();
        let selector = format!("agents route {id}");
        let key = route_menu_key(&id);
        let rungs = ladder(route, &chrono::Local::now());
        let model = self.model.as_ref();
        let is = |group: &str| match by_template(group) {
            true => Some("each depot's own group".to_string()),
            false => group_is(
                group,
                model.and_then(Model::groups),
                model.and_then(Model::providers),
            ),
        };
        let links = div()
            .debug_selector({
                let selector = format!("{selector} links");
                move || selector.clone()
            })
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_y_1()
            .children(rungs.iter().enumerate().map(|(at, rung)| {
                // The `›` goes with the link it leads to, so that a line
                // never ends in one.
                div()
                    .max_w_full()
                    .flex()
                    .items_center()
                    .when(at > 0, |el| {
                        el.child(
                            div()
                                .flex_none()
                                .mx(px(LINKS_GAP))
                                .text_size(rems(TYPE_LABEL))
                                .text_color(palette.faint)
                                .child("\u{203a}"),
                        )
                    })
                    .child(link_mark(
                        format!("{selector} link {at}"),
                        rung.group,
                        rung,
                        is(rung.group).as_deref(),
                        palette,
                    ))
            }));
        // The ⋯ stands selected while its menu, its row's panel or its
        // popover does under it.
        let panel = self.route_band_panel(&id, palette, cx);
        let float = self.route_band_float(&id, palette, cx);
        let menu = self
            .menu_at_dots(&key)
            .then(|| self.open_menu_for(&key))
            .flatten()
            .map(|popup| menu_frame(format!("{selector} menu list"), popup, cx));
        let floats = panel.is_some() || float.is_some();
        let open = self.providers_menu.as_deref() == Some(key.as_str()) || floats;
        let dots = dots_control(
            format!("{selector} menu"),
            self.menu_at_dots(&key) || floats,
            cx.listener({
                let id = id.clone();
                move |this, _, _, cx| this.toggle_route_menu(&id, cx)
            }),
        );
        let end = div()
            .flex_none()
            // A press on a control is not the row's.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(kit_hang(
                dots,
                format!("agents route {id} edit"),
                &self.panel_spots,
                panel.or(float).or(menu),
            ));
        let number = div()
            .flex_none()
            .w(rems(ROUTE_NUM))
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child((place + 1).to_string());
        let words = takes_what(route);
        let fault = self.route_fault(&id);
        // Whose beads it takes stands under what it takes, and where a depot
        // has a route of its own in its place. What did not go stands where
        // the first does, so that the row is no higher for it.
        let whose = [
            (fault.is_none()).then(|| ("whose", capital(&whose_words(route)))),
            model
                .and_then(Model::routes)
                .and_then(|routes| set_aside_words(route, routes))
                .map(|words| ("aside", words)),
        ]
        .into_iter()
        .flatten()
        .map(|(name, words)| {
            let selector = format!("{selector} {name}: {words}");
            div()
                .debug_selector(move || selector.clone())
                .text_size(rems(TYPE_META))
                .line_height(rems(1.125))
                .text_color(palette.faint)
                .child(words)
        });
        let under = div().min_w_0().flex().flex_col().children(whose);
        let one = matches!(layout, RouteLayout::Line(_));
        let value = div()
            .debug_selector({
                let selector = format!("{selector} takes value");
                move || selector.clone()
            })
            .min_w_0()
            .truncate()
            .text_size(rems(TYPE_LABEL))
            .line_height(rems(1.25))
            .child(match one {
                true => capital(&words),
                false => words.clone(),
            });
        // The last act on it that did not go, which the popover at its ⋯
        // says whole.
        let failed = fault.map(|words| {
            let selector = format!("{selector} under");
            div()
                .debug_selector(move || selector)
                .flex_none()
                .flex()
                .items_center()
                .gap(px(LINK_MARK_GAP))
                .text_size(rems(TYPE_META))
                .line_height(rems(1.125))
                .text_color(palette.warn)
                .child(lamp(Lamp::Failed, palette))
                .child(words)
        });
        let (beside, below) = match layout {
            RouteLayout::Line(_) => (Some(under), None),
            RouteLayout::Two => (None, Some(under)),
        };
        let takes = div()
            .id(SharedString::from(format!("{selector} takes")))
            .debug_selector({
                let selector = format!("{selector} takes");
                move || selector.clone()
            })
            .min_w_0()
            .flex()
            .map(|el| match layout {
                RouteLayout::Line(width) => el.flex_none().w(rems(width)).flex_col(),
                // The column has no head to say it, so the row does.
                RouteLayout::Two => el.flex_1().items_center().gap_1().child(
                    div()
                        .flex_none()
                        .text_size(rems(TYPE_LABEL))
                        .line_height(rems(1.25))
                        .text_color(palette.faint)
                        .child("Takes"),
                ),
            })
            .child(value)
            .children(beside)
            .children(failed)
            .tooltip(move |window, cx| Tooltip::new(words.clone()).build(window, cx));
        let walked = self.agents_band.as_deref() == Some(id.as_str());
        let row = page_row(
            selector,
            (place == 0 && !one, place + 1 == count),
            RowState::of(walked, open),
            true,
            palette,
        );
        let row = match one {
            true => row
                .child(number)
                .child(takes)
                .child(links.flex_1())
                .child(end),
            false => row.items_start().child(number.pt(px(5.))).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(rems(CELL_GAP))
                            .child(takes)
                            .child(end),
                    )
                    .children(below)
                    .child(links),
            ),
        };
        let row = row
            .when(
                self.agents_group_scroll_to.as_deref() == Some(id.as_str()),
                |row| row.child(self.brought_in_view(&self.agents_routes_scroll, place == 0, cx)),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                match event.click_count() {
                    1 => this.press_row(&id, cx),
                    2 => this.edit_route(&id, window, cx),
                    // The rest of a quick run is not a press of its own.
                    _ => {}
                }
            }));
        menu_on_right_press(row, key, cx).into_any_element()
    }

    /// The "Routing" entry: one stage's routes, the stage picked under the
    /// entry in the list column (`picked`, else the first), each a row of one
    /// table, in the order the yard tries them, on one `line` where the pane
    /// has the room. The routes are the yard's own that name an agent group,
    /// by stage in the order the flows serve their stages. Where the yard has
    /// none, the page says so, and where its lines have their own, how many
    /// and that they are under Lines. The stage and who takes a plain task in
    /// it stand in the pane's head.
    fn routing_page(
        &self,
        body: Stateful<Div>,
        model: &Model,
        line: bool,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> Stateful<Div> {
        let stages = routed(model);
        let shown = self.routing_stage();
        let rows = (stages.iter())
            .find(|(stage, _)| Some(*stage) == shown.as_deref())
            .map(|(_, rows)| rows.as_slice())
            .unwrap_or_default();
        let ids: Vec<String> = rows.iter().map(|route| route.id.clone()).collect();
        let body = body.children(self.route_failed_line(&ids, palette));
        let longest = (rows.iter())
            .map(|route| {
                takes_what(route)
                    .chars()
                    .count()
                    .max(whose_words(route).chars().count())
            })
            .max()
            .unwrap_or(0);
        let layout = match line {
            true => RouteLayout::Line(takes_column(longest)),
            false => RouteLayout::Two,
        };
        let heads = match layout {
            RouteLayout::Line(takes) => Some(ui::group_heads(
                vec![
                    (SharedString::default(), rems(ROUTE_NUM).into()),
                    ("Takes".into(), rems(takes).into()),
                    ("Goes To".into(), rems(TAKES_LEAST).into()),
                ],
                palette,
            )),
            RouteLayout::Two => None,
        };
        let count = rows.len();
        let bands: Vec<AnyElement> = (rows.iter().enumerate())
            .map(|(place, route)| self.route_band((place, count), route, layout, palette, cx))
            .collect();
        body.child(
            page_group("agents routes", palette)
                .children(heads)
                .children(bands),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{GroupConfig, PausedGroup, ProviderKind, ProviderUse, RouteLink};

    fn pairs(fields: &[Field]) -> Vec<(&'static str, &str)> {
        fields
            .iter()
            .map(|field| (field.label, field.value.as_str()))
            .collect()
    }

    fn group(name: &str, runner: &str, limit: i64) -> Group {
        Group {
            name: name.into(),
            runner: runner.into(),
            limit,
            ..Default::default()
        }
    }

    fn herdr(name: &str, kind: &str, model: &str, prompt: &str, limit: i64) -> Group {
        Group {
            config: GroupConfig {
                kind: kind.into(),
                model: model.into(),
                prompt: prompt.into(),
                ..Default::default()
            },
            ..group(name, "herdr", limit)
        }
    }

    fn route(id: &str, stage: &str, group: &str) -> Route {
        Route {
            id: id.into(),
            stage: stage.into(),
            group: group.into(),
            ..Default::default()
        }
    }

    fn link(name: &str, when: &str) -> RouteLink {
        RouteLink {
            name: name.into(),
            when: when.into(),
        }
    }

    fn providers() -> Providers {
        let used = |name: &str, model: &str, provider: &str| ProviderUse {
            name: name.into(),
            model: model.into(),
            provider: provider.into(),
            routed: true,
        };
        Providers {
            kinds: vec![
                ProviderKind {
                    kind: "claude".into(),
                    label: "Claude Code".into(),
                    in_use: true,
                    groups: vec![
                        used("builders", "opus", "claude"),
                        used("defaults", "", "claude"),
                    ],
                    crew: vec![used("yardmaster", "opus", "claude")],
                    ..Default::default()
                },
                ProviderKind {
                    kind: "codex".into(),
                    label: "Codex".into(),
                    in_use: true,
                    groups: vec![used("reviewers", "gpt-6", "codex")],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    /// A popover hangs under its control where the window has the room, over
    /// it where only that has, and where neither has on the side with more;
    /// it is at most the window less 16 on each side.
    #[test]
    fn a_popover_hangs_where_the_window_has_room_for_it() {
        let room = gpui::size(px(1000.), px(600.));
        let hang = |top: f32, tall: f32| {
            let at = Bounds::new(gpui::point(px(900.), px(top)), gpui::size(px(24.), px(24.)));
            hang_in(at, room, tall)
        };
        assert_eq!(hang(40., 330.).side, motion::Side::Below);
        assert_eq!(hang(450., 120.).side, motion::Side::Above);
        assert_eq!(hang(440., 120.).side, motion::Side::Below);
        assert_eq!(hang(200., 580.).side, motion::Side::Below);
        assert_eq!(hang(400., 580.).side, motion::Side::Above);
        assert_eq!(hang(40., 330.).most, gpui::size(px(968.), px(568.)));
        // No window is so small that a float has less than nothing.
        let none = hang_in(Bounds::default(), gpui::size(px(10.), px(10.)), 120.);
        assert_eq!(none.most, gpui::size(px(0.), px(0.)));
    }

    /// Under a Mac's traffic lights the room over a control ends at them, for
    /// the side a popover stands on and for its height alike. One beside its
    /// control has the window's whole height.
    #[test]
    fn a_popover_has_no_room_over_the_lights() {
        let spots = PanelSpots::default();
        spots.stand_in(gpui::size(px(624.), px(418.)));
        let at = Bounds::new(
            gpui::point(px(600.), px(250.)),
            gpui::size(px(24.), px(24.)),
        );
        spots.at.borrow_mut().insert("dots".into(), at);
        assert_eq!(spots.hang("dots", 230.).side, motion::Side::Above);
        assert_eq!(spots.hang("dots", 230.).most.height, px(386.));
        spots.under_lights(true);
        // Of 213 over it and 136 under it the kit takes the more.
        assert_eq!(spots.hang("dots", 230.).side, motion::Side::Above);
        assert_eq!(spots.hang("dots", 230.).most.height, px(373.));
        assert_eq!(spots.hang_beside("dots", 230.).most.height, px(386.));
        // 163 over it and 186 under it: over it but for the lights.
        let at = at - gpui::point(px(0.), px(50.));
        spots.at.borrow_mut().insert("dots".into(), at);
        assert_eq!(spots.hang("dots", 190.).side, motion::Side::Below);
        spots.under_lights(false);
        assert_eq!(spots.hang("dots", 190.).side, motion::Side::Above);
    }

    #[test]
    fn the_item_says_how_many_kinds_need_the_person_and_marks_it_for_a_live_yard_only() {
        // Its name, and the key that opens it.
        let key = match MAC {
            true => "⇧⌘Y",
            false => "Ctrl+Shift+Y",
        };
        let said = |live, needing| crate::window::ui::tip_text(&tip(live, needing, false));
        let named = |help: Option<&str>| {
            (
                "Yard".to_string(),
                Some(key.to_string()),
                help.map(str::to_string),
            )
        };
        assert_eq!(said(true, 0), named(None));
        assert_eq!(said(true, 1), named(Some("1 needs you")));
        assert_eq!(said(true, 3), named(Some("3 need you")));
        // A yard that is away says so, whatever it last read.
        assert_eq!(said(false, 3), named(Some("The yard is away")));
        assert!(marked(true, 1) && !marked(true, 0) && !marked(false, 2));
    }

    /// The pane's quiet line: while a read is out, over what was read or
    /// alone before any read; not after a read has answered, nor where a
    /// failed one has its words to say instead.
    #[test]
    fn the_pane_says_it_is_asking_while_a_read_is_out_and_before_any_read() {
        assert!(asking(true, true, false), "a read out over the last read");
        assert!(asking(true, false, false), "the first read, alone");
        assert!(asking(false, false, false), "none read and none out");
        assert!(!asking(false, true, false), "read and settled");
        assert!(!asking(false, false, true), "a failure's words instead");
        assert!(!asking(false, true, true), "a failure over the last read");
    }

    #[test]
    fn the_list_counts_what_each_entry_holds_in_quiet_words() {
        let words = |said: Option<String>| said.unwrap_or_default();
        assert_eq!(words(providers_count(5, 0)), "5 in use");
        assert_eq!(words(providers_count(5, 1)), "5 in use, 1 needs you");
        assert_eq!(words(providers_count(2, 3)), "2 in use, 3 need you");
        assert_eq!(words(providers_count(0, 1)), "1 needs you");
        assert_eq!(words(groups_count(1, 0)), "1 group");
        assert_eq!(words(groups_count(12, 2)), "12 groups, 2 paused");
        // Nothing to count is not said: the entry's page says it.
        assert_eq!(providers_count(0, 0), None);
        assert_eq!(groups_count(0, 0), None);
    }

    /// An agent group is paused by its limit of 0 alone, remembered or not
    /// and whatever the status says, since a switch's pause remembers
    /// nothing and the status is read after the groups; another group where
    /// its limit is 0 with the limit it was paused from remembered, or the
    /// status names it.
    #[test]
    fn a_group_is_paused_by_its_remembered_limit_or_by_the_status() {
        let status = ProviderStatus {
            paused: vec![PausedGroup {
                group: "reviewers".into(),
                kind: "codex".into(),
            }],
            ..Default::default()
        };
        let paused_from = Group {
            paused_limit: Some(3),
            ..group("grok-workers", "herdr", 0)
        };
        assert!(group_paused(&paused_from, None));
        assert!(group_paused(&paused_from, Some(&status)));
        // A limit set to 0 by a switch, which the yard remembers nothing of,
        // with the status read or not yet.
        assert!(group_paused(&group("reviewers", "herdr", 0), Some(&status)));
        assert!(group_paused(&group("reviewers", "herdr", 0), None));
        // A limit above 0 is not paused, whatever was remembered, and
        // whatever a status read before a resume still says.
        assert!(!group_paused(
            &group("reviewers", "herdr", 1),
            Some(&status)
        ));
        // A person's group at 0 with nothing remembered is only a limit.
        assert!(!group_paused(&group("elders", "manual", 0), None));
        let running = Group {
            paused_limit: Some(3),
            ..group("builders", "herdr", 2)
        };
        assert!(!group_paused(&running, Some(&status)));
        // The Agent groups entry counts the groups an agent runs in alone:
        // a script's and a person's are none of its, paused or not.
        let groups = vec![
            group("reviewers", "herdr", 0),
            running,
            group("line-script", "exec", 1),
            Group {
                paused_limit: Some(2),
                ..group("elders", "manual", 0)
            },
        ];
        assert_eq!(agent_counts(&groups, Some(&status)), (2, 1));
        assert_eq!(agent_counts(&groups, None), (2, 1));
        assert!(agent_group(&groups[0]) && !agent_group(&groups[2]) && !agent_group(&groups[3]));
    }

    #[test]
    fn a_herdr_group_reads_its_harness_model_and_prompt() {
        let providers = providers();
        let mut builders = herdr("builders", "claude", "opus", "roles/builder.md", 3);
        let fields = group_fields(&builders, Some(&providers));
        assert_eq!(
            pairs(&fields),
            [
                ("Harness", "Claude Code"),
                ("Model", "opus"),
                ("Prompt", "builder.md"),
            ]
        );
        assert_eq!(fields[2].tooltip.as_deref(), Some("roles/builder.md"));
        // How many it runs at once is its switch's tooltip, no field of it.
        assert_eq!(switch_tip(&builders), "3 at once");
        // The login a group runs on is its edit's to show, not the band's.
        builders.config.login_for = "sam".into();
        assert_eq!(group_fields(&builders, None).len(), 3);
        // A kind the yard does not list is said as it is named.
        assert_eq!(group_fields(&builders, None)[0].value, "claude");
        // No model and no prompt are the harness's own and none.
        let bare = herdr("defaults", "", "", "", 1);
        let fields = group_fields(&bare, Some(&providers));
        assert_eq!(
            fields[0].value, "Claude Code",
            "the kind the yard lists it under"
        );
        assert_eq!(fields[1].value, DEFAULT_MODEL);
        assert_eq!(fields[2].value, "No prompt");
        assert_eq!(fields[2].tooltip, None);
        // A herdr group the yard lists under no kind has its runner.
        assert_eq!(group_fields(&bare, None)[0].value, "herdr");
    }

    #[test]
    fn a_manual_group_reads_its_members_and_a_script_or_a_peer_only_its_runner() {
        let elders = Group {
            members: vec!["jo".into(), "sam".into()],
            ..group("elders", "manual", 5)
        };
        assert_eq!(
            pairs(&group_fields(&elders, None)),
            [("Harness", "manual"), ("Members", "jo, sam")]
        );
        // Anyone may move a bead of a manual group with no members.
        assert_eq!(group_fields(&group("anyone", "manual", 1), None).len(), 1);
        for runner in ["exec", "peer"] {
            assert_eq!(
                pairs(&group_fields(&group("line", runner, 1), None)),
                [("Harness", runner)]
            );
        }
    }

    /// A switch stands as the group reads, or as it was pulled while the
    /// yard has not answered; its tooltip says how many run at once, or
    /// will once it is on; and a refused pull says where it went back to.
    #[test]
    fn a_switch_stands_as_read_or_as_pulled_and_says_its_limit() {
        let running = group("builders", "herdr", 3);
        let paused = Group {
            paused_limit: Some(2),
            ..group("workers", "herdr", 0)
        };
        assert!(switch_on(&running, None, None));
        assert!(!switch_on(&paused, None, None));
        let pulled = ("builders".to_string(), false);
        assert!(!switch_on(&running, None, Some(&pulled)));
        // A pull of another group says nothing of this one.
        assert!(!switch_on(&paused, None, Some(&pulled)));
        assert_eq!(switch_tip(&running), "3 at once");
        assert_eq!(switch_tip(&paused), "paused \u{b7} 2 at once when on");
        assert_eq!(
            switch_tip(&group("keepers", "herdr", 0)),
            "paused \u{b7} 1 at once when on"
        );
        assert_eq!(
            went_back("kimi-builders", false),
            "kimi-builders went back to paused"
        );
        assert_eq!(went_back("builders", true), "builders went back to running");
        assert_eq!(
            may_not_have_changed("builders"),
            "builders may not have changed; reading it again"
        );
        assert_eq!(group_command("reviewers"), "yardr group show reviewers");
        assert_eq!(
            group_command("a; rm -rf ~"),
            "yardr group show 'a; rm -rf ~'"
        );
        assert_eq!(group_command("x$(id)\n"), "yardr group show 'x$(id)\n'");
        assert_eq!(group_command("it's"), "yardr group show 'it'\\''s'");
        assert_eq!(group_command("-h"), "yardr group show '-h'");
        assert_eq!(
            group_command("a; rm -rf ~"),
            "yardr group show 'a; rm -rf ~'"
        );
        assert_eq!(group_command("x$(id)\n"), "yardr group show 'x$(id)\n'");
        assert_eq!(group_command("it's"), "yardr group show 'it'\\''s'");
        assert_eq!(group_command("-h"), "yardr group show '-h'");
    }

    /// A refused pull offers the step its group's harness needs first where
    /// that is a sign-in or an install, by the kind's label, and nothing
    /// where it needs neither.
    #[test]
    fn a_refused_pull_offers_the_sign_in_or_the_install_its_harness_needs() {
        let mut providers = providers();
        let codex = &mut providers.kinds[1];
        codex.installed = Some(true);
        codex.ways = vec!["ChatGPT".into()];
        let reviewers = herdr("reviewers", "codex", "gpt-6", "", 1);
        let fix = group_fix(&reviewers, Some(&providers), &[], None, &[]).unwrap();
        assert_eq!(
            (fix.0.as_str(), fix.1.step, fix.2.as_str()),
            (
                "codex",
                crate::model::ProviderStep::SignIn,
                "Sign In to Codex\u{2026}"
            )
        );
        // Not installed, with a file to fetch: Install.
        providers.kinds[1].installed = Some(false);
        providers.kinds[1].fetch = true;
        let fix = group_fix(&reviewers, Some(&providers), &[], None, &[]).unwrap();
        assert_eq!(fix.2, "Install Codex\u{2026}");
        // A group of the default kind is found by the kind that lists it.
        providers.kinds[0].installed = Some(true);
        providers.kinds[0].ways = vec!["Claude subscription".into()];
        let defaults = herdr("defaults", "", "", "", 1);
        let fix = group_fix(&defaults, Some(&providers), &[], None, &[]).unwrap();
        assert_eq!(fix.2, "Sign In to Claude Code\u{2026}");
        // Signed in: nothing to offer.
        providers.kinds[0].signed_in = "Claude subscription".into();
        assert_eq!(group_fix(&defaults, Some(&providers), &[], None, &[]), None);
        assert_eq!(group_fix(&defaults, None, &[], None, &[]), None);
    }

    /// The keys walk the bands and step past their ends.
    #[test]
    fn the_walk_goes_round() {
        let names = ["a", "b", "c"];
        assert_eq!(walk(&names, None, 1), Some("a"));
        assert_eq!(walk(&names, None, -1), Some("c"));
        assert_eq!(walk(&names, Some("a"), 1), Some("b"));
        assert_eq!(walk(&names, Some("b"), -1), Some("a"));
        // Past either end the step is the view's: the next or the previous
        // entry.
        assert_eq!(walk(&names, Some("c"), 1), None);
        assert_eq!(walk(&names, Some("a"), -1), None);
        assert_eq!(walk(&names, Some("gone"), 1), Some("a"));
        assert_eq!(walk(&[], None, 1), None);
    }

    #[test]
    fn a_prompt_is_named_by_its_file_and_a_crew_member_by_its_harness_and_model() {
        assert_eq!(prompt_words("roles/builder.md"), "builder.md");
        assert_eq!(
            prompt_words("/home/jo/.yardr/roles/keepers.md"),
            "keepers.md"
        );
        assert_eq!(prompt_words("C:\\yardr\\roles\\jo.md"), "jo.md");
        assert_eq!(prompt_words("builder.md"), "builder.md");
        assert_eq!(prompt_words(""), "No prompt");
        // The crew members, the kinds in the yard's order.
        let providers = providers();
        let listed = crew(&providers);
        assert_eq!(listed.len(), 1);
        assert_eq!(
            pairs(&crew_fields(&listed[0])),
            [("Harness", "Claude Code"), ("Model", "opus")]
        );
        let bare = Use {
            kind: &providers.kinds[1],
            name: "signalman",
            model: "",
        };
        assert_eq!(crew_fields(&bare)[1].value, DEFAULT_MODEL);
    }

    #[test]
    fn a_route_says_what_it_takes_in_the_yard_s_words_and_any_bead_where_it_sets_nothing() {
        let mut r = route("r-1", "new", "builders");
        assert_eq!(filters_words(&r), "any bead");
        r.bead_type = Some("task".into());
        r.label = Some("difficulty:3".into());
        assert_eq!(filters_words(&r), "type task \u{b7} label difficulty:3");
        r.and_labels = vec!["size:large".into()];
        assert_eq!(
            filters_words(&r),
            "type task \u{b7} labels difficulty:3, size:large"
        );
        r.bead_priority = Some(1);
        r.originator = Some("sam".into());
        assert_eq!(
            filters_words(&r),
            "type task \u{b7} labels difficulty:3, size:large \u{b7} P0-P1 beads \u{b7} originator sam"
        );
        // Any originator is every bead the route could see: said as none.
        r.originator = Some("any".into());
        assert_eq!(
            filters_words(&r),
            "type task \u{b7} labels difficulty:3, size:large \u{b7} P0-P1 beads"
        );
        // The most urgent alone, and labels with no first one.
        let urgent = Route {
            bead_priority: Some(0),
            ..route("r-2", "new", "builders")
        };
        assert_eq!(filters_words(&urgent), "P0 beads");
        // The band says a route that sets nothing as the drawing does.
        assert_eq!(takes_words(&urgent), "P0 beads");
        assert_eq!(
            takes_words(&route("r-0", "new", "builders")),
            "a plain task"
        );
        let only_and = Route {
            and_labels: vec!["eyes".into()],
            ..route("r-3", "new", "builders")
        };
        assert_eq!(filters_words(&only_and), "label eyes");
        // Words the yard leaves empty set nothing.
        let empty = Route {
            bead_type: Some(String::new()),
            originator: Some(String::new()),
            ..route("r-4", "new", "builders")
        };
        assert_eq!(filters_words(&empty), "any bead");
    }

    fn now(group: &str, state: &str, why: &str) -> LinkNow {
        LinkNow {
            group: group.into(),
            state: state.into(),
            why: why.into(),
            resets_at: String::new(),
        }
    }

    /// A route's links are the first group and each of the others, left to
    /// right: the route's own `wait` ends them and is no link, and links
    /// after it are not tried. Each takes what the yard's `now` says of the
    /// link at its place, by place and not by name; one past the last the
    /// yard judges is quiet, and a route the yard says nothing of now is
    /// unread.
    #[test]
    fn a_ladder_is_the_links_in_order_up_to_a_wait_each_with_what_now_says_at_its_place() {
        let at = Utc::now();
        fn rungs<'a>(route: &'a Route, at: &DateTime<Utc>) -> Vec<(&'a str, &'a str, LinkState)> {
            ladder(route, at)
                .into_iter()
                .map(|rung| (rung.group, rung.when, rung.state))
                .collect()
        }
        let one = route("r-1", "new", "builders");
        assert_eq!(rungs(&one, &at), [("builders", "", LinkState::Unread)]);
        // The frame's band 7: a paused group, one held on its Weekly window,
        // and another paused.
        let weekly = "Claude's Weekly window is 57% used, the route asks under target 37.9% + 10";
        let chain = Route {
            otherwise: vec![
                link("opus-builders", "Weekly<target+10,machine.load<80"),
                link("muse-builders", ""),
            ],
            now: vec![
                now("muse-wonder", "paused", ""),
                now("opus-builders", "held", weekly),
                now("muse-builders", "paused", ""),
                now(WAIT, "waits", ""),
            ],
            ..route("r-7", "new", "muse-wonder")
        };
        let drawn = ladder(&chain, &at);
        assert_eq!(
            drawn
                .iter()
                .map(|rung| rung.state.words())
                .collect::<Vec<_>>(),
            [
                Some("Paused".to_string()),
                Some("Held \u{b7} Weekly over pace".to_string()),
                Some("Paused".to_string()),
            ]
        );
        assert_eq!(drawn[1].why, weekly);
        assert_eq!(drawn[1].when, "Weekly<target+10,machine.load<80");
        // The yard's wait ends the chain; what stands after is never tried.
        // A link the yard cannot judge stops `now` there: the links after it
        // are quiet, with no lamp and no line.
        let unknown = "the limits of builders were not known: the yard keeps no answer of source machine to judge by";
        let waits = Route {
            when: "machine.load<80".into(),
            otherwise: vec![
                link("opus-builders", "5h<90"),
                link(WAIT, ""),
                link("never", ""),
            ],
            now: vec![now("builders", "unknown", unknown)],
            ..route("r-3", "new", "builders")
        };
        let drawn = rungs(&waits, &at);
        assert_eq!(
            drawn,
            [
                ("builders", "machine.load<80", LinkState::Unknown),
                ("opus-builders", "5h<90", LinkState::Quiet),
            ]
        );
        assert_eq!(drawn[0].2.words().as_deref(), Some("Not known now"));
        assert_eq!(drawn[0].2.lamp(), Some(Lamp::Off));
        assert_eq!((drawn[1].2.words(), drawn[1].2.lamp()), (None, None));
        assert_eq!(ladder(&waits, &at)[0].why, unknown);
        // A group twice in one chain: each link is judged at its place.
        let twice = Route {
            otherwise: vec![link("muse", ""), link("builders", "")],
            now: vec![
                now(
                    "builders",
                    "held",
                    "Claude's 5h window is 95% used, the route asks under 90",
                ),
                now("muse", "paused", ""),
                now("builders", "takes", ""),
            ],
            ..route("r-4", "new", "builders")
        };
        assert_eq!(
            rungs(&twice, &at)
                .into_iter()
                .map(|(_, _, state)| state)
                .collect::<Vec<_>>(),
            [
                LinkState::Held("5h 95%".into()),
                LinkState::Paused,
                LinkState::Takes,
            ]
        );
    }

    #[test]
    fn the_defaults_stand_by_stage_in_the_flows_order_and_a_depot_s_own_route_is_left_out() {
        use crate::api::{Flow, FlowStage};
        let flow = |stages: &[&str]| Flow {
            name: "default".into(),
            stages: stages
                .iter()
                .map(|stage| FlowStage {
                    stage: stage.to_string(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let depots = vec![
            FlowDepot {
                name: "yardr".into(),
                flows: vec![flow(&["backlog", "new", "review"])],
                ..Default::default()
            },
            FlowDepot {
                name: "web".into(),
                flows: vec![flow(&["new", "draft", "review"])],
                ..Default::default()
            },
        ];
        // Each stage once, at its first place.
        assert_eq!(stage_order(&depots), ["backlog", "new", "review", "draft"]);
        let own = Route {
            depot: Some("web".into()),
            ..route("r-own", "new", "line-builder")
        };
        let routes = vec![
            route("r-1", "review", "reviewers"),
            route("r-2", "zebra", "builders"),
            route("r-3", "new", "builders"),
            own,
            route("r-4", "alpha", "builders"),
            route("r-5", "new", "opus-builders"),
            route("r-6", "draft", "builders"),
        ];
        let stages = by_stage(&routes, &stage_order(&depots));
        let shown: Vec<(&str, Vec<&str>)> = stages
            .iter()
            .map(|(stage, rows)| (*stage, rows.iter().map(|r| r.id.as_str()).collect()))
            .collect();
        // The flows' stages in their order, then the ones no flow has by
        // name; a stage's routes in the order the yard answered them, and
        // the depot's own route nowhere.
        assert_eq!(
            shown,
            [
                ("new", vec!["r-3", "r-5"]),
                ("review", vec!["r-1"]),
                ("draft", vec!["r-6"]),
                ("alpha", vec!["r-4"]),
                ("zebra", vec!["r-2"]),
            ]
        );
        // The page shows the stage picked, where the routes have it, and
        // the first where they do not.
        assert_eq!(shown_stage(&stages, Some("draft")), Some("draft"));
        assert_eq!(shown_stage(&stages, Some("gone")), Some("new"));
        assert_eq!(shown_stage(&stages, None), Some("new"));
        assert_eq!(shown_stage(&[], Some("new")), None);
        // No flows at all: every stage is by name.
        let stages = by_stage(&routes, &[]);
        assert_eq!(
            stages.iter().map(|(stage, _)| *stage).collect::<Vec<_>>(),
            ["alpha", "draft", "new", "review", "zebra"]
        );
    }

    /// A seat's route names a role and no stage: Routing lists the stages'
    /// routes alone, and a yard whose defaults are all seats has none.
    #[test]
    fn a_seat_s_route_is_no_stage_s() {
        let listed = |routes: Vec<Route>| {
            let state = model::State {
                me: "jo".into(),
                operator: "jo".into(),
                ..Default::default()
            };
            let (mut model, _) = Model::new(state, model::Mode::Chat, None);
            model.ask_agents();
            model.routes_read(1, routes);
            assert!(model.routes().is_some());
            routed(&model)
                .into_iter()
                .map(|(stage, rows)| {
                    let ids = rows.iter().map(|route| route.id.clone()).collect();
                    (stage.to_string(), ids)
                })
                .collect::<Vec<(String, Vec<String>)>>()
        };
        let seat = |id: &str, role: &str| Route {
            role: role.into(),
            ..route(id, "", "builders")
        };
        assert_eq!(
            listed(vec![
                seat("r-1", "builder"),
                route("r-2", "review", "reviewers"),
                seat("r-3", "reviewer"),
                route("r-4", "new", "builders"),
            ]),
            [
                ("new".to_string(), vec!["r-4".to_string()]),
                ("review".to_string(), vec!["r-2".to_string()]),
            ]
        );
        assert!(listed(vec![seat("r-1", "builder"), seat("r-3", "reviewer")]).is_empty());
    }

    /// A page's names stand whole in a column as wide as the longest needs,
    /// where the band leaves it the room; past that the column is the room
    /// (and no less than `NAME_LEAST`), so that no band wraps its fields under
    /// its name.
    /// The groups' cells stand in one place down the page: on one line where
    /// the pane has the room, on two where it has not, and wrapped where the
    /// second has no room for three columns either, at every text size.
    #[test]
    fn the_cells_of_a_group_s_row_have_the_same_columns_down_the_page() {
        let at = |pane: f32, rem: f32| group_layout(pane, rem, ledger_fits(pane, rem), 0);
        let filled = |widths: &[f32], pane: f32, rem: f32, chrome: f32| {
            let inside = (pane - 48.) / rem - 34. / rem - chrome;
            assert!((widths.iter().sum::<f32>() - inside).abs() < 1e-3);
        };
        // The pane of the window as it opens, at the usual size.
        let GroupLayout::Line(widths) = at(996., 16.) else {
            panic!("{:?}", at(996., 16.));
        };
        filled(&widths, 996., 16., BAND_END + 4. * CELL_GAP);
        assert!(
            widths
                .iter()
                .zip(COLUMNS)
                .all(|(width, (_, least, _))| *width >= least)
        );
        // A longer file name than any of the yard's own stands whole.
        assert!(widths[3] * 16. > 18. * 0.6 * TYPE_CODE * 16.);
        // The window at 960, and as it opens with the text at 20.
        for (pane, rem) in [(676., 16.), (996., 20.)] {
            let GroupLayout::Two(widths) = at(pane, rem) else {
                panic!("{:?}", at(pane, rem));
            };
            filled(&widths, pane, rem, MARK_ROOM + 2. * CELL_GAP);
        }
        assert_eq!(at(340., 16.), GroupLayout::Three);
        // A long name takes what the row has over, and never what another
        // column needs.
        let GroupLayout::Line(long) = group_layout(996., 16., true, 60) else {
            panic!("no line");
        };
        filled(&long, 996., 16., BAND_END + 4. * CELL_GAP);
        assert!(long[0] > widths[0]);
        assert!(
            long.iter()
                .zip(COLUMNS)
                .all(|(width, (_, least, _))| *width >= least - 1e-3)
        );
        // Past the widest a table is, a wider pane changes nothing.
        assert_eq!(at(1200., 16.), at(2400., 16.));
    }

    /// A row that is walked to comes in view by the least the page can
    /// scroll, and one that is in view leaves the page where it is.
    #[test]
    fn a_row_is_brought_in_view_by_as_little_as_does() {
        let room = (100., 500.);
        assert_eq!(into_view((120., 168.), room), 0.);
        assert_eq!(into_view((452., 500.), room), 0.);
        assert_eq!(into_view((480., 528.), room), -28.);
        assert_eq!(into_view((60., 108.), room), 40.);
        // A row higher than the room stands at its top.
        assert_eq!(into_view((120., 620.), room), -20.);
    }

    /// Where the keys act stands over what is open.
    #[test]
    fn a_row_the_keys_act_on_says_so_first() {
        assert_eq!(RowState::of(false, false), RowState::Rest);
        assert_eq!(RowState::of(false, true), RowState::Chosen);
        assert_eq!(RowState::of(true, false), RowState::Walked);
        assert_eq!(RowState::of(true, true), RowState::Walked);
    }

    /// Each state the yard says reads in the drawing's words with its lamp:
    /// a dot where it takes, a fault's where it is used up (with the reset in
    /// local time), a ring where it is held, paused or not known; a state
    /// this window does not know reads as not known.
    #[test]
    fn a_link_says_what_the_yard_says_it_would_do_now_with_its_lamp() {
        let at = Utc::now();
        let resets = (at + chrono::TimeDelta::minutes(90)).to_rfc3339();
        let state = |state: &str, why: &str, resets_at: &str| {
            link_state(
                &LinkNow {
                    group: "builders".into(),
                    state: state.into(),
                    why: why.into(),
                    resets_at: resets_at.into(),
                },
                &at,
            )
        };
        let takes = state("takes", "", "");
        assert_eq!(
            (takes.words().as_deref(), takes.lamp()),
            (Some("Takes now"), Some(Lamp::Ok))
        );
        let held = state(
            "held",
            "Claude's Weekly window is 38% used, the route asks under target 17% + 10",
            &resets,
        );
        assert_eq!(
            (held.words().as_deref(), held.lamp()),
            (Some("Held \u{b7} Weekly over pace"), Some(Lamp::Next))
        );
        assert_eq!(state("held", "", "").words().as_deref(), Some("Held"));
        let paused = state("paused", "", "");
        assert_eq!(
            (paused.words().as_deref(), paused.lamp()),
            (Some("Paused"), Some(Lamp::Paused))
        );
        let until = when(&resets, &at);
        assert!(!until.is_empty());
        let used = state("used_up", "Claude's 5h window is 100% used", &resets);
        assert_eq!(used, LinkState::UsedUp(until.clone()));
        assert_eq!(
            (used.words(), used.lamp()),
            (Some(format!("Used up until {until}")), Some(Lamp::Failed))
        );
        assert_eq!(state("used_up", "", "").words().as_deref(), Some("Used up"));
        let unknown = state("unknown", "the limits of builders were not known", "");
        assert_eq!(
            (unknown.words().as_deref(), unknown.lamp()),
            (Some("Not known now"), Some(Lamp::Off))
        );
        assert_eq!(state("rerouted", "", ""), LinkState::Unknown);
    }

    /// A held link's words are the drawing's: a comparison against the
    /// window's target is over pace, a plain one its window and the percent
    /// used, the first of several; any other sentence as the yard gives it.
    #[test]
    fn a_held_condition_reads_over_pace_or_its_percent_from_the_yard_s_why() {
        assert_eq!(
            held_words("Claude's Weekly window is 38% used, the route asks under target 17% + 10"),
            "Weekly over pace"
        );
        assert_eq!(
            held_words("Claude's 5h window is 95% used, the route asks under 90"),
            "5h 95%"
        );
        assert_eq!(
            held_words("machine's load window is 82.2% used, the route asks under 80"),
            "machine load 82.2%"
        );
        assert_eq!(
            held_words(
                "its provider's Weekly Fable window is 91% used, the route asks under target 40%"
            ),
            "Weekly Fable over pace"
        );
        // Several failed comparisons: the first.
        assert_eq!(
            held_words(
                "Claude's Weekly window is 57% used, the route asks under target 37.9% + 10; \
                 machine's load window is 82% used, the route asks under 80"
            ),
            "Weekly over pace"
        );
        // Anything else is the yard's own words.
        for why in [
            "Weekly 95% but resets in 20m",
            "the machine's report failed: timeout",
            "Claude's report does not say how far the 5h window is used",
            "",
        ] {
            assert_eq!(held_words(why), why);
        }
    }

    /// A link's tooltip is its condition as typed and the yard's why after
    /// `now:`; a link that takes has no why, and one with neither no tip.
    #[test]
    fn a_link_s_tooltip_holds_the_raw_condition_and_now() {
        assert_eq!(
            link_tip(
                "Weekly<target+10",
                "Claude's Weekly window is 57% used, the route asks under target 37.9% + 10"
            ),
            Some((
                "Weekly<target+10".to_string(),
                "now: Claude's Weekly window is 57% used, the route asks under target 37.9% + 10"
                    .to_string()
            ))
        );
        assert_eq!(
            link_tip("5h<90", ""),
            Some(("5h<90".to_string(), String::new()))
        );
        assert_eq!(
            link_tip("", "the limits of builders were not known"),
            Some((
                String::new(),
                "now: the limits of builders were not known".to_string()
            ))
        );
        assert_eq!(link_tip("", ""), None);
    }

    /// Who takes a plain task: the first route of the stage that takes one of
    /// the operator's, by its `now`: the group of the link that takes, not
    /// known where it ends at a link the yard cannot judge, waits where it ends at
    /// its wait or runs out; no route where none takes one, and nothing
    /// where the yard says nothing of now.
    #[test]
    fn the_head_says_who_takes_a_plain_task_from_the_plain_route_s_now() {
        let urgent = Route {
            bead_priority: Some(0),
            now: vec![now("opus-builders", "takes", "")],
            ..route("r-1", "new", "opus-builders")
        };
        let plain = |links: Vec<LinkNow>| Route {
            otherwise: vec![link("muse-builders", "")],
            now: links,
            ..route("r-10", "new", "builders")
        };
        let held = now(
            "builders",
            "held",
            "Claude's Weekly window is 57% used, the route asks under target 37.9% + 10",
        );
        let waits = plain(vec![
            held.clone(),
            now("muse-builders", "paused", ""),
            now(WAIT, "waits", ""),
        ]);
        assert_eq!(
            plain_task(&[&urgent, &waits], "jo"),
            Some((PlainTask::Waits, false))
        );
        assert_eq!(
            PlainTask::Waits.words(false),
            "the operator's plain tasks wait"
        );
        assert_eq!(PlainTask::Waits.lamp(), Lamp::Next);
        // A chain that runs out with none taking waits too.
        let ran_out = plain(vec![held.clone(), now("muse-builders", "paused", "")]);
        assert_eq!(
            plain_task(&[&ran_out], "jo"),
            Some((PlainTask::Waits, false))
        );
        let takes = plain(vec![now("builders", "takes", "")]);
        let (answer, everyones) = plain_task(&[&urgent, &takes], "jo").unwrap();
        assert_eq!(answer, PlainTask::Takes("builders".into()));
        assert_eq!(
            answer.words(everyones),
            "the operator's plain tasks go to builders"
        );
        assert_eq!(answer.lamp(), Lamp::Ok);
        let unknown = plain(vec![now(
            "builders",
            "unknown",
            "the limits of builders were not known",
        )]);
        let (answer, everyones) = plain_task(&[&unknown], "jo").unwrap();
        assert_eq!(
            (answer.words(everyones).as_str(), answer.lamp()),
            (
                "who takes the operator's plain tasks is not known",
                Lamp::Off
            )
        );
        // The first plain route is the one the yard picks.
        assert_eq!(
            plain_task(&[&takes, &waits], "jo"),
            Some((PlainTask::Takes("builders".into()), false))
        );
        let (answer, everyones) = plain_task(&[&urgent], "jo").unwrap();
        assert_eq!(
            (answer.words(everyones).as_str(), answer.lamp()),
            ("no route takes the operator's plain tasks", Lamp::Off)
        );
        // A yard from before `now`: no answer at all.
        let old = route("r-old", "new", "builders");
        assert_eq!(plain_task(&[&old], "jo"), None);
        // A route of every person's says so; one of another's alone takes none
        // of the operator's; and what the yard says of a template, which is no
        // group, is no verdict.
        let of = |who: &str, group: &str| Route {
            originator: Some(who.into()),
            now: vec![now(group, "takes", "")],
            ..route("r-of", "new", group)
        };
        assert_eq!(
            stage_words(&[&of("any", "builders")], "jo"),
            "1 route, everyone's plain tasks go to builders"
        );
        assert_eq!(
            stage_words(&[&of("sam", "builders")], "jo"),
            "1 route, no route takes the operator's plain tasks"
        );
        let template = of("any", "{depot}-builders");
        assert_eq!(
            stage_words(&[&template], "jo"),
            "1 route, everyone's plain tasks go to each depot's own group"
        );
        assert_eq!(ladder(&template, &Utc::now())[0].state, LinkState::Unread);
        // One that names the operator takes theirs, and one for tasks or for P2
        // takes a plain task as well; the yard says so of each.
        assert_eq!(
            stage_words(&[&of("jo", "builders")], "jo"),
            "1 route, the operator's plain tasks go to builders"
        );
        let of_type = |bead_type: &str, urgent: i64| Route {
            bead_type: Some(bead_type.into()),
            bead_priority: Some(urgent),
            ..of("any", "builders")
        };
        let taken = Some((PlainTask::Takes("builders".into()), true));
        assert_eq!(plain_task(&[&of_type("task", 2)], "jo"), taken);
        for other in [of_type("bug", 2), of_type("task", 1)] {
            let none = Some((PlainTask::NoRoute, false));
            assert_eq!(plain_task(&[&other], "jo"), none);
        }
        assert_eq!(plain_task(&[], "jo"), None);
    }

    /// A menu at the pointer keeps its point while it is the one open, and
    /// no other menu takes it over.
    #[test]
    fn a_menu_s_point_is_kept_for_the_menu_it_was_left_for_alone() {
        let at = gpui::point(px(320.), px(240.5));
        // The right press's own menu, in the frame that builds it and in
        // those that follow.
        assert_eq!(point_kept(Some(at), Some("group builders"), None), Some(at));
        assert_eq!(
            point_kept(Some(at), Some("group builders"), Some("group builders")),
            Some(at)
        );
        // Another menu took its place, from its own dots: it hangs there.
        assert_eq!(
            point_kept(Some(at), Some("group reviewers"), Some("group builders")),
            None
        );
        // None is open: whatever shut it, the point goes with it.
        assert_eq!(point_kept(Some(at), None, Some("group builders")), None);
        assert_eq!(point_kept(Some(at), None, None), None);
        // No right press left one.
        assert_eq!(point_kept(None, Some("group builders"), None), None);
        assert_eq!(
            point_kept(None, Some("group builders"), Some("group builders")),
            None
        );
    }

    /// A route's menu opens Agent groups at the first of its groups that
    /// band draws, and copies the yard's list of its routes.
    #[test]
    fn a_route_s_menu_shows_its_group_and_copies_the_yard_s_list() {
        let agents = vec!["builders".to_string(), "muse-builders".to_string()];
        let chain = Route {
            otherwise: vec![link("builders", ""), link("muse-builders", "")],
            ..route("r-1", "new", "elders")
        };
        assert_eq!(route_group(&chain, &agents), "builders");
        assert_eq!(route_group(&route("r-2", "new", "ghost"), &agents), "ghost");
        // yardr has no `--stage` there, and refuses a flag it does not know.
        assert_eq!(ROUTES_COMMAND, "yardr route list");
        assert_eq!(
            route_menu_items().map(|(word, label, _, separated)| (word, label, separated)),
            [
                ("group", "Show Group", false),
                ("copy", "Copy Command", false),
                ("edit", "Edit Links\u{2026}", false),
                ("delete", "Delete Route\u{2026}", true)
            ]
        );
        assert_eq!(route_menu_items()[0].2, "G");
        // The Takes column holds the stage's longest words where they need
        // more than its least, and no more than its most.
        let width = takes_column(10);
        assert_eq!(width, TAKES_LEAST);
        let width = takes_column(30);
        assert!(width > TAKES_LEAST && width < TAKES_MOST, "{width}");
        assert_eq!(takes_column(80), TAKES_MOST);
    }

    /// With no key hint bar the foot still says that a group's last save
    /// can be taken back: the group it changed, as the bar named it, and
    /// the key after the words, on a Mac and elsewhere.
    #[test]
    fn the_foot_says_which_group_s_save_can_be_taken_back_and_by_which_key() {
        assert_eq!(
            group_undo_line("builders", "\u{2318}Z"),
            "The change to builders can be taken back with \u{2318}Z"
        );
        assert_eq!(
            group_undo_line("gpt-reviewers", "Ctrl+Z"),
            "The change to gpt-reviewers can be taken back with Ctrl+Z"
        );
        for (mac, key) in [(true, "\u{2318}Z"), (false, "Ctrl+Z")] {
            assert!(group_undo_line("builders", &spell(UNDO_KEY, mac)).ends_with(key));
        }
    }

    /// A save sends the changed settings alone, each held to the value read
    /// (a key that was not set left out of `expect`), and is weighty where
    /// more than an effort alone or a limit alone changes; its undo is the
    /// same from the yard's answer the other way round.
    #[test]
    fn a_save_sends_what_changed_held_to_what_was_read_and_weighs_more_than_an_effort_or_a_limit() {
        let read = Settings {
            model: "opus".into(),
            effort: String::new(),
            login_for: "sam".into(),
            limit: 2,
        };
        let with = |change: &dyn Fn(&mut Settings)| {
            let mut now = read.clone();
            change(&mut now);
            group_edit(&read, &now)
        };
        // Nothing changed, or only space typed round a value.
        assert_eq!(with(&|_| {}), None);
        assert_eq!(with(&|now| now.model = " opus ".into()), None);
        // A model: set, over the one read, weighed.
        let edit = with(&|now| now.model = "sonnet".into()).unwrap();
        assert_eq!(edit.set, vec![("model", "sonnet".to_string())]);
        assert!(edit.unset.is_empty() && edit.limit.is_none());
        assert_eq!(edit.expect, serde_json::json!({"model": "opus"}));
        assert!(edit.weighed);
        // An effort alone, that was not set: no expect for it, unweighed.
        let edit = with(&|now| now.effort = "high".into()).unwrap();
        assert_eq!(edit.set, vec![("effort", "high".to_string())]);
        assert_eq!(edit.expect, serde_json::json!({}));
        assert!(!edit.weighed);
        // A limit alone: unweighed.
        let edit = with(&|now| now.limit = 3).unwrap();
        assert_eq!((edit.limit, edit.weighed), (Some(3), false));
        assert_eq!(edit.expect, serde_json::json!({"limit": 2}));
        // An effort and a limit together are more than either alone.
        let edit = with(&|now| {
            now.effort = "high".into();
            now.limit = 3;
        })
        .unwrap();
        assert!(edit.weighed);
        // The login back to the yard's own: unset, over the user read.
        let edit = with(&|now| now.login_for = String::new()).unwrap();
        assert_eq!(edit.unset, vec!["login_for"]);
        assert_eq!(edit.expect, serde_json::json!({"login_for": "sam"}));
        assert!(edit.weighed);
        // The undo of a model and a limit saved: the `was` values over the
        // `is` ones, the key the save added unset.
        let was = Group {
            limit: 2,
            ..herdr("builders", "claude", "", "roles/builder.md", 2)
        };
        let is = Group {
            limit: 3,
            ..herdr("builders", "claude", "sonnet", "roles/builder.md", 3)
        };
        let undo = undo_edit(&GroupChange { was, is }).unwrap();
        assert_eq!(undo.unset, vec!["model"]);
        assert_eq!(undo.limit, Some(2));
        assert_eq!(
            undo.expect,
            serde_json::json!({"model": "sonnet", "limit": 3})
        );
        assert!(undo.weighed);
    }

    /// The panel's foot says each changed setting as it was and as it is,
    /// in words for a key that names none; the pickers offer the default
    /// first and keep the group's own value where the list lacks it.
    /// The Effort picker offers the levels of the group's kind after the
    /// harness's default, the group's own first where they lack it; a kind
    /// that takes no effort has none, and one not known here has no list.
    #[test]
    fn the_effort_picker_offers_the_levels_of_the_kind() {
        let claude = effort_levels("claude").unwrap();
        assert_eq!(
            effort_choices("", claude),
            ["", "low", "medium", "high", "xhigh", "max"]
        );
        assert_eq!(effort_choices("turbo", claude)[..2], ["", "turbo"]);
        assert!(effort_levels("codex").unwrap().contains(&"ultra"));
        assert!(effort_levels("muse").unwrap().contains(&"minimal"));
        assert_eq!(effort_levels("pi"), Some(&[][..]));
        assert_eq!(effort_choices("", effort_levels("pi").unwrap()), [""]);
        assert_eq!(effort_levels("mystery"), None);
    }

    #[test]
    fn the_edit_panel_lists_what_changed_and_offers_the_default_and_the_listed() {
        let read = Settings {
            model: String::new(),
            effort: "high".into(),
            login_for: String::new(),
            limit: 1,
        };
        let now = Settings {
            model: "opus".into(),
            effort: String::new(),
            login_for: "sam".into(),
            limit: 2,
        };
        assert_eq!(
            edit_rows(&read, &now),
            vec![
                ("Model", "harness default".to_string(), "opus".to_string()),
                ("Effort", "high".to_string(), "harness default".to_string()),
                ("Login", "the yard's own".to_string(), "sam".to_string()),
                ("# Agents", "1".to_string(), "2".to_string()),
            ]
        );
        assert!(edit_rows(&read, &read).is_empty());
        let listed = vec!["fable".to_string(), "opus".to_string()];
        assert_eq!(model_choices("opus", &listed), vec!["", "fable", "opus"]);
        assert_eq!(
            model_choices("o3", &listed),
            vec!["", "o3", "fable", "opus"]
        );
        assert_eq!(login_choices("", &["jo".to_string()]), vec!["", "jo"]);
        // A refusal is the yard's words, in red; a call with no answer may
        // or may not have saved.
        let refused = crate::api::Error::Refused {
            code: "error".into(),
            message: "moved".into(),
        };
        assert_eq!(
            save_failed_words(&refused, "the group"),
            ("moved".to_string(), true)
        );
        let unsure = save_failed_words(
            &crate::api::Error::Slow {
                idempotent: false,
                sent: true,
            },
            "the group",
        );
        assert!(!unsure.1 && unsure.0.contains("may or may not have saved"));
        // The edge's no answer comes as a `Refused`, but it sent the call and
        // heard nothing back: it says what a timeout does, with the edge's
        // words in front. Away and busy were answered before anything was
        // sent, and a connect that gave up sent nothing, so those stay red
        // with their own words.
        let no_answer = save_failed_words(
            &crate::api::Error::Refused {
                code: "no_answer".into(),
                message: "the yard did not answer".into(),
            },
            "the group",
        );
        assert!(!no_answer.1);
        assert!(no_answer.0.starts_with("the yard did not answer: "));
        assert!(no_answer.0.contains("may or may not have saved"));
        for (code, message) in [("away", "the yard is away"), ("busy", "the link is busy")] {
            let edge = crate::api::Error::Refused {
                code: code.into(),
                message: message.into(),
            };
            assert_eq!(
                save_failed_words(&edge, "the group"),
                (message.to_string(), true)
            );
        }
        let unsent = crate::api::Error::Slow {
            idempotent: false,
            sent: false,
        };
        assert_eq!(
            save_failed_words(&unsent, "the group"),
            (unsent.to_string(), true)
        );
    }
}
