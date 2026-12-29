//! The open yard's Config, from the menu at its chip: its providers, its
//! agent groups and its default routes, each read as full-width bands, one
//! under another, in a list column of the entries the window can use and
//! the chosen entry's pane beside it, as Decide's panes stand beside its
//! list. The chip and Config's row in the menu carry a dot where something
//! needs the person. The view is configuration, not a mode of
//! work: a group switch changes its limit, and Connection edits this
//! machine's web view and run base settings for the open yard.
//!
//! "Providers" is the page of [`super::providers`]; "Agent groups" and
//! "Routing" are this module's. A band is [`piece_band`]: the piece's name,
//! its fields each read as a small caption over its value, and at its right
//! end, empty here, the room a later bead puts its ⋯ and Edit in. "Agent
//! groups" has one band for each group the yard's `Groups` call answers that
//! an agent runs in (runner `herdr`), in the store's order, then a short
//! "Crew" section from `Providers`. "Routing" has the yard defaults of
//! `Routes` (the routes with no depot) that name an agent group, by stage in
//! the order `Flows` serves its stages: the stages are rows under the entry
//! in the list column, and the page is the one picked, each route a band
//! whose links are read left to right, each saying what the yard says it
//! would do with a bead now (`Routes`' `now`), and the head says who takes a
//! plain task. The rules are plain functions of the reads, tested with no
//! screen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Display;
use std::rc::Rc;

use chrono::{DateTime, TimeZone, Utc};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, ClipboardItem, Context, DismissEvent, Div, Entity,
    FocusHandle, Focusable, FontWeight, MouseDownEvent, Pixels, Rgba, SharedString, Stateful,
    Subscription, WeakEntity, Window, canvas, deferred, div, font, prelude::*, px, rems,
};
use gpui_kit::base::actions::SelectDown;
use gpui_kit::base::{Align, Placement, Positioner};
use gpui_kit::component::{
    ActiveTheme, Disableable, IconName, Selectable, Side, Sizable, ThemeStyled, WindowExt as _,
    button::{Button, ButtonVariants},
    dialog::DialogEntrance,
    input::{InputEvent, InputState},
    kbd::Kbd,
    menu::{PopupMenu, PopupMenuItem},
    switch::Switch,
    tag::Tag,
    tooltip::Tooltip,
};

use super::Footplate;
use super::accounts::{self, accounts_count, accounts_least, accounts_page, most_windows};
use super::chrome::row_shell;
use super::crewrun::{
    Models, OTHER_MODEL, Offer, ask_model, efforts_for, keeps_effort, list_line, model_field,
    models_for, models_shown, row_name, typed_model,
};
use super::harnesses::{
    HARNESS_LEAST, Sections, bar_keys as harness_bar_keys, harnesses_count, told,
};
use super::keys::SECONDARY;
use super::metrics::{RADIUS_CARD, RAIL_DOT, ROW_LAMP, ROW_LAMP_GAP, SUB_ROW_INDENT, ledger_fits};
use super::providers::{
    ASKING, DEFAULT_MODEL, LAMP_GAP, Lamp, LampCounts, Next, PANE_HEAD, PageActs, Use,
    account_words, blocks, counted, crew, crew_accounts, group_account, kind_fix, label, lamp,
    meta_line, provider_menu_entries, providers_available, quiet, when,
};
use super::state::Left;
use super::ui::{Choice, Picker, input as kit_input, select as kit_select, text_measured};
use super::yard::{YardEntry, step};
use crate::api::{
    Account, FlowDepot, Group, GroupChange, LinkNow, ListFor, ProviderKind, ProviderStatus,
    Providers, Route, WAIT,
};
use crate::model::{self, Model, Need, StepCard};
use crate::select;
use crate::settings::Section;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_TITLE, mix};

/// What a group's prompt says where it names none.
const NO_PROMPT: &str = "none";

/// What the Agent groups entry says of a yard with no agent group.
const NO_GROUPS: &str = "This yard has no agent groups yet";

/// What the Routing entry says of a yard with no default route.
const NO_ROUTES: &str = "This yard has no default routes yet";

/// The heading over the crew members, who run a harness and are no group's.
const CREW: &str = "Crew";

/// The runner of a group whose sessions an agent runs in: the groups the
/// Agent groups entry lists. A script's (`exec`), a person's (`manual`) and
/// a peer's are not listed there.
pub(crate) const AGENT_RUNNER: &str = "herdr";

/// The gap between a band's cells, in pixels: 2 below the design's 14 to
/// keep the longest group name whole at the comparison window's width.
pub(crate) const BAND_GAP: f32 = 12.;

/// A field's caption over its value, in rems: the design's 11 pixels, a
/// step under the meta size, so that it is read as the value's label. The
/// lines of a band's text are the design's too, in rems (14 for a caption,
/// 17 for a value, 18 for a name): gpui's own is taller, and a band of two
/// lines would stand higher than the design's.
pub(crate) const CAPTION: f32 = 11. / 16.;
pub(crate) const CAPTION_LINE: f32 = 14. / 16.;
pub(crate) const VALUE_LINE: f32 = 17. / 16.;
pub(crate) const NAME_LINE: f32 = 18. / 16.;

/// The room at a band's right end, in rems: an agent group's ⋯ and its
/// switch with the gap between them (28, 10 and the kit's small switch, 28).
/// A band that has neither (a crew member's) keeps it empty, so that its
/// columns stand where a group's do.
const BAND_END: f32 = (DOTS + END_GAP + SWITCH_WIDE) / 16.;

/// A band's ⋯ room, in pixels, and the gap between it and the switch.
const DOTS: f32 = 28.;
const END_GAP: f32 = 10.;

/// A band's switch width, in pixels: the kit's small `Switch` (28 by 16).
const SWITCH_WIDE: f32 = 28.;

/// A group's band, in pixels: its face at least this high inside its edge,
/// with this much above and under its line, and the gap between two bands
/// (look.md's 48 high with 6 between).
pub(crate) const GROUP_FACE: f32 = 46.;
const GROUP_PAD: f32 = 0.;
pub(crate) const BANDS_GAP: f32 = 6.;

/// The least name column of the Agent groups page, in rems: the frame's
/// lamp and name cells (26 and 196 pixels) less the 4 pixels more of left
/// padding than the frame's band has and the 12 of the gap after the
/// column, so that its columns stand where the frame's do while the band
/// has the room.
const GROUP_NAMES: f32 = (26. + 196. - 16.) / 16.;

/// The popover a refused pull opens at the switch, and the menu of a ⋯, in
/// pixels: the popover's width, and how far under its control each hangs,
/// clear of the notch.
pub(crate) const WHY_WIDE: f32 = 290.;
const HANG: f32 = 10.;

/// The key hint bar at the page's foot, in pixels (look.md's 32).
pub(crate) const FOOT_HIGH: f32 = 32.;

/// The columns of a band's fields, in order, each by the label that names
/// it and its width in rems. Every value is typed as the yard has it, in the
/// code face at one size, so that the values of a band stand on one baseline.
/// The widths are the page's, the same for every band, sized to leave the
/// longest group name its room at the 1200 window; a longer field value
/// ends in gpui's ellipsis and keeps its whole under the pointer.
const COLUMNS: Columns = &[
    ("Harness", 5.75),
    (ACCOUNT, 14.),
    ("Model", 9.),
    ("Prompt", 7.5),
];

/// The columns at a yard that tells no accounts: none stands empty for them,
/// and the model has the room.
const COLUMNS_BARE: Columns = &[("Harness", 5.75), ("Model", 13.25), ("Prompt", 7.5)];

/// Each column's label and its width in rems.
type Columns = &'static [(&'static str, f32)];

/// The columns of the page's bands, by whether the yard tells its accounts.
fn columns(providers: Option<&Providers>) -> Columns {
    match providers.is_some_and(|providers| !providers.accounts().is_empty()) {
        true => COLUMNS,
        false => COLUMNS_BARE,
    }
}

/// The label of what a group or a crew member runs on.
const ACCOUNT: &str = "Account";

/// A manual group's members stand over the model's and the prompt's
/// columns, which a manual group has none of.
const MEMBERS: &str = "Members";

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

/// The Account field of a band that runs on `accounts`, the first shown and
/// the rest under the pointer; none where the yard names none.
fn account_field(accounts: &[&Account]) -> Option<Field> {
    let whole = |account: &Account| match account.unknown.is_empty() {
        true => account_words(account),
        false => format!("{}: {}", account_words(account), account.unknown),
    };
    let (shown, others) = accounts.split_first()?;
    let mut lines = vec![whole(shown)];
    lines.extend(others.iter().map(|other| format!("also {}", whole(other))));
    Some(Field {
        label: ACCOUNT,
        value: account_words(shown),
        tooltip: Some(lines.join("\n")),
    })
}

/// What stands under the account in Edit: who set it, or why it cannot be
/// told.
fn account_set(account: &Account) -> &str {
    match account.way.as_str() {
        _ if !account.unknown.is_empty() => &account.unknown,
        "env_file" => "set by its env file",
        _ => YARD_LOGIN,
    }
}

/// What Config's row says under the pointer: its name with its key, and how
/// many kinds need the person where any do; where the yard is away, that
/// in the modes' tiles' words, after its name, since it still opens.
pub(crate) fn tip(live: bool, needing: usize) -> String {
    let named = format!("Config ({SECONDARY}+shift+y)");
    match (live, needing) {
        (false, _) => format!("{named}: the yard is away"),
        (true, 0) => named,
        (true, 1) => format!("{named}: 1 needs you"),
        (true, n) => format!("{named}: {n} need you"),
    }
}

/// Whether Config's row and the chip carry their dot: a kind needs the person and the yard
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
/// use and how many things need the person.
pub(crate) fn providers_count(in_use: usize, needing: usize) -> String {
    let used = match in_use {
        0 => "none in use".to_string(),
        n => format!("{n} in use"),
    };
    match needing {
        0 => used,
        1 => format!("{used} \u{b7} 1 needs you"),
        n => format!("{used} \u{b7} {n} need you"),
    }
}

/// The line under the Agent groups entry's name: how many groups, and how
/// many of them are paused.
pub(crate) fn groups_count(groups: usize, paused: usize) -> String {
    match (groups, paused) {
        (0, _) => "none".to_string(),
        (n, 0) => counted(n, "group", "groups"),
        (n, p) => format!("{} \u{b7} {p} paused", counted(n, "group", "groups")),
    }
}

/// The line under the Routing entry's name, and the one pill of its head:
/// the yard's own routes, the ones every depot without its own follows.
pub(crate) fn routes_count(routes: usize) -> String {
    match routes {
        0 => "the yard default \u{b7} none".to_string(),
        n => format!("the yard default \u{b7} {}", counted(n, "route", "routes")),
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

/// The command the menu's Copy command puts on the clipboard. The name is
/// the yard's text and the command is pasted into a shell, so a name with
/// anything but letters, digits and `._-` is single-quoted (and one that
/// begins with `-` is, so it is never taken as a flag).
pub(crate) fn group_command(name: &str) -> String {
    format!("yardr group show {}", shell_word(name))
}

/// A name of the yard's as a word of a command pasted into a shell: as it
/// is where it has nothing but letters, digits and `._-` (and does not
/// begin with `-`, so it is never taken as a flag), else single-quoted.
fn shell_word(name: &str) -> String {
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
fn group_kind<'a>(group: &Group, providers: &'a Providers) -> Option<&'a ProviderKind> {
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
/// to.
pub(crate) fn menu_items() -> [(&'static str, &'static str, String); 2] {
    let copy = match cfg!(target_os = "macos") {
        true => "\u{2318}C".to_string(),
        false => "Ctrl+C".to_string(),
    };
    [
        ("edit", "Edit\u{2026}", EDIT_KEY.to_string()),
        ("copy", "Copy command", copy),
    ]
}

/// The key that opens a band's Edit, as its menu and the key hint bar
/// write it.
pub(crate) const EDIT_KEY: &str = "\u{23ce}";

/// The key that undoes the last save of a group's settings, as the key hint
/// bar writes it: ⌘Z on macOS, Ctrl+Z elsewhere.
pub(crate) fn undo_key() -> &'static str {
    match cfg!(target_os = "macos") {
        true => "\u{2318}Z",
        false => "Ctrl+Z",
    }
}

/// What the Edit panel's foot says over Save where the change is weighty:
/// more than an effort alone or a limit alone changes what each session of
/// the group runs, which the save is sent `weighed` for.
pub(crate) const WEIGHT_LINE: &str = "code: changes what each session the group starts runs";

/// What a group's model, or its effort, is called where it names none: its
/// harness's own applies.
pub(crate) const HARNESS_DEFAULT: &str = "harness default";

/// Who set an account that no env file of the group carries.
const YARD_LOGIN: &str = "the yard's own";

/// The settings of a group the Edit panel changes, as read or as edited:
/// each config key empty where the group names none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    pub model: String,
    pub effort: String,
    pub limit: i64,
}

impl Settings {
    pub fn of(group: &Group) -> Settings {
        Settings {
            model: group.config.model.clone(),
            effort: group.config.effort.clone(),
            limit: group.limit,
        }
    }

    /// The config keys, by the name the yard writes them under.
    fn keys(&self) -> [(&'static str, &str); 2] {
        [
            ("model", self.model.as_str()),
            ("effort", self.effort.as_str()),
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
fn setting_words(value: &str) -> String {
    match value.trim() {
        "" => HARNESS_DEFAULT.to_string(),
        value => value.to_string(),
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
                _ => "Effort",
            };
            (label, setting_words(was), setting_words(is))
        })
        .collect();
    if read.limit != now.limit {
        rows.push(("At once", read.limit.to_string(), now.limit.to_string()));
    }
    rows
}

/// What the Model picker offers: the harness's default, then the models
/// `listed` (what its agent lists, or what its harness file offers where it
/// lists none), with the group's own first where the list lacks it.
pub(crate) fn model_choices(current: &str, listed: &[String]) -> Vec<String> {
    let mut choices = vec![String::new()];
    if !current.is_empty() && !listed.iter().any(|model| model == current) {
        choices.push(current.to_string());
    }
    choices.extend(listed.iter().cloned());
    choices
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
fn send_edit(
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

/// One of the Edit panel's pickers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    Model,
    /// At a yard that keeps lists of models, which say what each takes; at
    /// an older one the effort is typed.
    Effort,
}

/// The pickers, in the order the panel has them.
const EDIT_PICKS: [Pick; 2] = [Pick::Model, Pick::Effort];

impl Pick {
    /// Its field's selector, which its rows' selectors start with.
    fn field(self) -> &'static str {
        match self {
            Pick::Model => "agents edit model",
            Pick::Effort => "agents edit effort",
        }
    }
}

/// A group's Edit panel while it stands: the group, its settings as read
/// when it opened (what the save is held to) and as edited so far (the
/// effort is the window's field, [`GroupFields`]'s), whether the save is
/// with the yard, and what the foot says of the last save that did not go,
/// in red where the yard refused it. `open_asked` is a picker whose list is
/// to open once the panel is drawn: the shot's, which has no pointer.
#[derive(Debug, Clone)]
pub(crate) struct GroupDraft {
    /// Distinguishes this open from a later edit of the same group, whose
    /// draft a pending save must not close or mark as refused.
    pub generation: u64,
    pub group: String,
    pub read: Settings,
    pub now: Settings,
    pub prompt: String,
    pub open_asked: Option<Pick>,
    /// Whether a model's id is typed, in a field in its Select's place.
    pub typing: bool,
    pub sending: bool,
    pub said: Option<(String, bool)>,
}

/// One choice of a picker of the Edit panel, as [`Choice`] lists it: the
/// value the setting takes (empty for the harness's own), the words its row
/// and its field say, and the selector its row is found by in a test
/// (`agents edit model pick <value>`, `pick default` for the empty one).
fn group_choice(pick: Pick, value: &str, words: String) -> Choice {
    let selector = format!("{} pick {}", pick.field(), row_name(value));
    Choice::new(value, words, selector)
}

/// The same for a model or an effort, with what stands fainter beside it.
fn offered_choice(pick: Pick, offer: Offer) -> Choice {
    let choice = group_choice(pick, &offer.value, offer.words);
    match offer.note {
        Some(note) => choice.whole_note(note),
        None => choice,
    }
}

/// The Edit panel's controls that are the kit's and hold state of their
/// own: the Model and Effort Selects ([`Picker`]), the field the
/// effort is typed in at a yard that keeps no lists of models, the field the
/// id of a model that no list names is typed in, and
/// `synced`, the panel whose group's effort the field holds. They are made
/// once, when a panel is first drawn, since the kit makes its states with
/// a window.
pub(crate) struct GroupFields {
    pub model: Picker,
    pub level: Picker,
    pub effort: Entity<InputState>,
    pub model_id: Entity<InputState>,
    synced: Option<u64>,
}

/// One of the Edit panel's Selects: a pick sets its setting and hands the
/// keys back to the window, so that Enter saves and esc shuts the panel as
/// before the pick; `Other model…` has its id typed.
fn group_picker(
    pick: Pick,
    searchable: bool,
    window: &mut Window,
    cx: &mut Context<Footplate>,
) -> Picker {
    Picker::new(
        searchable,
        move |this, value, window, cx| {
            if value == OTHER_MODEL {
                return this.type_group_model(window, cx);
            }
            this.pick_setting(pick, value, cx);
            window.focus(&this.focus, cx);
        },
        window,
        cx,
    )
}

impl GroupFields {
    pub fn picker(&self, pick: Pick) -> &Picker {
        match pick {
            Pick::Model => &self.model,
            Pick::Effort => &self.level,
        }
    }

    fn picker_mut(&mut self, pick: Pick) -> &mut Picker {
        match pick {
            Pick::Model => &mut self.model,
            Pick::Effort => &mut self.level,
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

/// A group's fields as its band reads them, each a label and the value under
/// it: the harness; a herdr group's account, model and prompt, a manual
/// group's members. A script or a peer has its runner alone. How many
/// sessions it runs at once is its switch's tooltip.
pub(crate) fn group_fields(group: &Group, providers: Option<&Providers>) -> Vec<Field> {
    let herdr = group.runner == "herdr";
    let mut fields = vec![Field::new("Harness", harness_words(group, providers))];
    if herdr {
        let account = providers.and_then(|providers| group_account(providers, &group.name));
        fields.extend(account.and_then(|account| account_field(&[account])));
        fields.push(Field::new(
            "Model",
            match group.config.model.is_empty() {
                true => DEFAULT_MODEL.to_string(),
                false => group.config.model.clone(),
            },
        ));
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

/// Whether a route is one the Routing entry lists: a link of it names an
/// agent group. A name the yard's groups do not have, or groups not read
/// yet, count as an agent's, so that a route is left out only where every
/// group it names is known to be a script's, a person's or a peer's.
pub(crate) fn agent_route(route: &Route, groups: &[Group]) -> bool {
    route.links().any(|(name, _)| {
        name != WAIT
            && groups
                .iter()
                .find(|group| group.name == name)
                .is_none_or(agent_group)
    })
}

/// A crew member's fields: its harness, the accounts its sessions run on and
/// the model it asks for.
fn crew_fields(used: &Use<'_>, accounts: &[&Account]) -> Vec<Field> {
    let mut fields = vec![Field::new("Harness", label(used.kind))];
    fields.extend(account_field(accounts));
    fields.push(Field::new("Model", used.model_words()));
    fields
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

/// The routes the Routing entry lists, by stage ([`by_stage`]): the yard's
/// defaults that name an agent group ([`agent_route`]), but for a seat's,
/// which names a role and is no stage's.
pub(crate) fn routed(model: &Model) -> Vec<(&str, Vec<&Route>)> {
    let groups = model.groups().unwrap_or_default();
    by_stage(
        (model.routes().unwrap_or_default())
            .iter()
            .filter(|route| route.role.is_empty() && agent_route(route, groups)),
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
    if let Some(who) = (route.originator.as_deref()).filter(|who| !who.is_empty() && *who != "any")
    {
        parts.push(format!("originator {who}"));
    }
    match parts.is_empty() {
        true => ANY_BEAD.to_string(),
        false => parts.join(" \u{b7} "),
    }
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
                    (true, _) => LinkState::Unread,
                    (false, None) => LinkState::Quiet,
                    (false, Some(link)) => link_state(link, at),
                },
                why: judged.map_or("", |link| link.why.as_str()),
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
            LinkState::Takes => Some("takes now".to_string()),
            LinkState::Held(words) if words.is_empty() => Some("held".to_string()),
            LinkState::Held(words) => Some(format!("held \u{b7} {words}")),
            LinkState::Paused => Some("paused".to_string()),
            LinkState::UsedUp(until) if until.is_empty() => Some("used up".to_string()),
            LinkState::UsedUp(until) => Some(format!("used up until {until}")),
            LinkState::Unknown => Some("not known now".to_string()),
            LinkState::Quiet | LinkState::Unread => None,
        }
    }

    /// The link's lamp (the frame's T1: a lamp is state, and the only
    /// colour a link carries): green where it takes, red where it is held
    /// or used up, hollow where it is paused or not known, none where the
    /// yard does not judge it.
    pub fn lamp(&self) -> Option<Lamp> {
        match self {
            LinkState::Takes => Some(Lamp::Ok),
            LinkState::Held(_) | LinkState::UsedUp(_) => Some(Lamp::Failed),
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

/// What a route takes as its band says it: the yard's words, with a route
/// that sets nothing read as the drawing reads it.
pub(crate) fn takes_words(route: &Route) -> String {
    match filters_words(route) {
        words if words == ANY_BEAD => "a plain task".to_string(),
        words => words,
    }
}

/// Who takes a plain task in a stage now: the answer of the Routing page's
/// head (the frame's H4) and the lamp of the stage's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlainTask {
    /// The group of the link that takes it.
    Takes(String),
    /// The chain ends at a link the yard cannot judge.
    NotKnown,
    /// The chain ends at its `wait`, or runs out with none taking.
    Waits,
    /// No route of the stage sets no filter.
    NoRoute,
}

impl PlainTask {
    /// The head's pill.
    pub fn words(&self) -> String {
        match self {
            PlainTask::Takes(group) => format!("a plain task: \u{2192} {group}"),
            PlainTask::NotKnown => "a plain task: not known".to_string(),
            PlainTask::Waits => "a plain task: waits".to_string(),
            PlainTask::NoRoute => "a plain task: no route".to_string(),
        }
    }

    /// The pill's lamp and the stage row's: green where a group takes it,
    /// red where it waits, hollow where that is not known or no route
    /// takes it.
    pub fn lamp(&self) -> Lamp {
        match self {
            PlainTask::Takes(_) => Lamp::Ok,
            PlainTask::Waits => Lamp::Failed,
            PlainTask::NotKnown | PlainTask::NoRoute => Lamp::Off,
        }
    }
}

/// Who takes a plain task among a stage's `routes`, in the order the yard
/// tries them: the first route that sets no filter, as the yard picks it,
/// and what its `now` ends at. None where the yard says nothing of now (one
/// from before `now`), so that the head draws no pill.
pub(crate) fn plain_task(routes: &[&Route]) -> Option<PlainTask> {
    if routes.iter().all(|route| route.now.is_empty()) {
        return None;
    }
    let Some(route) = routes.iter().find(|route| filters_words(route) == ANY_BEAD) else {
        return Some(PlainTask::NoRoute);
    };
    if let Some(link) = route.now.iter().find(|link| link.state == "takes") {
        return Some(PlainTask::Takes(link.group.clone()));
    }
    match route.now.last().map(|link| link.state.as_str()) {
        None => None,
        Some("waits" | "held" | "paused" | "used_up") => Some(PlainTask::Waits),
        Some(_) => Some(PlainTask::NotKnown),
    }
}

/// The group a route's Show its group opens Agent groups at: the first of
/// its links that is one of `agents`, the bands Agent groups draws, else
/// its first group.
pub(crate) fn route_group<'a>(route: &'a Route, agents: &[String]) -> &'a str {
    route
        .links()
        .map(|(group, _)| group)
        .find(|group| agents.iter().any(|agent| agent == group))
        .unwrap_or(&route.group)
}

/// The command a route's Copy command puts on the clipboard: the stage's
/// routes as the yard lists them.
pub(crate) fn route_command(stage: &str) -> String {
    format!("yardr route list --stage {}", shell_word(stage))
}

/// The key a route's ⋯ menu is kept open by, among the Agents view's
/// menus.
pub(crate) fn route_menu_key(route: &str) -> String {
    format!("route {route}")
}

/// The route menu's items, each with its key and whether a separator
/// stands over it: Show its group and Copy command, then Edit links…,
/// which Enter opens on the route walked to, and over a separator Delete
/// route…, in red, whose popover asks first.
pub(crate) fn route_menu_items() -> [(&'static str, &'static str, String, bool); 4] {
    let copy = match cfg!(target_os = "macos") {
        true => "\u{2318}C".to_string(),
        false => "Ctrl+C".to_string(),
    };
    [
        ("group", "Show its group", "G".to_string(), false),
        ("copy", "Copy command", copy, false),
        ("edit", "Edit links\u{2026}", EDIT_KEY.to_string(), false),
        (
            "delete",
            "Delete route\u{2026}",
            super::route_edit::delete_key().to_string(),
            true,
        ),
    ]
}

/// How a band stands among the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    /// A piece in use: the raised ground.
    Plain,
    /// A piece that is paused or off: the raised ground, its words quiet
    /// (look.md: a paused or off band's words are faint).
    Quiet,
    /// A kind the yard can bring in and does not run: the window's ground
    /// inside a dashed edge.
    Spare,
}

/// A band's shell: full width, in the ground and edge its tone gives. The
/// face goes inside it, and under the face whatever the piece holds besides
/// (a route's ladder, the menu of a provider's row).
pub(crate) fn band_shell(selector: String, tone: Tone, palette: Palette) -> Div {
    let shell = div()
        .debug_selector(move || selector.clone())
        .relative()
        .flex_none()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(RADIUS_CARD))
        .border_1()
        .overflow_hidden();
    match tone {
        Tone::Plain => shell.bg(palette.raised).border_color(palette.line),
        Tone::Quiet => shell.bg(palette.raised).border_color(palette.line),
        Tone::Spare => shell.border_color(palette.strong).border_dashed(),
    }
}

/// One piece of the Agents view as a band: its name at the left, in the code
/// face, with its lamp before it where it has one and a line under it where
/// there is one, each field as a small caption over its value, and at the
/// right end what the piece offers, which a band that only reads leaves
/// empty. The fields stand in the page's columns ([`columns`]), and wrap to
/// a line of their own where the pane has no room for them in one.
pub(crate) struct Piece<'a> {
    /// What the band's debug selectors stand under.
    pub selector: String,
    /// The piece's name: a group's, a crew member's, a route's filters.
    pub name: &'a str,
    /// The name's column, the same in every band of the page and as wide
    /// as the page's longest name needs where the band has the room
    /// ([`name_column`]); none where the name has the band's width (a
    /// route's).
    pub width: Option<NameColumn>,
    pub lamp: Option<Lamp>,
    /// A line in quiet words under the name.
    pub under: Option<String>,
    pub tone: Tone,
    /// Each field's label and its value.
    pub fields: Vec<Field>,
    pub columns: Columns,
    /// The face's least height and the room over and under its line, in
    /// pixels.
    pub height: (f32, f32),
    pub right: Option<AnyElement>,
    /// The band's edge where it is not its tone's: the accent where the
    /// keys walked to it, red at half strength where its last act failed.
    pub edge: Option<gpui::Rgba>,
}

/// A page's name column: its width in rems (holding the longest name whole
/// where the band has the room, else the room left to it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NameColumn {
    pub width: f32,
}

/// The least name column, in rems: a lamp and a dozen chars.
const NAME_LEAST: f32 = 7.;

/// The name column of a page whose longest name is `longest` chars, each
/// `share` of a rem at a rem's size, in a band that leaves `room` rems for
/// it: the lamp and its gap, then the longest name whole, where that fits;
/// else the room (and no less than [`NAME_LEAST`]), where gpui's `truncate()`
/// ends a longer name in an ellipsis and the whole stands under the pointer.
/// A band that put a long name whole past its room would wrap its fields to
/// a line of their own, in every band of the page.
pub(crate) fn fit_names(longest: usize, share: f32, room: f32) -> NameColumn {
    let lamp = (ROW_LAMP + LAMP_GAP) / 16. + 0.25;
    let char_width = share * TYPE_LABEL;
    let whole = lamp + longest as f32 * char_width;
    let width = match whole <= room {
        true => whole,
        false => room.max(NAME_LEAST),
    };
    NameColumn { width }
}

/// The room a group's band leaves its name in a pane `pane` rems wide: what
/// the pane's sides, the band's own, its fields' columns, the gaps between
/// its parts and its right end do not take.
pub(crate) fn name_room(pane: f32, columns: Columns) -> f32 {
    let fields: f32 = columns.iter().map(|(_, width)| width).sum();
    pane - 3. - 30. / 16. - fields - (columns.len() + 1) as f32 * BAND_GAP / 16. - BAND_END
}

/// The name column of a page whose bands name `names` in a band with `room`
/// rems for it ([`fit_names`]): the code face's every char is as wide as
/// another, and the text system says how wide, so that the column is what
/// the face draws.
pub(crate) fn name_column<'a>(
    names: impl IntoIterator<Item = &'a str>,
    room: f32,
    mono: Option<&SharedString>,
    cx: &App,
) -> NameColumn {
    let longest = names
        .into_iter()
        .map(|name| name.chars().count())
        .max()
        .unwrap_or(0);
    fit_names(longest, mono_share(mono, cx), room)
}

/// A field of a band: its caption over its value, in a cell `width` rems
/// wide that ends a longer value in gpui's ellipsis with its whole behind
/// the pointer. Every value is in the code face at one size, on one baseline.
fn field_cell(
    selector: &str,
    field: Field,
    width: f32,
    ink: gpui::Rgba,
    mono: Option<&SharedString>,
    palette: Palette,
) -> AnyElement {
    let whole = field.tooltip.unwrap_or_else(|| field.value.clone());
    let label = field.label;
    let selector = format!("{selector} {}", label.to_lowercase());
    let value_selector = format!("{selector} value");
    let text = div()
        .debug_selector(move || value_selector.clone())
        .min_w_0()
        .truncate()
        .overflow_hidden()
        .text_color(ink)
        .text_size(rems(TYPE_CODE))
        .line_height(rems(VALUE_LINE))
        .when_some(mono.cloned(), |el, mono| el.font_family(mono))
        .child(text_measured(&format!("{selector} value"), field.value));
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .w(rems(width))
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(rems(CAPTION))
                .line_height(rems(CAPTION_LINE))
                .text_color(palette.faint)
                .whitespace_nowrap()
                .child(label.to_string()),
        )
        .child(text)
        .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
        .into_any_element()
}

/// Draws a piece as its band: the shell, with the face as its only child, so
/// that a piece that holds more (a route's ladder) goes under it.
pub(crate) fn piece_band(piece: Piece<'_>, mono: Option<&SharedString>, palette: Palette) -> Div {
    let ink = match piece.tone {
        Tone::Quiet | Tone::Spare => palette.faint,
        Tone::Plain => palette.text,
    };
    let selector = piece.selector.clone();
    let text_selector = format!("{selector} name text");
    let name = div()
        .debug_selector(move || text_selector.clone())
        .min_w_0()
        .truncate()
        .overflow_hidden()
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .text_size(rems(TYPE_LABEL))
        .line_height(rems(NAME_LINE))
        .when_some(mono.cloned(), |el, mono| el.font_family(mono))
        .child(piece.name.to_string());
    let whole = piece.name.to_string();
    let name_cell = div()
        .id(SharedString::from(format!("{selector} name")))
        .debug_selector({
            let selector = format!("{selector} name");
            move || selector.clone()
        })
        .flex()
        .items_center()
        .gap(px(LAMP_GAP))
        .map(|cell| match piece.width {
            Some(column) => cell.flex_none().w(rems(column.width)).max_w_full(),
            None => cell.flex_1().min_w_0(),
        })
        .children(piece.lamp.map(|state| lamp(state, palette)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(name)
                .children(piece.under.map(|words| {
                    let selector = format!("{selector} under");
                    div()
                        .debug_selector(move || selector.clone())
                        .text_size(rems(CAPTION))
                        .line_height(rems(CAPTION_LINE))
                        .whitespace_nowrap()
                        .text_color(palette.faint)
                        .child(words)
                })),
        )
        .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx));
    // The fields in their columns: one a band has none of is an empty cell
    // where another follows it, so that the next stands where it does in
    // every band, and the members of a manual group stand over the two
    // columns they take the place of.
    let mut fields = piece.fields;
    let mut take = |label: &str| {
        fields
            .iter()
            .position(|field| field.label == label)
            .map(|at| fields.remove(at))
    };
    let members = take(MEMBERS);
    let columns = piece.columns;
    let mut values: Vec<Option<Field>> = columns.iter().map(|(label, _)| take(label)).collect();
    debug_assert!(fields.is_empty(), "a field with no column: {fields:?}");
    let end = values
        .iter()
        .rposition(Option::is_some)
        .map_or(0, |at| at + 1)
        .max(if members.is_some() { columns.len() } else { 0 });
    let mut cells = Vec::new();
    let mut at = 0;
    while at < end {
        let (label, width) = columns[at];
        match (&members, values[at].take()) {
            (Some(words), _) if label == "Model" => {
                let (_, next) = columns[at + 1];
                cells.push(field_cell(
                    &selector,
                    words.clone(),
                    width + BAND_GAP / 16. + next,
                    ink,
                    mono,
                    palette,
                ));
                at += 2;
                continue;
            }
            (_, Some(field)) => cells.push(field_cell(&selector, field, width, ink, mono, palette)),
            (_, None) => cells.push(div().flex_none().w(rems(width)).into_any_element()),
        }
        at += 1;
    }
    let (least, pad) = piece.height;
    band_shell(selector, piece.tone, palette)
        .when_some(piece.edge, |shell, edge| shell.border_color(edge))
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_y_1()
                .pl(px(ROW_LAMP + ROW_LAMP_GAP))
                .pr_3()
                .py(px(pad))
                .min_h(px(least))
                // The gap after each cell is its own margin: gpui's layout
                // places the items of a wrapping row with no column gap and
                // still takes the gaps out of the right end's auto margin,
                // which then stood short of the band's edge.
                .child(name_cell.mr(px(BAND_GAP)))
                .children(
                    cells
                        .into_iter()
                        .map(|cell| div().flex_none().mr(px(BAND_GAP)).child(cell)),
                )
                .children(
                    piece
                        .right
                        .map(|right| div().flex_none().ml_auto().child(right)),
                ),
        )
}

/// The room a band that only reads keeps at its right end for the controls
/// that edit it ([`BAND_END`]).
fn end_room() -> AnyElement {
    div().flex_none().w(rems(BAND_END)).into_any_element()
}

/// A page's heading over its bands: a name in the section role, and what is
/// counted under it in quiet words.
fn heading(selector: String, name: &str, count: String, palette: Palette) -> Div {
    let head = div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(rems(TYPE_LABEL))
        .child(name.to_string());
    div()
        .debug_selector(move || selector.clone())
        .flex()
        .items_baseline()
        .gap_2p5()
        .child(head)
        .child(meta_line(count, palette))
}

/// What a page knows of the read it draws: whether it is out, whether any
/// answer came, why the last failed, and whether the yard has no such call.
struct Read<'a> {
    out: bool,
    read: bool,
    notice: Option<&'a str>,
    unserved: bool,
}

/// The quiet read lines that stand before a Groups result in the scroll:
/// `read_lines` adds the same rows before the bands do.
fn read_line_count(read: &Read<'_>) -> usize {
    if read.unserved {
        return 1;
    }
    usize::from(asking(read.out, read.read, read.notice.is_some()))
        + usize::from(read.notice.is_some())
}

/// The child index of a group row in the Groups page's tracked scroll.
pub(crate) fn group_scroll_item(model: &Model, name: &str) -> Option<usize> {
    let groups = model.groups()?;
    let group = groups
        .iter()
        .filter(|group| agent_group(group))
        .position(|group| group.name == name)?;
    let read = Read {
        out: model.groups_asking(),
        read: true,
        notice: model.groups_notice(),
        unserved: model.groups_unserved(),
    };
    Some(read_line_count(&read) + group)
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
        body = body.child(quiet("agents notice", notice.to_string(), palette).mb(px(extra_gap)));
    }
    body
}

impl Footplate {
    /// Whether the Yard view stands where the conversation is: it was
    /// opened, and a yard is open, every window's, answering or away. It is
    /// one yard's: it is shut when another is shown. Which entries it lists
    /// is [`Footplate::yard_entries`]'s.
    pub(crate) fn agents_shown(&self) -> bool {
        self.agents_open && self.yard_open()
    }

    /// Shows the Agents view where the conversation is, or what was open
    /// again, as its key does. Opening it asks the yard, which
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
        // What a page left of its last act goes with the view.
        self.next_provider_act();
        self.agents_band = None;
        self.harness_open = None;
        // One sheet stands at a time.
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

    /// Whether the Agent groups entry stands in the view: its keys walk its
    /// bands and pull their switches.
    pub(crate) fn agent_groups_shown(&self) -> bool {
        self.agents_shown() && self.yard_entry() == YardEntry::Groups
    }

    /// The names of the bands the keys walk, in the page's order.
    fn agent_group_names(&self) -> Vec<String> {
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
    /// menu's key and so the Harnesses ones, the routes of the stage shown on Routing, and none on
    /// Connection, which has no bands.
    fn walked_names(&self, entry: YardEntry) -> Vec<String> {
        match entry {
            YardEntry::Groups => self.agent_group_names(),
            YardEntry::Providers => (self.provider_band_acts().into_iter())
                .map(|band| band.key)
                .collect(),
            YardEntry::Harnesses => self.harness_keys(),
            YardEntry::Routing => self.route_ids(),
            YardEntry::AgentsYou
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => Vec::new(),
        }
    }

    /// The routes of the stage the Routing entry shows, by id, in the
    /// page's order: the bands its keys walk.
    pub(crate) fn route_ids(&self) -> Vec<String> {
        let Some(model) = self.model.as_ref() else {
            return Vec::new();
        };
        let stages = routed(model);
        let shown = shown_stage(&stages, self.agents_stage.as_deref());
        (stages.iter())
            .find(|(stage, _)| Some(*stage) == shown)
            .map(|(_, routes)| routes.iter().map(|route| route.id.clone()).collect())
            .unwrap_or_default()
    }

    /// The route walked to, or whose menu stands open, on Routing, with the
    /// stage it stands in.
    pub(crate) fn acted_route(&self) -> Option<(Route, String)> {
        if self.yard_entry() != YardEntry::Routing {
            return None;
        }
        let id = self.acted_band()?;
        let model = self.model.as_ref()?;
        let stages = routed(model);
        let shown = shown_stage(&stages, self.agents_stage.as_deref())?;
        let (stage, routes) = stages.iter().find(|(stage, _)| *stage == shown)?;
        let route = routes.iter().find(|route| route.id == id)?;
        Some(((*route).clone(), stage.to_string()))
    }

    /// ↑ and ↓ on Routing: the route before or after the one walked to,
    /// the first or the last where none is, and no further past either end.
    pub(crate) fn step_routes(&mut self, by: isize, cx: &mut Context<Self>) {
        self.next_act();
        let names = self.route_ids();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Some(band) = walk(&names, self.agents_band.as_deref(), by) {
            self.agents_band = Some(band.to_string());
        }
        cx.notify();
    }

    /// Whether the arrows walk the Routing entry's routes: it shows.
    pub(crate) fn routes_walked(&self) -> bool {
        self.agents_shown() && self.yard_entry() == YardEntry::Routing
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

    /// Copy command on a route: `yardr route list --stage <stage>` on the
    /// clipboard.
    pub(crate) fn copy_route_command(&mut self, stage: &str, cx: &mut Context<Self>) {
        self.next_act();
        cx.write_to_clipboard(ClipboardItem::new_string(route_command(stage)));
        cx.notify();
    }

    /// Agent groups, standing at the band of the group `name`, walked to
    /// and scrolled into view: Show its groups on a provider and Show its
    /// group on a route.
    pub(crate) fn show_group(&mut self, name: &str, cx: &mut Context<Self>) {
        self.next_act();
        self.agents_entry = YardEntry::Groups;
        self.agents_band = Some(name.to_string());
        self.agents_group_scroll_to = Some(name.to_string());
        if let Some(index) = (self.model.as_ref()).and_then(|model| group_scroll_item(model, name))
        {
            self.agents_group_scroll_to = None;
            self.agents_groups_scroll.scroll_to_top_of_item(index);
        }
        cx.notify();
    }

    /// Tab and shift-tab in the view: on Agent groups and Providers the next
    /// or the previous band ([`walk`]), and past its first or last band, or
    /// on Routing, the next or the previous entry, round the ends. Arriving
    /// on an entry with bands the walk stands on its first band, or its last
    /// coming back.
    pub(crate) fn step_agents(&mut self, by: isize, cx: &mut Context<Self>) {
        // Tab stays in an open Edit panel: the walk would shut it.
        if self.agents_editing.is_some() {
            return;
        }
        self.leave_main(cx);
        self.next_act();
        let names = self.walked_names(self.yard_entry());
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Some(band) = walk(&names, self.agents_band.as_deref(), by) {
            self.agents_band = Some(band.to_string());
            cx.notify();
            return;
        }
        self.agents_entry = step(&self.yard_entries(), self.yard_entry(), by.signum());
        let names = self.walked_names(self.yard_entry());
        self.agents_band = match by < 0 {
            false => names.first().cloned(),
            true => names.last().cloned(),
        };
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
                    .and_then(|key| key.strip_prefix("route "))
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
            let Some(groups) = acts
                .iter()
                .find(|band| band.key == name)
                .and_then(|band| band.groups_for(&kind))
                .map(|groups| groups.to_vec())
            else {
                return;
            };
            let on = match self.providers_pulled.as_ref() {
                Some((pulled, pulled_groups, on))
                    if *pulled == kind && *pulled_groups == groups =>
                {
                    *on
                }
                _ => read,
            };
            return self.pull_provider(&kind, &groups, !on, cx);
        }
        // No harness has a switch: its band's key names no group either.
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
                }
            }
            YardEntry::Harnesses
            | YardEntry::Groups
            | YardEntry::AgentsYou
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => {}
        }
    }

    /// `.`: the walked band's ⋯ menu opens, or shuts again (the frame's H7);
    /// on Harnesses the step in its place is asked for.
    pub(crate) fn walked_menu(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.agents_band.clone() else {
            return;
        };
        if !self.walked_names(self.yard_entry()).contains(&name) {
            return;
        }
        match self.yard_entry() {
            YardEntry::Providers => self.toggle_providers_menu(&name, cx),
            YardEntry::Harnesses => self.walked_harness_end(&name, cx),
            YardEntry::Groups => self.toggle_group_menu(&name, cx),
            YardEntry::Routing => self.toggle_route_menu(&name, cx),
            YardEntry::AgentsYou
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => {}
        }
        if self.providers_menu.is_some() {
            self.menu_select_first = true;
        }
    }

    /// ⌘R (Ctrl+R) on Providers: Ask its limits again, at a yard that tells
    /// no accounts.
    pub(crate) fn walked_limits(&mut self, cx: &mut Context<Self>) {
        let told = (self.model.as_ref().and_then(Model::providers))
            .is_some_and(|providers| providers.accounts.is_some());
        if self.yard_entry() == YardEntry::Providers && !told {
            self.ask_limits_again(cx);
        }
    }

    /// ⌘⌫ (Ctrl+Backspace) on Providers and Harnesses: the walked band's Remove sign-in…,
    /// where it offers one; on Routing the walked route's Delete route…;
    /// either popover asks before anything goes.
    pub(crate) fn walked_remove(&mut self, cx: &mut Context<Self>) {
        if self.yard_entry() == YardEntry::Routing {
            return self.walked_delete_route(cx);
        }
        if self.yard_entry() == YardEntry::Harnesses {
            return self.walked_harness_remove(cx);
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
        if self.agents_shown()
            && let Some((_, stage)) = self.acted_route()
        {
            self.copy_route_command(&stage, cx);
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
    /// once something changed); else the walk, the pull and the Edit, with
    /// the undo of the last save, naming its group, while it can be taken
    /// back.
    pub(crate) fn group_bar_keys(&self, cx: &App) -> Vec<(&'static str, String)> {
        if let Some(draft) = self.agents_editing.as_ref() {
            let changed =
                (self.draft_now(cx)).is_some_and(|now| group_edit(&draft.read, &now).is_some());
            if draft.typing {
                return vec![
                    ("esc", "back to the list".to_string()),
                    (EDIT_KEY, "use this model".to_string()),
                ];
            }
            let mut keys = vec![("esc", "cancel".to_string())];
            if changed {
                keys.push((EDIT_KEY, "save".to_string()));
            }
            return keys;
        }
        let mut keys = vec![
            ("tab", "switch".to_string()),
            ("space", "pull".to_string()),
            (EDIT_KEY, "edit".to_string()),
        ];
        if let Some(saved) = self.agents_saved.as_ref() {
            keys.push((undo_key(), format!("undo {}", saved.is.name)));
        }
        keys
    }

    /// Enter on Agent groups: the Edit panel's Save where one stands open,
    /// else the Edit of the band walked to (or whose menu stands open).
    /// On Harnesses, the models of the band walked to.
    pub(crate) fn edit_walked(&mut self, cx: &mut Context<Self>) {
        if self.yard_entry() == YardEntry::Harnesses {
            return self.harness_enter(cx);
        }
        if !self.agent_groups_shown() {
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
            typing: false,
            sending: false,
            said: None,
        });
        // The Effort field takes the group's effort as the panel is next
        // drawn (`sync_group_fields`): the kit's field is set with a window.
        let kind = self.draft_kind().map(|kind| kind.kind.clone());
        self.change(cx, |model| {
            model.ask_model_list(&kind.unwrap_or_default(), ListFor::Group(name.to_string()))
        });
        cx.notify();
    }

    /// The harness kind of the group whose Edit panel stands.
    fn draft_kind(&self) -> Option<&ProviderKind> {
        let draft = self.agents_editing.as_ref()?;
        let model = self.model.as_ref()?;
        let group = (model.groups()?.iter()).find(|group| group.name == draft.group)?;
        group_kind(group, model.providers()?)
    }

    /// Whether the Edit panel's effort is typed: the yard keeps no lists to
    /// say which efforts a model takes, or has not said yet.
    fn effort_typed(&self) -> bool {
        !(self.model.as_ref().and_then(Model::providers))
            .is_some_and(|providers| providers.kinds.iter().any(|kind| kind.lists.is_some()))
    }

    /// The Edit panel's settings as they stand: the draft's, with the
    /// effort typed in its field once the field holds this panel's, and the
    /// model typed in its own, as a pick of it would leave them.
    fn draft_now(&self, cx: &App) -> Option<Settings> {
        let draft = self.agents_editing.as_ref()?;
        let typed = (self.agents_fields.as_ref())
            .filter(|fields| self.effort_typed() && fields.synced == Some(draft.generation))
            .map(|fields| fields.effort.read(cx).value().to_string());
        let mut now = draft.now.clone();
        let model = (self.agents_fields.as_ref())
            .filter(|_| draft.typing)
            .and_then(|fields| typed_model(&fields.model_id, &now.model, cx));
        if let Some(model) = model {
            if !self.model_keeps_effort(&model) {
                now.effort.clear();
            }
            now.model = model;
        }
        if let Some(typed) = typed {
            now.effort = typed;
        }
        Some(now)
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
        let picks = EDIT_PICKS.map(|pick| self.group_pick_choices(pick, cx));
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
        for (pick, choices) in EDIT_PICKS.into_iter().zip(picks) {
            let Some((items, chosen)) = choices else {
                continue;
            };
            fields.picker_mut(pick).sync(
                items,
                &chosen,
                move |searchable, window, cx| group_picker(pick, searchable, window, cx),
                window,
                cx,
            );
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

    /// The kit's controls of the Edit panel, made once: Enter in the Effort
    /// field saves and in the model's takes the id, as leaving that does, and
    /// what is typed in either redraws the foot.
    fn group_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) -> GroupFields {
        let [model, level] = EDIT_PICKS.map(|pick| group_picker(pick, false, window, cx));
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
        let model_id = model_field(window, cx);
        cx.subscribe_in(
            &model_id,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } if this.take_group_model(cx) => window.focus(&this.focus, cx),
                // The field loses the focus with the whole window too, where
                // the person went to copy an id: it stays as they left it.
                InputEvent::Blur if window.is_window_active() => {
                    this.take_group_model(cx);
                }
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        GroupFields {
            model,
            level,
            effort,
            model_id,
            synced: None,
        }
    }

    /// The picker of the Edit panel whose list stands open, if one does.
    pub(crate) fn group_list_open(&self, cx: &App) -> Option<Pick> {
        let fields = self.agents_fields.as_ref()?;
        self.agents_editing.as_ref()?;
        EDIT_PICKS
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
        self.give_keys(self.focus.clone(), window, cx);
        cx.notify();
    }

    /// Gives `focus` the keys, once this update is done where there is no
    /// window at hand.
    pub(crate) fn give_keys(
        &self,
        focus: FocusHandle,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if let Some(window) = window {
            return window.focus(&focus, cx);
        }
        let handle = self.handle;
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
    }

    /// `Other model…` in the Edit panel: the field stands in the place of the
    /// Model's Select.
    pub(crate) fn type_group_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.agents_editing.as_mut().filter(|draft| !draft.sending) else {
            return;
        };
        draft.typing = true;
        let model = draft.now.model.clone();
        let fields = match self.agents_fields.take() {
            Some(fields) => fields,
            None => self.group_fields(window, cx),
        };
        ask_model(&fields.model_id, &model, window, cx);
        self.agents_fields = Some(fields);
        cx.notify();
    }

    /// Takes the id typed as a pick of the Model and puts its Select back:
    /// whether the field stood.
    fn take_group_model(&mut self, cx: &mut Context<Self>) -> bool {
        let draft = self.agents_editing.as_mut().filter(|draft| draft.typing);
        let Some((draft, fields)) = draft.zip(self.agents_fields.as_ref()) else {
            return false;
        };
        draft.typing = false;
        if let Some(typed) = typed_model(&fields.model_id, &draft.now.model, cx) {
            self.pick_setting(Pick::Model, typed, cx);
        }
        cx.notify();
        true
    }

    /// Esc in the model's field, which the window's own way out asks first:
    /// the Select is back with the model as it was, and the panel stays.
    pub(crate) fn leave_group_model(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(draft) = self.agents_editing.as_mut().filter(|draft| draft.typing) else {
            return false;
        };
        draft.typing = false;
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// What a picker of the open Edit panel offers, in its list's order,
    /// and what stands chosen: the models the group's harness lists for it, or
    /// its harness file offers where it lists none, or the efforts of the
    /// model chosen, each with the group's own first where it is not among
    /// them. The kit's Select is given these at each frame. None for an effort that is
    /// typed.
    pub(crate) fn group_pick_choices(&self, pick: Pick, cx: &App) -> Option<(Vec<Choice>, String)> {
        let draft = self.agents_editing.as_ref()?;
        let now = self.draft_now(cx)?;
        let model = self.model.as_ref()?;
        let offered = |offers: Vec<Offer>| -> Vec<Choice> {
            (offers.into_iter())
                .map(|offer| offered_choice(pick, offer))
                .collect()
        };
        Some(match pick {
            Pick::Model => {
                let picked = draft.now.model.clone();
                let rows = self.draft_models(draft, model).rows;
                (offered(models_shown(rows, &picked)), picked)
            }
            Pick::Effort if self.effort_typed() => return None,
            Pick::Effort => {
                // The group's own effort is its own model's.
                let current = match now.model == draft.read.model {
                    true => draft.read.effort.as_str(),
                    false => "",
                };
                let place = ListFor::Group(draft.group.clone());
                let efforts = efforts_for(model, self.draft_kind(), &place, &now.model, current);
                (offered(efforts), now.effort)
            }
        })
    }

    /// The models the Edit panel offers its group, and the line under them.
    fn draft_models(&self, draft: &GroupDraft, model: &Model) -> Models {
        let place = ListFor::Group(draft.group.clone());
        models_for(
            model,
            self.draft_kind(),
            &place,
            &draft.read.model,
            &Utc::now(),
        )
    }

    /// Whether the Edit panel's effort can stay with `value` for its model:
    /// the group's own does with its own model, whatever the list says.
    fn model_keeps_effort(&self, value: &str) -> bool {
        (self.agents_editing.as_ref().zip(self.model.as_ref())).is_none_or(|(draft, model)| {
            let place = ListFor::Group(draft.group.clone());
            let own = value == draft.read.model && draft.now.effort == draft.read.effort;
            let effort = &draft.now.effort;
            own || keeps_effort(model, self.draft_kind(), &place, value, effort)
        })
    }

    /// A choice of a picker of the Edit panel: the model or the effort, empty
    /// for the harness's own. A model that lacks
    /// the effort now set puts it back to the default. The kit's list shuts
    /// itself.
    pub(crate) fn pick_setting(&mut self, pick: Pick, value: String, cx: &mut Context<Self>) {
        let keeps = pick != Pick::Model || self.model_keeps_effort(&value);
        if let Some(draft) = self.agents_editing.as_mut() {
            if !keeps {
                draft.now.effort.clear();
            }
            match pick {
                Pick::Model => draft.now.model = value,
                Pick::Effort => draft.now.effort = value,
            }
            cx.notify();
        }
    }

    /// The At once stepper: one more or one fewer, and never under 1.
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
    /// says. Nothing while nothing changed or a save is with the yard. A model
    /// whose id is still being typed is taken first, and saved with the rest.
    pub(crate) fn save_group_edit(&mut self, cx: &mut Context<Self>) {
        if self.take_group_model(cx) {
            self.give_keys(self.focus.clone(), None, cx);
        }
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
                        if mine {
                            this.shut_group_edit(None, cx);
                        }
                    }
                    Err(err) => {
                        let (words, refused) = save_failed_words(&err, "the group");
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
            return;
        };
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
                if let Err(err) = answered {
                    let (words, refused) = save_failed_words(&err, "the group");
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
        }
    }

    /// The `agents-groups-edit` shot: builders' Edit panel open, its model
    /// changed to the frame's other Claude model, as a press would leave it
    /// (a shot has no pointer); `agents-groups-edit-model` and, on a yard that
    /// keeps lists of models, `agents-groups-edit-list` the same with
    /// its Model's list open over the panel; `agents-groups-edit-other` with
    /// an id typed that no list names; `agents-groups-edit-offers`
    /// copilot-builders' panel, unchanged, with its list open. Posed once,
    /// when the groups are first read.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_group_edit(&mut self, cx: &mut Context<Self>) {
        let state = std::env::var("FOOTPLATE_SHOT");
        let open = match state.as_deref() {
            Ok("agents-groups-edit" | "agents-groups-edit-other") => false,
            Ok(
                "agents-groups-edit-model"
                | "agents-groups-edit-list"
                | "agents-groups-edit-offers",
            ) => true,
            _ => return,
        };
        if self.agents_editing.is_some() {
            return;
        }
        let offers = state.as_deref() == Ok("agents-groups-edit-offers");
        let group = if offers {
            "copilot-builders"
        } else {
            "builders"
        };
        self.edit_group(group, cx);
        if state.as_deref() == Ok("agents-groups-edit-other") {
            let handle = self.handle;
            return cx
                .spawn(async move |this, cx| {
                    let _ = cx.update_window(handle, |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.type_group_model(window, cx);
                            let field = this.agents_fields.as_ref().unwrap().model_id.clone();
                            field.update(cx, |field, cx| {
                                field.set_value("claude-opus-5-6", window, cx)
                            });
                        })
                    });
                })
                .detach();
        }
        let model = match state.as_deref() {
            Ok("agents-groups-edit-list") => "claude-sonnet-5-6",
            _ => "claude-opus-5-5",
        };
        if !offers {
            self.pick_setting(Pick::Model, model.to_string(), cx);
        }
        if open && let Some(draft) = self.agents_editing.as_mut() {
            draft.open_asked = Some(Pick::Model);
        }
    }

    /// Copy command: `yardr group show <name>` on the clipboard.
    pub(crate) fn copy_group_command(&mut self, name: &str, cx: &mut Context<Self>) {
        self.next_act();
        cx.write_to_clipboard(ClipboardItem::new_string(group_command(name)));
        cx.notify();
    }

    /// How many things of the open yard's providers need the person, which
    /// the rail's chip and Config's row in its menu carry a dot for
    /// ([`marked`]): none for a window that is not the operator's.
    pub(crate) fn agents_needing(&self) -> usize {
        (self.model.as_ref())
            .filter(|model| self.yard_open() && model.providers_offered())
            .map_or(0, |model| model.needing_count(&chrono::Utc::now()))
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
    /// Over them stands the head of the open yard ([`Footplate::yard_head`]),
    /// which does not scroll.
    pub(crate) fn agents_list(
        &self,
        model: Option<&Model>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let live = self.down.is_none();
        let now = chrono::Utc::now();
        let needing = model.map_or(0, |model| model.needing_count(&now));
        let dot = marked(live, needing);
        let status = model.and_then(Model::provider_status);
        let stages = model.map(routed).unwrap_or_default();
        let count = |entry: YardEntry| -> Option<String> {
            match entry {
                YardEntry::AgentsYou => return self.agents_you_words(),
                YardEntry::Telemetry => return self.telemetry_words(),
                YardEntry::StartAtLogin => return self.start_at_login_words(),
                _ => {}
            }
            let model = model?;
            match entry {
                YardEntry::Providers => {
                    model
                        .providers()
                        .map(|providers| match &providers.accounts {
                            Some(accounts) => accounts_count(accounts.len(), needing),
                            None => providers_count(blocks(providers).len(), needing),
                        })
                }
                YardEntry::Harnesses => (model.providers())
                    .filter(|providers| told(providers))
                    .map(|providers| harnesses_count(Sections::of(providers).here.len())),
                YardEntry::Groups => model.groups().map(|groups| {
                    let (agents, paused) = agent_counts(groups, status);
                    groups_count(agents, paused)
                }),
                YardEntry::Routing => model
                    .routes()
                    .map(|_| routes_count(stages.iter().map(|(_, routes)| routes.len()).sum())),
                YardEntry::AgentsYou
                | YardEntry::Connection
                | YardEntry::Telemetry
                | YardEntry::StartAtLogin => None,
            }
        };
        let shown = self.yard_entry();
        let mut rows: Vec<AnyElement> = Vec::new();
        for entry in self.yard_entries() {
            let id = format!("agents entry {}", entry.key());
            let count_selector = format!("{id} count");
            rows.push(
                row_shell(id, shown == entry, palette)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.agents_entry = entry;
                        this.leave_main(cx);
                        // A menu or a popover stands over its band: it goes
                        // with the entry, and so does the walk.
                        this.next_provider_act();
                        this.agents_band = None;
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
                                    .text_size(rems(TYPE_LABEL))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(entry.name()),
                            )
                            .children(count(entry).map(|words| {
                                meta_line(text_measured(&count_selector, words), palette)
                                    .debug_selector(move || count_selector.clone())
                            })),
                    )
                    .when(entry == YardEntry::Providers && dot, |el| {
                        el.child(rail_dot("agents entry dot", palette))
                    })
                    .into_any_element(),
            );
            if entry == YardEntry::Routing && shown == YardEntry::Routing {
                let shown = shown_stage(&stages, self.agents_stage.as_deref());
                let mono = select::mono(cx);
                for (stage, routes) in &stages {
                    rows.push(
                        self.stage_row(stage, routes, Some(*stage) == shown, &mono, palette, cx)
                            .into_any_element(),
                    );
                }
            }
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.yard_head(model, palette))
            .child(
                div()
                    .id("agents rows")
                    .debug_selector(|| "agents rows".to_string())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .py_1()
                    .children(rows),
            )
    }

    /// A stage's row under "Routing": its name as the flows have it, in the
    /// code face after the lamp of who takes a plain task there now (none
    /// from a yard before `now`), and its count of routes at the right;
    /// filled where it is the stage shown, and a press shows it.
    fn stage_row(
        &self,
        stage: &str,
        routes: &[&Route],
        shown: bool,
        mono: &Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = format!("agents stage {stage}");
        let count_selector = format!("{id} count");
        let lamp_selector = format!("{id} lamp");
        let state = plain_task(routes).map(|answer| answer.lamp());
        let picked = stage.to_string();
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .mx_1()
            .mb(px(1.))
            .pl(px(SUB_ROW_INDENT))
            .pr_2p5()
            .py_1()
            .rounded_md()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .cursor_pointer()
            .text_size(rems(TYPE_CODE))
            .when_some(mono.clone(), |el, mono| el.font_family(mono))
            .text_color(match shown {
                true => palette.text,
                false => palette.faint,
            })
            .when(shown, |el| el.bg(palette.open))
            .when(!shown, |el| el.hover(|style| style.bg(palette.hover)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.agents_stage = Some(picked.clone());
                this.leave_main(cx);
                // A menu or the walk stands on a band of the stage left.
                this.next_provider_act();
                this.agents_band = None;
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(state.map(|state| {
                        let selector = format!("{lamp_selector} {state:?}");
                        lamp(state, palette).debug_selector(move || selector.clone())
                    }))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .overflow_hidden()
                            .child(stage.to_string()),
                    ),
            )
            .child(
                div()
                    .debug_selector(move || count_selector.clone())
                    .flex_none()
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
        let telling = (model.and_then(Model::providers)).filter(|yard| yard.accounts.is_some());
        let narrow = match (entry, telling) {
            (YardEntry::Harnesses, _) => pane < HARNESS_LEAST * rem,
            (YardEntry::Providers, Some(yard)) => {
                let status = model.and_then(Model::provider_status);
                pane < accounts_least(most_windows(yard, status)) * rem
            }
            _ => !ledger_fits(pane, rem),
        };
        // Agents & you's page and Connection's are no read of the yard: they
        // stand with no model, as while the yard is away, and have no counts
        // and no keys.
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
                    YardEntry::AgentsYou => (entry, self.agents_you_page(palette, cx)),
                    YardEntry::Telemetry => (entry, self.telemetry_page(palette, cx)),
                    YardEntry::StartAtLogin => (entry, self.start_at_login_page(palette, cx)),
                    _ => (YardEntry::Connection, self.connection_page(palette, cx)),
                };
                let body = self.pane_body(entry, narrow).children(page);
                return self.pane_frame(entry, Vec::new(), Vec::new(), body, None, narrow, palette);
            }
            (_, Some(model)) => model,
        };
        let now = chrono::Local::now();
        let needing = model.providers_needing(&now.with_timezone(&Utc));
        let providers = model.providers();
        let status = model.provider_status();
        // The head's counts, as the list says them: a count of nothing is not
        // drawn, but for the first, which says what the pane is of.
        let mut pills: Vec<Div> = Vec::new();
        match entry {
            // The Providers head's pills count the bands its page draws, and
            // come with them, below.
            YardEntry::Providers => {}
            YardEntry::Harnesses => {
                if let Some(providers) = providers.filter(|providers| told(providers)) {
                    let sections = Sections::of(providers);
                    for (word, count, state) in [
                        ("here", sections.here.len(), Lamp::Ok),
                        ("not here", sections.not_here.len(), Lamp::Off),
                    ] {
                        let selector = format!("harnesses pill {word} {count}");
                        pills.push(count_pill(selector, count, state, palette));
                    }
                }
            }
            YardEntry::Groups => {
                if let Some(groups) = model.groups() {
                    let (agents, paused) = agent_counts(groups, status);
                    pills.push(count_pill(
                        "agents pill on".into(),
                        agents - paused,
                        Lamp::Ok,
                        palette,
                    ));
                    pills.push(count_pill(
                        "agents pill paused".into(),
                        paused,
                        Lamp::Paused,
                        palette,
                    ));
                }
            }
            YardEntry::Routing
            | YardEntry::AgentsYou
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => {}
        }
        // Beside the title, on Routing: the stage shown in the code face and
        // who takes a plain task in it now (the frame's H4); at the right,
        // how many routes it has.
        let mut beside: Vec<Div> = Vec::new();
        if self.yard_entry() == YardEntry::Routing {
            let stages = routed(model);
            let shown = shown_stage(&stages, self.agents_stage.as_deref());
            if let Some((stage, routes)) = stages.iter().find(|(stage, _)| Some(*stage) == shown) {
                beside.push(
                    div()
                        .debug_selector(|| "agents head stage".to_string())
                        .flex_none()
                        .text_size(rems(TYPE_TITLE))
                        .text_color(palette.faint)
                        .when_some(select::mono(cx), |el, mono| el.font_family(mono))
                        .child(stage.to_string()),
                );
                if let Some(answer) = plain_task(routes) {
                    beside.push(answer_pill(&answer, palette).ml_1p5());
                }
                pills.push(
                    div()
                        .debug_selector(|| "agents routes count".to_string())
                        .flex_none()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(counted(routes.len(), "route", "routes")),
                );
                if model.is_operator() {
                    pills.push(self.new_route_button(palette, cx).ml_2p5());
                }
            }
        }
        let body = self.pane_body(entry, narrow);
        let body = match entry {
            YardEntry::Harnesses => {
                let read = Read {
                    out: model.providers_asking(),
                    read: providers.is_some(),
                    notice: model.providers_notice(),
                    unserved: false,
                };
                let body = read_lines(body, "harnesses asking", "", read, palette, 10.);
                self.harnesses_page(body, model, &needing, narrow, palette, cx)
            }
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
                    body = body.child(quiet("providers notice", notice.to_string(), palette));
                }
                if let Some(notice) = model.provider_status_notice() {
                    body = body.child(quiet(
                        "providers status notice",
                        notice.to_string(),
                        palette,
                    ));
                }
                let failed = self
                    .providers_failed
                    .as_ref()
                    .and_then(|(kind, step, groups)| {
                        let words = model.provider_step_refused(kind)?;
                        Some((kind.as_str(), *step, groups.as_slice(), words))
                    });
                let page = PageActs {
                    open: self.providers_menu.as_deref(),
                    menu: self.open_menu.as_ref().map(|open| &open.menu),
                    spots: &self.panel_spots,
                    confirm: self.providers_confirm.as_deref(),
                    failed,
                    pulled: self.providers_pulled.as_ref(),
                    focused: self.agents_band.as_deref(),
                };
                let (body, counts) = match telling {
                    Some(yard) => accounts_page(body, model, yard, narrow, page, palette, cx),
                    None => providers_available(
                        body, model, &needing, providers, status, narrow, page, palette, cx,
                    ),
                };
                // The head's count pills (the frame's H1): green, red and
                // hollow, adding up to the bands.
                // Each pill's selector carries its number, so that a test
                // reads the count the head draws.
                if (providers.is_some() && telling.is_none()) || counts != LampCounts::default() {
                    for (word, count, state) in [
                        ("on", counts.green, Lamp::Ok),
                        ("red", counts.red, Lamp::Failed),
                        ("off", counts.hollow, Lamp::Off),
                    ] {
                        pills.push(count_pill(
                            format!("providers pill {word} {count}"),
                            count,
                            state,
                            palette,
                        ));
                    }
                }
                body
            }
            YardEntry::Groups => self.groups_page(body, model, pane / rem, palette, cx),
            YardEntry::Routing => self.routing_page(body, model, palette, cx),
            YardEntry::AgentsYou
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => body,
        };
        // The key hint bar: the keys that act on the page, where any does.
        let foot = match entry {
            YardEntry::Groups => (model.groups())
                .is_some_and(|groups| groups.iter().any(agent_group))
                .then(|| {
                    let keys = self.group_bar_keys(cx);
                    let keys: Vec<(&str, &str)> = keys
                        .iter()
                        .map(|(key, word)| (*key, word.as_str()))
                        .collect();
                    key_bar(&keys, narrow, palette)
                }),
            YardEntry::Harnesses => (!self.harness_keys().is_empty()).then(|| {
                let walked = self.walked_harness().map(|(_, state)| state);
                let asking = self.providers_confirm.is_some();
                key_bar(&harness_bar_keys(asking, walked.as_ref()), narrow, palette)
            }),
            YardEntry::Providers if telling.is_some() => {
                let keys = accounts::bar_keys(&self.provider_band_acts());
                Some(key_bar(&keys, narrow, palette))
            }
            YardEntry::Providers => (!self.provider_band_acts().is_empty()).then(|| {
                key_bar(
                    &[
                        ("tab", "switch"),
                        ("space", "pull"),
                        (".", "menu"),
                        ("G", "its groups"),
                    ],
                    narrow,
                    palette,
                )
            }),
            YardEntry::Routing => (!self.walked_names(YardEntry::Routing).is_empty()
                || self.agents_route_editing.is_some()
                || self.agents_route_saved.is_some())
            .then(|| {
                let keys = self.route_bar_keys(cx);
                let keys: Vec<(&str, &str)> = keys
                    .iter()
                    .map(|(key, word)| (*key, word.as_str()))
                    .collect();
                key_bar(&keys, narrow, palette)
            }),
            YardEntry::AgentsYou
            | YardEntry::Connection
            | YardEntry::Telemetry
            | YardEntry::StartAtLogin => None,
        };
        self.pane_frame(entry, beside, pills, body, foot, narrow, palette)
    }

    /// The scrolling column an entry's page stands in. Each entry's has an
    /// id of its own, so that a scroll in one is not carried to the other.
    fn pane_body(&self, entry: YardEntry, narrow: bool) -> Stateful<Div> {
        div()
            .id(("agents pane", entry as usize))
            .debug_selector(|| "agents pane".to_string())
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .when(entry == YardEntry::Groups, |el| {
                el.track_scroll(&self.agents_groups_scroll)
            })
            .when(narrow, |el| el.px_3p5().py_4())
            .when(!narrow, |el| el.px_6().py_5())
            .flex()
            .flex_col()
            .gap_4()
            // Every page of bands but Providers', whose bands stand further
            // apart in its frame.
            .when(entry != YardEntry::Providers, |el| el.gap(px(BANDS_GAP)))
    }

    /// The pane round an entry's page: the head with its name, what stands
    /// beside it and its pills at the right, the page, and its key hint bar
    /// where it has one.
    #[allow(clippy::too_many_arguments)]
    fn pane_frame(
        &self,
        entry: YardEntry,
        beside: Vec<Div>,
        pills: Vec<Div>,
        body: Stateful<Div>,
        foot: Option<Div>,
        narrow: bool,
        palette: Palette,
    ) -> Div {
        let head = div()
            .h(px(PANE_HEAD))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .when(narrow, |el| el.px_3p5())
            .when(!narrow, |el| el.px_6())
            .border_b_1()
            .border_color(palette.line)
            .child(
                div()
                    .debug_selector(|| "agents head".to_string())
                    .flex_none()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(entry.name()),
            )
            .children(beside)
            .child(div().flex_1())
            .children(pills);
        div()
            .debug_selector(|| "agents content".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(self.reconnect_strip(palette))
            .child(head)
            .child(body)
            .children(foot)
    }
}

/// A count of the page head, as look.md's head has it: a lamp and its
/// number in the meta role, green for what runs and a hollow ring for what
/// is paused (`● 14  ○ 9`).
fn count_pill(selector: String, count: usize, state: Lamp, palette: Palette) -> Div {
    div()
        .debug_selector(move || selector.clone())
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(lamp(state, palette))
        .child(count.to_string())
}

/// The page's foot (look.md's key hint bar): one line under a hairline,
/// each key that acts on the page now in a kit `Kbd` with its word after it.
fn key_bar(keys: &[(&str, &str)], narrow: bool, palette: Palette) -> Div {
    key_bar_of("agents", keys, narrow, palette)
}

/// A page's key hint bar, its selectors under `page` (`<page> keys`, and
/// `<page> key <key>` for each): the Agents view's and Decide's.
pub(crate) fn key_bar_of(
    page: &'static str,
    keys: &[(&str, &str)],
    narrow: bool,
    palette: Palette,
) -> Div {
    div()
        .debug_selector(move || format!("{page} keys"))
        .overflow_hidden()
        .flex_none()
        .h(px(FOOT_HIGH))
        .flex()
        .items_center()
        .gap_4()
        .when(narrow, |el| el.px_3p5())
        .when(!narrow, |el| el.px_6())
        .border_t_1()
        .border_color(palette.line)
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .children(keys.iter().map(|(key, word)| {
            let selector = format!("{page} key {key}");
            div()
                .debug_selector(move || selector.clone())
                .flex()
                .items_center()
                .gap_1()
                .child(Kbd::label(key.to_string()))
                .child(word.to_string())
        }))
}

/// A page's key hint bar that wraps its keys onto another row when the pane
/// is too narrow for one, keeping each key and its whole label visible.
pub(crate) fn key_bar_wrapped_of(
    page: &'static str,
    keys: &[(&str, &str)],
    palette: Palette,
) -> Div {
    div()
        .debug_selector(move || format!("{page} keys"))
        .flex_none()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(FIT_GAP))
        .px_6()
        .border_t_1()
        .border_color(palette.line)
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .children(keys.iter().map(|(key, word)| {
            let selector = format!("{page} key {key}");
            div()
                .debug_selector(move || selector.clone())
                .flex_none()
                .h(px(FOOT_HIGH))
                .flex()
                .items_center()
                .gap_1()
                .whitespace_nowrap()
                .child(Kbd::label(key.to_string()))
                .child(word.to_string())
        }))
}

/// The gap between a fitted bar's keys: narrower than the Agents view's,
/// as Decide's frames draw their longer bar.
const FIT_GAP: f32 = 8.;

/// A key hint bar that holds what fits of its keys and drops the rest
/// whole, from the end, never half a key: the keys wrap in a box one bar
/// high, and the lines past the first are clipped. Decide's bar, whose keys
/// may outrun a narrow pane; the caller may add what stands at its right.
pub(crate) fn key_bar_fitted(page: &'static str, keys: &[(&str, &str)], palette: Palette) -> Div {
    div()
        .debug_selector(move || format!("{page} keys"))
        .overflow_hidden()
        .flex_none()
        .h(px(FOOT_HIGH))
        .flex()
        .items_center()
        .gap(px(FIT_GAP))
        .px_6()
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
                .gap_x(px(FIT_GAP))
                .children(keys.iter().map(|(key, word)| {
                    let selector = format!("{page} key {key}");
                    div()
                        .debug_selector(move || selector.clone())
                        .flex_none()
                        .h(px(FOOT_HIGH))
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(Kbd::label(key.to_string()))
                        .child(word.to_string())
                })),
        )
}

/// The popover that asks before what cannot be undone, at the control that
/// opened it (look.md: confirm only what cannot be undone, as a popover):
/// the one question, with Cancel and the act in red, which acts at once. With
/// a `title`, that is the question, in bold, and `question` the words under it.
/// Cancel and a press outside it call `cancel`, asking nothing; the act
/// calls `confirm`. Its selectors stand under `selector` (`<selector>
/// cancel`, `<selector> <word>`). Remove sign-in… and Delete route… are
/// this one popover.
#[allow(clippy::too_many_arguments)]
pub(crate) fn confirm_popover(
    selector: String,
    word: &'static str,
    title: Option<String>,
    question: String,
    verb: &'static str,
    palette: Palette,
    cx: &mut Context<Footplate>,
    cancel: fn(&mut Footplate, &mut Context<Footplate>),
    confirm: impl Fn(&mut Footplate, &mut Context<Footplate>) + 'static,
) -> Div {
    let cancel_selector = format!("{selector} cancel");
    let act_selector = format!("{selector} {word}");
    let title_selector = format!("{selector} title");
    div()
        .debug_selector(move || selector.clone())
        .occlude()
        .popover_style(cx)
        .w(px(WHY_WIDE))
        .px_3()
        .py_2p5()
        .flex()
        .flex_col()
        .gap_2p5()
        .text_size(rems(TYPE_BODY))
        .on_mouse_down_out(cx.listener(move |this, _: &MouseDownEvent, _, cx| {
            cancel(this, cx);
            cx.stop_propagation();
        }))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .text_color(palette.text)
                .children(title.map(|title| {
                    div()
                        .debug_selector(move || title_selector.clone())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title)
                }))
                .child(question),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new(SharedString::from(cancel_selector.clone()))
                        .debug_selector(move || cancel_selector.clone())
                        .outline()
                        .label("Cancel")
                        .on_click(cx.listener(move |this, _, _, cx| cancel(this, cx))),
                )
                .child(
                    Button::new(SharedString::from(act_selector.clone()))
                        .debug_selector(move || act_selector.clone())
                        .danger()
                        .label(verb)
                        .on_click(cx.listener(move |this, _, _, cx| confirm(this, cx))),
                ),
        )
}

/// The "Agent groups" entry: a band for each group an agent runs in, in the
/// store's order, each with its ⋯ and its switch at its right end, then the
/// crew members under a heading of their own, each with its harness and its
/// model. The names stand in one column as wide as the longest needs, and
/// no narrower than the frame's, where the pane, `pane` rems wide, has the
/// room. Where the yard has neither, one quiet line says so.
impl Footplate {
    fn groups_page(
        &self,
        body: Stateful<Div>,
        model: &Model,
        pane: f32,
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
        if model.groups().is_some() && groups.is_empty() {
            body = body.child(quiet("agents groups none", NO_GROUPS.to_string(), palette));
        }
        // The crew members run a harness too, and are no group's: a short
        // section at the end, one band each. They stand in what `Providers`
        // answers, so a yard that has not answered shows none.
        let crew = providers.map(crew).unwrap_or_default();
        let columns = columns(providers);
        let room = name_room(pane, columns);
        let mut width = name_column(
            groups
                .iter()
                .map(|group| group.name.as_str())
                .chain(crew.iter().map(|used| used.name)),
            room,
            mono.as_ref(),
            cx,
        );
        width.width = width.width.max(GROUP_NAMES.min(room));
        let bands: Vec<AnyElement> = groups
            .iter()
            .map(|group| {
                let on = switch_on(group, status, self.agents_pulled.as_ref());
                let failed = (self.agents_failed.as_ref())
                    .map(|(name, words, _)| (name, words))
                    .or(self
                        .agents_undo_failed
                        .as_ref()
                        .map(|(name, words)| (name, words)))
                    .filter(|(name, _)| **name == group.name)
                    .map(|(_, words)| words.as_str());
                let fix =
                    failed.and_then(|_| group_fix(group, providers, &needing, status, &cards));
                let focused = self.agents_band.as_deref() == Some(group.name.as_str());
                let right = self.group_end(group, on, failed, fix, palette, cx);
                piece_band(
                    Piece {
                        selector: format!("agents group {}", group.name),
                        name: &group.name,
                        width: Some(width),
                        lamp: Some(match (failed.is_some(), on) {
                            (true, _) => Lamp::Failed,
                            (false, true) => Lamp::Ok,
                            (false, false) => Lamp::Paused,
                        }),
                        under: (!on).then(|| "paused".to_string()),
                        tone: match on {
                            true => Tone::Plain,
                            false => Tone::Quiet,
                        },
                        fields: group_fields(group, providers),
                        columns,
                        height: (GROUP_FACE, GROUP_PAD),
                        right: Some(right),
                        edge: match (failed.is_some(), focused) {
                            (true, _) => Some(failed_edge(palette)),
                            (false, true) => Some(palette.accent),
                            (false, false) => None,
                        },
                    },
                    mono.as_ref(),
                    palette,
                )
                .into_any_element()
            })
            .collect();
        body = body.children(bands);
        if !crew.is_empty() {
            body = body.child(
                heading(
                    "agents crew".to_string(),
                    CREW,
                    counted(crew.len(), "member", "members"),
                    palette,
                )
                .mt_2p5(),
            );
            body = body.children(crew.into_iter().enumerate().map(|(index, used)| {
                let accounts = (self.model.as_ref().zip(providers))
                    .map(|(model, providers)| crew_accounts(providers, used.name, model.me()))
                    .unwrap_or_default();
                piece_band(
                    Piece {
                        selector: format!("agents crew {}", used.name),
                        name: used.name,
                        width: Some(width),
                        lamp: Some(Lamp::Ok),
                        under: None,
                        tone: Tone::Plain,
                        fields: crew_fields(&used, &accounts),
                        columns,
                        height: (GROUP_FACE, GROUP_PAD),
                        right: Some(end_room()),
                        edge: None,
                    },
                    mono.as_ref(),
                    palette,
                )
                .when(index == 0, |el| el.mt_2p5())
            }));
        }
        body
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
        // The ⋯ stands selected while its menu or its band's Edit panel does.
        let editing = (self.agents_editing.as_ref()).filter(|draft| draft.group == name);
        let open = self.providers_menu.as_deref() == Some(key.as_str());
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
                palette,
                cx,
            )
        });
        let switch = kit_hang(
            div().relative().flex_none().child(switch),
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
            .child(dots)
            .child(switch)
            .into_any_element()
    }
}

/// The Edit panel, in pixels: its width, and the width of its labels'
/// column.
const EDIT_WIDE: f32 = 380.;
pub(crate) const EDIT_LABEL: f32 = 64.;

/// One line of the Edit panel: its label in the meta role, `faint`, in a
/// column of its own, and the control or value beside it in the label role.
pub(crate) fn edit_line(label: &'static str, control: impl IntoElement, palette: Palette) -> Div {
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

/// What an Edit panel is made of besides its lines (a group's, a route's and
/// a crew member's switch are the one panel): its selector, what the
/// selectors of its foot stand under (`part`), the word of the button that
/// saves (`act`), its width,
/// the rows of its foot (each change by its label, as it was and as it is),
/// the weight line where the save is weighty, what the last save that did
/// not go says (in red where the yard refused it), whether Save takes a
/// press, whether a save is with the yard, and what Save and Cancel (or
/// esc, or a press outside) do.
pub(crate) struct EditShell {
    pub selector: String,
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
/// float, by [`kit_hang`]) on the kit's popover surface: `lines` under one
/// another, then its foot: each change as it was → as it is, what the last
/// save that did not go says, the weight line, and Cancel and Save, the
/// kit's outline and primary buttons, Save disabled while the shell says it
/// takes no press and loading while a save is with the yard. A press
/// outside it shuts it with nothing saved.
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
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(line)
    });
    let said = shell.said.map(|(words, refused)| {
        div()
            .debug_selector(move || format!("{part} said"))
            .text_size(rems(TYPE_META))
            .text_color(match refused {
                true => palette.warn,
                false => palette.faint,
            })
            .child(words)
    });
    let (save_act, cancel_act) = (shell.save, shell.cancel);
    let save_selector = format!("{part} {}", shell.act.to_lowercase());
    let save = Button::new(SharedString::from(save_selector.clone()))
        .debug_selector(move || save_selector.clone())
        .primary()
        .label(shell.act)
        .disabled(!shell.can_save)
        .loading(shell.sending)
        .on_click(cx.listener(move |this, _, _, cx| save_act(this, cx)));
    let cancel = Button::new(SharedString::from(format!("{part} cancel")))
        .debug_selector(move || format!("{part} cancel"))
        .outline()
        .label("Cancel")
        .on_click(cx.listener(move |this, _, window, cx| cancel_act(this, Some(window), cx)));
    let foot = div()
        .flex()
        .flex_col()
        .gap_1p5()
        .px_3p5()
        .py_2p5()
        .border_t_1()
        .border_color(palette.line)
        .children(changes)
        .children(said)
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
    div()
        .debug_selector(move || selector.clone())
        .occlude()
        .popover_style(cx)
        .w(px(shell.wide))
        .flex()
        .flex_col()
        .text_color(palette.faint)
        .on_mouse_down_out(cx.listener(move |this, _: &MouseDownEvent, _, cx| {
            // A press outside the panel shuts its open list first, which
            // the list's own press outside does (look.md: innermost first),
            // and the panel stays. The list floats past the panel's edge,
            // so a press on it is outside the panel too. The panel is drawn
            // before the kit's list, so it hears the press first, while the
            // list still stands.
            if this.group_list_open(cx).is_none()
                && this.route_list_open(cx).is_none()
                && !this.run_list_open(cx)
            {
                cancel_act(this, None, cx);
            }
        }))
        .child(lines.flex().flex_col().gap_2p5().px_3p5().py_3())
        .child(foot)
}

/// Where each control an Edit panel floats from stood when last drawn, in
/// the window, by the panel's selector: the kit's anchored layer places a
/// panel by its control's bounds, as the kit's Select places its list by
/// its field's.
#[derive(Clone, Default)]
pub(crate) struct PanelSpots(Rc<RefCell<HashMap<String, Bounds<Pixels>>>>);

impl PanelSpots {
    /// Whether the control for `selector` has stood drawn, so its floating
    /// panel draws in the current frame.
    pub(crate) fn drawn(&self, selector: &str) -> bool {
        self.0.borrow().contains_key(selector)
    }

    /// Where the control for `selector` stood when last drawn, if it has.
    pub(crate) fn spot(&self, selector: &str) -> Option<Bounds<Pixels>> {
        self.0.borrow().get(selector).copied()
    }

    /// Tracks an area a floating panel must stay inside. The canvas does not
    /// take part in layout; it records the area's window bounds and asks for
    /// another frame if a visible panel needs to follow a resize or move.
    pub(crate) fn track_area(&self, selector: String, wanted: bool) -> Div {
        let spots = self.clone();
        div().absolute().inset_0().child(
            canvas(
                move |bounds, window, _| {
                    let moved =
                        spots.0.borrow_mut().insert(selector.clone(), bounds) != Some(bounds);
                    if moved && wanted {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| (),
            )
            .absolute()
            .inset_0(),
        )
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
    kit_hang_inside(control, selector, spots, panel, None)
}

/// [`kit_hang`] held inside a tracked page area, so a floating panel cannot
/// cover the page's fixed foot when the window is short.
pub(crate) fn kit_hang_within(
    control: Div,
    selector: String,
    spots: &PanelSpots,
    panel: Option<Div>,
    area: &str,
) -> Div {
    kit_hang_inside(control, selector, spots, panel, Some(area))
}

fn kit_hang_inside(
    control: Div,
    selector: String,
    spots: &PanelSpots,
    panel: Option<Div>,
    area: Option<&str>,
) -> Div {
    let at = spots.0.borrow().get(&selector).copied();
    let boundary = area.and_then(|area| spots.spot(area));
    let wanted = panel.is_some();
    let spots = spots.clone();
    control
        .child(
            canvas(
                move |bounds, window, _| {
                    let moved =
                        spots.0.borrow_mut().insert(selector.clone(), bounds) != Some(bounds);
                    if moved && wanted {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| (),
            )
            .absolute()
            .inset_0(),
        )
        .when_some(panel.zip(at), |el, (panel, at)| {
            let positioner = Positioner::side(at)
                .placement(Placement::Bottom)
                .align(Align::End)
                .offset(px(HANG))
                .margin(px(8.))
                .occlude();
            let positioner = if let Some(boundary) = boundary {
                positioner.boundary(boundary)
            } else {
                positioner
            };
            el.child(deferred(positioner.child(panel)))
        })
}

impl Footplate {
    /// A group's Edit panel, floating under its band from its ⋯ (look.md's
    /// float): its Model the kit's Select, its Effort another or the kit's
    /// field, how many run at once a stepper of the kit's buttons, and, read
    /// only, its account with who set it and its prompt's path; at its foot
    /// each setting changed as it was → as it is, the weight line where the change is weighty, what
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
        let models = match draft.typing {
            true => div()
                .debug_selector(|| "agents edit model typed".to_string())
                .child(kit_input(&fields.model_id)),
            false => picker(Pick::Model),
        };
        // No line at all for a model with nothing to choose.
        let effort = match self.group_pick_choices(Pick::Effort, cx) {
            None => Some(
                div()
                    .debug_selector(|| "agents edit effort".to_string())
                    .child(kit_input(&fields.effort)),
            ),
            Some((choices, _)) => (!choices.is_empty()).then(|| picker(Pick::Effort)),
        };
        // The kit's Select draws no line under its list.
        let read = (self.model.as_ref())
            .and_then(|model| self.draft_models(draft, model).line)
            .map(|words| list_line("agents edit models line", words, palette));
        let step = |selector: &'static str, glyph: &'static str| {
            Button::new(selector)
                .debug_selector(move || selector.to_string())
                .outline()
                .small()
                .label(glyph)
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
        let account = (self.model.as_ref())
            .and_then(Model::providers)
            .and_then(|providers| group_account(providers, &draft.group));
        let account = account.map(|account| {
            let words = account_words(account);
            let set = account_set(account).to_string();
            let runs_on = div()
                .id("agents edit account")
                .debug_selector(|| "agents edit account".to_string())
                .text_size(rems(TYPE_CODE))
                .truncate()
                .when_some(mono.clone(), |el, mono| el.font_family(mono))
                .child(text_measured("agents edit account", words.clone()))
                .tooltip(move |window, cx| Tooltip::new(words.clone()).build(window, cx));
            div()
                .child(runs_on)
                .child(list_line("agents edit account line", set, palette))
        });
        let prompt = div()
            .debug_selector(|| "agents edit prompt".to_string())
            .text_size(rems(TYPE_CODE))
            .text_color(palette.faint)
            .truncate()
            .when_some(mono.clone(), |el, mono| el.font_family(mono))
            .child(match draft.prompt.is_empty() {
                true => NO_PROMPT.to_string(),
                false => draft.prompt.clone(),
            });
        let lines = div()
            .child(edit_line("Model", models, palette))
            .children(read.map(|line| edit_line("", line, palette)))
            .children(effort.map(|effort| edit_line("Effort", effort, palette)))
            .child(edit_line("At once", limit, palette))
            // Its label stands by the account, not by the middle of the two.
            .children(account.map(|account| edit_line(ACCOUNT, account, palette).items_start()))
            .child(edit_line("Prompt", prompt, palette));
        Some(edit_shell(
            EditShell {
                selector: format!("agents group {name} edit"),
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
        ))
    }
}

/// A band's ⋯ control: the kit's small ghost icon Button with the ellipsis
/// glyph, selected while its menu or its band's panel/popover stands open.
pub(crate) fn dots_control(
    selector: String,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let marker = selector.clone();
    div()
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
/// such a row itself, from its label alone. `line` is a row that only says
/// something of the ones over it, in the quiet words of a note, and wraps; it
/// holds what the menu tells a new line from the same one by.
#[derive(Default)]
pub(crate) struct MenuMore {
    pub checked: bool,
    pub line: Option<String>,
    pub note: Option<String>,
    pub under: Vec<MenuEntry>,
}

/// How many entries of a menu stand before it scrolls.
const MENU_LONG: usize = 12;

/// What a [`MenuEntry`] shows, by which an open menu is known to be the one
/// its entries still make.
type MenuSign = (String, bool, bool, bool, bool, Option<String>);

fn menu_signs(entries: &[MenuEntry]) -> Vec<MenuSign> {
    (entries.iter())
        .map(|entry| {
            (
                // A line that only got older is the same line.
                match &entry.more.line {
                    Some(read) => format!("{}\n{read}", entry.selector),
                    None => format!("{}\n{}", entry.selector, entry.label),
                },
                entry.separated,
                entry.danger,
                entry.disabled,
                entry.more.checked,
                entry.more.note.clone(),
            )
        })
        .collect()
}

/// The kit `PopupMenu` entity currently built for `Footplate::providers_menu`.
pub(crate) struct OpenMenu {
    pub key: String,
    signature: Vec<MenuSign>,
    /// The lists that open to the side, in order, each with its signature.
    under: Vec<SideList>,
    /// What has the keys again once it shuts.
    back: FocusHandle,
    pub menu: Entity<PopupMenu>,
    focused: bool,
    _sub: Subscription,
}

/// The kit `PopupMenu` entity currently built for `Footplate::picture_menu`.
pub(crate) struct OpenPictureMenu {
    pub hash: String,
    pub name: String,
    pub menu: Entity<PopupMenu>,
    previous_focus: FocusHandle,
    _sub: Subscription,
}

/// Builds a kit `PopupMenuItem` from a [`MenuEntry`]. `PopupMenuItem::new`
/// cannot carry a debug selector, so every item uses `PopupMenuItem::element`
/// with `.accessibility_label(label)`; `PopupMenuItem::danger()` is a no-op
/// on `ElementItem`, so destructive items set `cx.theme().danger` on the text
/// when enabled.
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
    if more.line.is_some() {
        return PopupMenuItem::element(move |_, cx| {
            let selector = selector.clone();
            div()
                .debug_selector(move || selector.clone())
                .flex_1()
                .min_w_0()
                .text_size(rems(TYPE_META))
                .text_color(cx.theme().muted_foreground)
                .child(shown.clone())
        })
        .accessibility_label(label)
        .disabled(true);
    }
    PopupMenuItem::element(move |_, cx| {
        let selector = selector.clone();
        div()
            .debug_selector(move || selector.clone())
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .when(danger && !disabled, |el| el.text_color(cx.theme().danger))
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

/// Wraps a kit `PopupMenu` for [`kit_hang`]: carries the menu's debug selector
/// (`<selector> list`) and stops left-presses outside it from reaching controls
/// underneath once the menu's own `on_mouse_down_out` dismisses it.
pub(crate) fn menu_frame(
    selector: String,
    menu: Entity<PopupMenu>,
    cx: &mut Context<Footplate>,
) -> Div {
    div()
        .debug_selector(move || selector.clone())
        .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, cx| {
            this.providers_menu = None;
            cx.stop_propagation();
            cx.notify();
        }))
        .child(menu)
}

/// [`menu_frame`] for a menu over a page that stays live around it (a yard
/// card's in the settings): a press outside it shuts it and goes on to what
/// it lands on, as the card's hand-drawn menu let it, save a press on the
/// control that opened it (`opener`, where it stood), which only shuts it,
/// so that a second press on the ⋯ shuts the menu rather than opening it
/// again. A list the menu opens to the side stands outside this frame, where
/// a press picks from it, so the kit alone shuts a menu that has one.
pub(crate) fn menu_frame_through(
    selector: String,
    menu: Entity<PopupMenu>,
    opener: Option<Bounds<Pixels>>,
    cx: &mut Context<Footplate>,
) -> Div {
    div()
        .debug_selector(move || selector.clone())
        .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            let on_opener = opener.is_some_and(|at| at.contains(&event.position));
            let lists = (this.open_menu.as_ref()).is_some_and(|open| !open.under.is_empty());
            if on_opener || !lists {
                this.providers_menu = None;
            }
            if on_opener {
                cx.stop_propagation();
            }
            cx.notify();
        }))
        .child(menu)
}

/// A list a menu opens to the side, with what it was last made from.
type SideList = (Entity<PopupMenu>, Vec<MenuSign>);

/// Builds a kit `PopupMenu` from `entries`, returning focus to `return_focus`
/// on dismiss, with the lists it opens to the side, in order.
fn build_popup_menu(
    entries: Vec<MenuEntry>,
    return_focus: FocusHandle,
    view: WeakEntity<Footplate>,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<PopupMenu>, Vec<SideList>) {
    let mut lists = Vec::new();
    let mut items = Vec::new();
    for mut entry in entries {
        let under = std::mem::take(&mut entry.more.under);
        let separated = entry.separated;
        let item = match under.is_empty() {
            true => popup_item(entry, view.clone()),
            // The kit makes this menu the list's parent as it draws it.
            false => {
                let signs = menu_signs(&under);
                let (list, _) =
                    build_popup_menu(under, return_focus.clone(), view.clone(), window, cx);
                lists.push((list.clone(), signs));
                PopupMenuItem::submenu(entry.label, list)
            }
        };
        items.push((separated, item));
    }
    let menu = PopupMenu::build(window, cx, move |menu, _, _| {
        fill_menu(
            menu.action_context(return_focus).check_side(Side::Right),
            items,
        )
    });
    (menu, lists)
}

/// `menu` with `items`, each with whether a separator stands over it.
fn fill_menu(menu: PopupMenu, items: Vec<(bool, PopupMenuItem)>) -> PopupMenu {
    let menu = menu.scrollable(items.len() > MENU_LONG);
    (items.into_iter()).fold(menu, |menu, (separated, item)| match separated {
        true => menu.separator().item(item),
        false => menu.item(item),
    })
}

/// The dot of a rail tile, and of the list row that says why it is there:
/// small, in the accent, with no count.
pub(crate) fn rail_dot(selector: &'static str, palette: Palette) -> Div {
    div()
        .debug_selector(move || selector.to_string())
        .flex_none()
        .size(px(RAIL_DOT))
        .rounded_full()
        .bg(palette.accent)
}

/// A dot at a corner of the yard's chip or of the settings' gear, 8 pixels
/// in a ring of the rail's ground two wide, which parts it from what it
/// stands on. Whoever draws it places it.
pub(crate) fn ringed_dot(selector: &'static str, color: Rgba, palette: Palette) -> Div {
    div()
        .absolute()
        .p(px(2.))
        .rounded_full()
        .bg(palette.side)
        .child(
            div()
                .debug_selector(move || selector.to_string())
                .size(px(8.))
                .rounded_full()
                .bg(color),
        )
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
        .tooltip(tip)
        .tab_stop(false)
        .when_some(on_click, |el, click| el.on_click(click));
    div()
        .flex_none()
        .debug_selector(move || selector.clone())
        .child(div().debug_selector(move || state.clone()).child(switch))
}

/// The key a group's ⋯ menu is kept open by, among the Agents view's
/// menus.
pub(crate) fn menu_key(group: &str) -> String {
    format!("group {group}")
}

/// A band's edge where its last act failed: red at half strength over the
/// raised ground (look.md's failure at the row).
pub(crate) fn failed_edge(palette: Palette) -> gpui::Rgba {
    mix(palette.warn, 0.55, palette.raised)
}

impl Footplate {
    /// The open kit `PopupMenu` for `key`, if `sync_menus` has built it.
    pub(crate) fn open_menu_for(&self, key: &str) -> Option<Entity<PopupMenu>> {
        self.open_menu
            .as_ref()
            .filter(|open| open.key == key)
            .map(|open| open.menu.clone())
    }

    /// The entries and `panel_spots` key of the ⋯ menu currently named by
    /// `providers_menu`, if that menu stands on the visible view.
    fn open_menu_spec(&self, key: &str) -> Option<(String, Vec<MenuEntry>)> {
        if let Some(spec) = self.run_menu_spec(key) {
            return Some(spec);
        }
        if self.agents_shown() {
            match self.yard_entry() {
                YardEntry::Groups => {
                    let name = key.strip_prefix("group ")?;
                    let group = name.to_string();
                    let entries = menu_items()
                        .into_iter()
                        .map(|(word, label, _)| {
                            let group = group.clone();
                            MenuEntry {
                                selector: format!("agents group {name} menu {word}"),
                                label: label.to_string(),
                                separated: false,
                                danger: false,
                                disabled: false,
                                act: Box::new(move |this, _, cx| match word {
                                    "edit" => this.edit_group(&group, cx),
                                    _ => this.copy_group_command(&group, cx),
                                }),
                                more: MenuMore::default(),
                            }
                        })
                        .collect();
                    return Some((format!("agents group {name} edit"), entries));
                }
                YardEntry::Routing => {
                    let id = key.strip_prefix("route ")?;
                    let model = self.model.as_ref()?;
                    let stages = routed(model);
                    let shown = shown_stage(&stages, self.agents_stage.as_deref())?;
                    let (stage, rows) = stages.iter().find(|(s, _)| *s == shown)?;
                    if !rows.iter().any(|route| route.id == id) {
                        return None;
                    }
                    let stage = (*stage).to_string();
                    let route_id = id.to_string();
                    let entries = route_menu_items()
                        .into_iter()
                        .map(|(word, label, _, separated)| {
                            let (stage, route_id) = (stage.clone(), route_id.clone());
                            MenuEntry {
                                selector: format!("agents route {id} menu {word}"),
                                label: label.to_string(),
                                separated,
                                danger: word == "delete",
                                disabled: false,
                                act: Box::new(move |this, window, cx| match word {
                                    "group" => {
                                        let group = this.model.as_ref().and_then(|model| {
                                            let stages = routed(model);
                                            let shown =
                                                shown_stage(&stages, this.agents_stage.as_deref())?;
                                            let (_, rows) =
                                                stages.iter().find(|(s, _)| *s == shown)?;
                                            let route =
                                                rows.iter().find(|route| route.id == route_id)?;
                                            Some(
                                                route_group(route, &this.agent_group_names())
                                                    .to_string(),
                                            )
                                        });
                                        if let Some(group) = group {
                                            this.show_group(&group, cx);
                                        }
                                    }
                                    "edit" => this.edit_route(&route_id, window, cx),
                                    "delete" => this.confirm_delete_route(&route_id, cx),
                                    _ => this.copy_route_command(&stage, cx),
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
                YardEntry::Harnesses => {
                    let entries = self.harness_menu(key)?;
                    let kind = key.strip_prefix("harness ")?;
                    return Some((format!("harnesses end {kind}"), entries));
                }
                YardEntry::AgentsYou
                | YardEntry::Connection
                | YardEntry::Telemetry
                | YardEntry::StartAtLogin => {}
            }
        }
        // A yard card's ⋯ menu, while the settings stand on their yards.
        if self.settings_open
            && self.settings.section == Section::Yards
            && let Some(name) = key.strip_prefix("yard ")
        {
            let listed = self.settings.yard(name)?;
            return Some((
                format!("yard menu {name}"),
                super::yards::yard_card_entries(listed),
            ));
        }
        None
    }

    /// At the start of each frame: keeps the kit `PopupMenu` entities for
    /// `providers_menu` and `picture_menu` in sync with footplate's open
    /// state, focusing each when it opens and restoring focus when dropped.
    pub(crate) fn sync_menus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 1. ⋯ menus (`providers_menu`).
        let spec = self.providers_menu.clone().and_then(|key| {
            self.open_menu_spec(&key)
                .map(|(spot, entries)| (key, spot, entries))
        });
        match spec {
            None => {
                self.menu_select_first = false;
                if let Some(old) = self.open_menu.take()
                    && old.menu.focus_handle(cx).contains_focused(window, cx)
                {
                    window.focus(&old.back, cx);
                }
            }
            Some((key, spot, entries)) => {
                let signature = menu_signs(&entries);
                let mut entries = entries;
                let lists = entries.iter().filter(|e| !e.more.under.is_empty()).count();
                let same = (self.open_menu.as_mut()).filter(|open| {
                    open.key == key && open.signature == signature && open.under.len() == lists
                });
                if let Some(open) = same {
                    // What a list to the side holds may come while it stands
                    // open: it changes in its place, where a menu made anew
                    // would shut it.
                    let view = cx.entity().downgrade();
                    let under = (entries.iter_mut())
                        .map(|entry| std::mem::take(&mut entry.more.under))
                        .filter(|under| !under.is_empty());
                    for ((list, signs), under) in open.under.iter_mut().zip(under) {
                        let now = menu_signs(&under);
                        if *signs == now {
                            continue;
                        }
                        *signs = now;
                        let items = (under.into_iter())
                            .map(|entry| (entry.separated, popup_item(entry, view.clone())))
                            .collect();
                        list.update(cx, |list, cx| {
                            list.rebuild(window, cx, |list, _, _| fill_menu(list, items))
                        });
                    }
                } else {
                    let view = cx.entity().downgrade();
                    // The menu beside the line gives the keys back to it.
                    let back = match self.run_menu_open() {
                        true => self.line.focus_handle(cx),
                        false => self.focus.clone(),
                    };
                    let (menu, under) = build_popup_menu(entries, back.clone(), view, window, cx);
                    let entity_key = key.clone();
                    let sub =
                        cx.subscribe_in(&menu, window, move |this, _, _: &DismissEvent, _, cx| {
                            if this.providers_menu.as_deref() == Some(entity_key.as_str()) {
                                this.providers_menu = None;
                                this.open_menu = None;
                                this.menu_select_first = false;
                                cx.notify();
                            }
                        });
                    self.open_menu = Some(OpenMenu {
                        key,
                        signature,
                        under,
                        back,
                        menu,
                        focused: false,
                        _sub: sub,
                    });
                }
                if self.panel_spots.drawn(&spot)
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

        // 2. Picture right-click menu (`picture_menu`).
        let pic = self
            .picture_menu
            .as_ref()
            .map(|p| (p.hash.clone(), p.name.clone()));
        match pic {
            None => {
                if let Some(old) = self.open_picture_menu.take()
                    && old.menu.focus_handle(cx).contains_focused(window, cx)
                {
                    window.focus(&old.previous_focus, cx);
                }
            }
            Some((pic_hash, pic_name)) => {
                let same = self
                    .open_picture_menu
                    .as_ref()
                    .is_some_and(|open| open.hash == pic_hash && open.name == pic_name);
                if !same {
                    let previous_focus = self
                        .open_picture_menu
                        .as_ref()
                        .map(|old| old.previous_focus.clone())
                        .or_else(|| window.focused(cx))
                        .unwrap_or_else(|| self.focus.clone());
                    let (hash, name) = (pic_hash.clone(), pic_name.clone());
                    let entries = vec![MenuEntry {
                        selector: "image menu save".to_string(),
                        label: "Save image".to_string(),
                        separated: false,
                        danger: false,
                        disabled: false,
                        act: Box::new(move |this, _, cx| {
                            this.picture_menu = None;
                            this.save_picture(&hash, &name, cx);
                        }),
                        more: MenuMore::default(),
                    }];
                    let view = cx.entity().downgrade();
                    let (menu, _) =
                        build_popup_menu(entries, previous_focus.clone(), view, window, cx);
                    let entity_hash = pic_hash.clone();
                    let sub =
                        cx.subscribe_in(&menu, window, move |this, _, _: &DismissEvent, _, cx| {
                            if this
                                .picture_menu
                                .as_ref()
                                .is_some_and(|p| p.hash == entity_hash)
                            {
                                this.shut_picture_menu(cx);
                            }
                        });
                    menu.read(cx).focus_handle(cx).focus(window, cx);
                    self.open_picture_menu = Some(OpenPictureMenu {
                        hash: pic_hash,
                        name: pic_name,
                        menu,
                        previous_focus,
                        _sub: sub,
                    });
                }
            }
        }
    }

    /// At the start of each frame: keeps the kit's modal `Dialog` in sync with
    /// footplate's own `about`, `feedback` and `search` state.
    pub(crate) fn sync_dialogs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Bare test windows without the kit's Root have no dialog layer.
        if window.root::<gpui_kit::base::Root>().flatten().is_none() {
            return;
        }
        self.sync_search(window, cx);
        let want = self.about.is_some() || self.feedback.is_some() || self.search.is_some();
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
                } else {
                    dialog
                }
            });
            if let Some(focus) = focus_message {
                window.focus(&focus, cx);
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
    }

    /// What a dialog held is shut, and is that dialog's to fade with. Not
    /// where another of the three still stands: the About card shut over the
    /// Feedback form leaves the dialog to the form. Where no dialog stands it
    /// goes at once.
    pub(super) fn leave_dialog(&self, left: Left) {
        let stands = self.about.is_some() || self.feedback.is_some() || self.search.is_some();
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
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let fix = fix.map(|(kind, next, label)| {
        let fix_selector = format!("{selector} fix");
        let button = Button::new(SharedString::from(fix_selector.clone()))
            .debug_selector(move || fix_selector.clone())
            .outline()
            .label(label);
        match next.card {
            Some((bead, ask)) => button.on_click(cx.listener(move |this, _, _, cx| {
                this.next_act();
                this.open_card(bead.clone(), ask, cx)
            })),
            None => {
                let step = next.step;
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.next_act();
                    this.change(cx, |m| m.provider_step(&kind, step, &[]));
                }))
            }
        }
    });
    let panel_selector = format!("{selector} why");
    let words_selector = format!("{selector} why words");
    div()
        .debug_selector(move || panel_selector.clone())
        .occlude()
        .popover_style(cx)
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
                .font_weight(FontWeight::MEDIUM)
                .text_size(rems(TYPE_LABEL))
                .text_color(palette.warn)
                .child(heading),
        )
        .child(
            div()
                .debug_selector(move || words_selector.clone())
                .text_color(palette.text)
                .child(words.to_string()),
        )
        .children(fix.map(|button| div().pt_1().child(button)))
}

/// What a route band's number stands in, and its "Takes" column at the
/// least and at the most, in pixels (the frame's 26 and 150): the column is
/// as wide as the stage's longest words need between the two, so that the
/// links stand in one place in every band of the page.
const ROUTE_NUM: f32 = 26.;
const TAKES_LEAST: f32 = 150.;
const TAKES_MOST: f32 = 260.;

/// The gap between a route's links, either side of the `›` (the frame's
/// 10), and between a link's lamp and its group (9).
const LINKS_GAP: f32 = 10.;
const LINK_LAMP_GAP: f32 = 9.;

/// A route band's right end, in pixels: its ⋯ in the frame's 40.
const ROUTE_END: f32 = 40.;

/// The advance of one char of the code face at a rem, as a share of it; a
/// face that cannot say has the common share of a mono face.
pub(super) fn mono_share(mono: Option<&SharedString>, cx: &App) -> f32 {
    let system = cx.text_system();
    let face = font(mono.cloned().unwrap_or_else(|| ".SystemUIFont".into()));
    let rem = px(16.);
    system
        .em_advance(system.resolve_font(&face), rem)
        .map_or(0.6, |advance| f32::from(advance) / f32::from(rem))
}

/// The "Takes" column of a stage whose longest words are `longest` chars,
/// each `share` of a rem at the code size: its width in pixels, between the
/// least and the most.
pub(crate) fn takes_column(longest: usize, share: f32) -> f32 {
    let char_width = share * TYPE_CODE * 16.;
    (longest as f32 * char_width + 12.).clamp(TAKES_LEAST, TAKES_MOST)
}

/// One link of a route's band: its lamp, its group in the code face and
/// the line of what the yard says it would do now under it, in red where
/// it is held or used up; a link past the last one the yard judges stands
/// quiet with neither lamp nor line. Under the pointer, its condition and
/// the yard's why.
fn route_link(
    selector: String,
    rung: &Rung<'_>,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    let why_ink = mix(palette.warn, 0.75, palette.text);
    let state_selector = format!("{selector} state");
    let tip = link_tip(rung.when, rung.why);
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .flex()
        .items_center()
        .gap(px(LINK_LAMP_GAP))
        .children(rung.state.lamp().map(|state| lamp(state, palette)))
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_size(rems(TYPE_LABEL))
                        .line_height(rems(VALUE_LINE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(match rung.state {
                            LinkState::Quiet => palette.faint,
                            _ => palette.text,
                        })
                        .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                        .child(rung.group.to_string()),
                )
                .children(rung.state.words().map(|words| {
                    let says = format!("{state_selector}: {words}");
                    div()
                        .debug_selector(move || state_selector.clone())
                        .child(div().debug_selector(move || says.clone()).child(words))
                        .whitespace_nowrap()
                        .text_size(rems(CAPTION))
                        .line_height(rems(CAPTION_LINE))
                        .text_color(match rung.state {
                            LinkState::Held(_) | LinkState::UsedUp(_) => why_ink,
                            _ => palette.faint,
                        })
                })),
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

/// The pill of the Routing page's head (the frame's H4): who takes a plain
/// task in the stage now, its lamp first, in a small outline `Tag`.
fn answer_pill(answer: &PlainTask, palette: Palette) -> Div {
    let tag = Tag::custom(
        palette.raised.into(),
        palette.text.into(),
        palette.strong.into(),
    )
    .outline()
    .rounded_full()
    .small()
    .gap_1p5()
    .whitespace_nowrap()
    .child(lamp(answer.lamp(), palette))
    .child(
        div()
            .debug_selector({
                let words = format!("agents plain {}", answer.words());
                move || words.clone()
            })
            .child(answer.words()),
    );
    div()
        .debug_selector(|| "agents plain".to_string())
        .flex_none()
        .child(tag)
}

impl Footplate {
    /// A route as its band (the frame's H3): its number in the order the
    /// yard tries it, "Takes" over what it takes, its links left to right
    /// with a `›` between, and its ⋯ at the right end with its menu
    /// floating under it while it stands open. The keys' edge is the
    /// accent's.
    fn route_band(
        &self,
        place: usize,
        route: &Route,
        takes: f32,
        mono: Option<&SharedString>,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> Div {
        let id = route.id.clone();
        let selector = format!("agents route {id}");
        let open = self.providers_menu.as_deref() == Some(route_menu_key(&id).as_str());
        let focused = self.agents_band.as_deref() == Some(id.as_str());
        let at = chrono::Local::now();
        let rungs = ladder(route, &at);
        let mut links = div()
            .debug_selector({
                let selector = format!("{selector} links");
                move || selector.clone()
            })
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_y_1();
        for (at, rung) in rungs.iter().enumerate() {
            if at > 0 {
                links = links.child(
                    div()
                        .flex_none()
                        .mx(px(LINKS_GAP))
                        .text_size(rems(TYPE_LABEL))
                        .text_color(palette.faint)
                        .child("\u{203a}"),
                );
            }
            links = links.child(route_link(
                format!("{selector} link {at}"),
                rung,
                mono,
                palette,
            ));
        }
        let words = takes_words(route);
        let whole = words.clone();
        let takes_cell = div()
            .id(SharedString::from(format!("{selector} takes")))
            .debug_selector({
                let selector = format!("{selector} takes");
                move || selector.clone()
            })
            .flex_none()
            .w(px(takes))
            .pr_3()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(rems(CAPTION))
                    .line_height(rems(CAPTION_LINE))
                    .text_color(palette.faint)
                    .child("Takes"),
            )
            .child(
                div()
                    .debug_selector({
                        let selector = format!("{selector} takes value");
                        move || selector.clone()
                    })
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_CODE))
                    .line_height(rems(VALUE_LINE))
                    .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                    .child(words),
            )
            .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx));
        // The ⋯ stands selected while its menu, its band's panel or its
        // popover does.
        let key = route_menu_key(&id);
        let panel = self.route_band_panel(&id, palette, cx);
        let float = self.route_band_float(&id, palette, cx);
        let menu = open
            .then(|| self.open_menu_for(&key))
            .flatten()
            .map(|popup| menu_frame(format!("{selector} menu list"), popup, cx));
        let filled = open || panel.is_some() || float.is_some();
        let dots = dots_control(
            format!("{selector} menu"),
            filled,
            cx.listener({
                let id = id.clone();
                move |this, _, _, cx| this.toggle_route_menu(&id, cx)
            }),
        );
        let end = div()
            .flex_none()
            .w(px(ROUTE_END))
            .flex()
            .justify_end()
            .child(kit_hang(
                dots,
                format!("agents route {id} edit"),
                &self.panel_spots,
                panel.or(float).or(menu),
            ));
        band_shell(selector.clone(), Tone::Plain, palette)
            .when(open, |el| el.bg(palette.hover).border_color(palette.strong))
            .when(focused, |el| el.border_color(palette.accent))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .min_h(px(GROUP_FACE))
                    .py_1()
                    .px_3()
                    .child(
                        div()
                            .flex_none()
                            .w(px(ROUTE_NUM))
                            .text_size(rems(CAPTION))
                            .text_color(palette.faint)
                            .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                            .child((place + 1).to_string()),
                    )
                    .child(takes_cell)
                    .child(links)
                    .child(end),
            )
    }

    /// The "Routing" entry: one stage's routes, the stage picked under the
    /// entry in the list column (`picked`, else the first), each a band, in
    /// the order the yard tries them. The routes are the yard's own that
    /// name an agent group, by stage in the order the flows serve their
    /// stages. Where the yard has none, a line says so. The stage and who
    /// takes a plain task in it stand in the pane's head.
    fn routing_page(
        &self,
        body: Stateful<Div>,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> Stateful<Div> {
        let mono = select::mono(cx);
        let mut body = read_lines(
            body,
            "agents asking",
            model::ROUTES_TOO_OLD,
            Read {
                out: model.routes_asking(),
                read: model.routes().is_some(),
                notice: model.routes_notice(),
                unserved: model.routes_unserved(),
            },
            palette,
            0.,
        );
        let stages = routed(model);
        if model.routes().is_some() && stages.is_empty() {
            body = body.child(quiet("agents routes none", NO_ROUTES.to_string(), palette));
        }
        let shown = shown_stage(&stages, self.agents_stage.as_deref());
        let Some((_, rows)) = stages.iter().find(|(stage, _)| Some(*stage) == shown) else {
            return body;
        };
        let longest = rows
            .iter()
            .map(|route| takes_words(route).chars().count())
            .max()
            .unwrap_or(0);
        let takes = takes_column(longest, mono_share(mono.as_ref(), cx));
        let ids: Vec<String> = rows.iter().map(|route| route.id.clone()).collect();
        body = body.children(self.route_failed_line(&ids, palette));
        let bands: Vec<Div> = rows
            .iter()
            .enumerate()
            .map(|(place, route)| self.route_band(place, route, takes, mono.as_ref(), palette, cx))
            .collect();
        body.children(bands)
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
            unlisted: Vec::new(),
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

    #[test]
    fn the_item_says_how_many_kinds_need_the_person_and_marks_it_for_a_live_yard_only() {
        // Its name, and the key that opens it.
        assert_eq!(tip(true, 0), format!("Config ({SECONDARY}+shift+y)"));
        assert_eq!(
            tip(true, 1),
            format!("Config ({SECONDARY}+shift+y): 1 needs you")
        );
        assert_eq!(
            tip(true, 3),
            format!("Config ({SECONDARY}+shift+y): 3 need you")
        );
        // A yard that is away says so, whatever it last read.
        assert_eq!(
            tip(false, 3),
            format!("Config ({SECONDARY}+shift+y): the yard is away")
        );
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
        assert_eq!(providers_count(0, 0), "none in use");
        assert_eq!(providers_count(5, 0), "5 in use");
        assert_eq!(providers_count(5, 1), "5 in use \u{b7} 1 needs you");
        assert_eq!(providers_count(2, 3), "2 in use \u{b7} 3 need you");
        assert_eq!(groups_count(0, 0), "none");
        assert_eq!(groups_count(1, 0), "1 group");
        assert_eq!(groups_count(12, 2), "12 groups \u{b7} 2 paused");
        assert_eq!(routes_count(0), "the yard default \u{b7} none");
        assert_eq!(routes_count(1), "the yard default \u{b7} 1 route");
        assert_eq!(routes_count(13), "the yard default \u{b7} 13 routes");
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
        let builders = herdr("builders", "claude", "opus", "roles/builder.md", 3);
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
        // The account it runs on, where the yard tells it, with why one
        // cannot be told under the pointer.
        let mut telling = providers.clone();
        telling.accounts = Some(vec![Account {
            label: "Anthropic".into(),
            name: "not known".into(),
            unknown: "the env file line 1: want KEY=VALUE".into(),
            groups: vec!["builders".into()],
            ..Default::default()
        }]);
        let fields = group_fields(&builders, Some(&telling));
        assert_eq!(
            pairs(&fields)[..2],
            [
                ("Harness", "Claude Code"),
                ("Account", "Anthropic \u{b7} not known"),
            ]
        );
        assert_eq!(
            fields[1].tooltip.as_deref(),
            Some("Anthropic \u{b7} not known: the env file line 1: want KEY=VALUE")
        );
        assert_eq!(columns(Some(&telling)), COLUMNS);
        assert_eq!(columns(Some(&providers)), COLUMNS_BARE);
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
        assert_eq!(fields[2].value, "none");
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

    /// A manual group's members begin where the model does in every other
    /// band and are as wide as the model's and the prompt's columns, with the
    /// account's column empty before them.
    #[gpui::test]
    fn a_manual_group_s_members_stand_over_the_model_and_the_prompt(cx: &mut gpui::TestAppContext) {
        struct Bands;
        impl Render for Bands {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut telling = providers();
                telling.accounts = Some(vec![Account {
                    groups: vec!["builders".into()],
                    ..Default::default()
                }]);
                let builders = herdr("builders", "claude", "opus", "builder.md", 1);
                let elders = Group {
                    members: vec!["jo".into(), "sam".into()],
                    ..group("elders", "manual", 5)
                };
                div()
                    .w(px(900.))
                    .children([builders, elders].iter().map(|group| {
                        piece_band(
                            Piece {
                                selector: group.name.clone(),
                                name: &group.name,
                                width: Some(NameColumn { width: NAME_LEAST }),
                                lamp: Some(Lamp::Ok),
                                under: None,
                                tone: Tone::Plain,
                                fields: group_fields(group, Some(&telling)),
                                columns: columns(Some(&telling)),
                                height: (GROUP_FACE, GROUP_PAD),
                                right: None,
                                edge: None,
                            },
                            None,
                            Palette::of(crate::theme::Look::Dark, gpui::WindowAppearance::Dark),
                        )
                    }))
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Bands);
        cx.run_until_parked();
        let mut at = |selector| cx.debug_bounds(selector).expect(selector);
        let (model, prompt) = (at("builders model"), at("builders prompt"));
        assert!(at("builders account").right() < model.left());
        let members = at("elders members");
        assert_eq!(
            (members.left(), members.right()),
            (model.left(), prompt.right())
        );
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
                "Sign in to Codex\u{2026}"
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
        assert_eq!(fix.2, "Sign in to Claude Code\u{2026}");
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
        assert_eq!(prompt_words(""), "none");
        // The crew members, the kinds in the yard's order.
        let providers = providers();
        let listed = crew(&providers);
        assert_eq!(listed.len(), 1);
        assert_eq!(
            pairs(&crew_fields(&listed[0], &[])),
            [("Harness", "Claude Code"), ("Model", "opus")]
        );
        // Its main session's account, and the others under the pointer.
        let account = |name: &str| Account {
            label: "Anthropic".into(),
            name: name.into(),
            ..Default::default()
        };
        let (studio, ada) = (account("jo@studio.example"), account("ada's key"));
        let fields = crew_fields(&listed[0], &[&studio, &ada]);
        assert_eq!(
            pairs(&fields)[1],
            ("Account", "Anthropic \u{b7} jo@studio.example")
        );
        assert_eq!(
            fields[1].tooltip.as_deref(),
            Some("Anthropic \u{b7} jo@studio.example\nalso Anthropic \u{b7} ada's key")
        );
        let bare = Use {
            kind: &providers.kinds[1],
            name: "signalman",
            model: "",
        };
        assert_eq!(crew_fields(&bare, &[])[1].value, DEFAULT_MODEL);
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
                Some("paused".to_string()),
                Some("held \u{b7} Weekly over pace".to_string()),
                Some("paused".to_string()),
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
        assert_eq!(drawn[0].2.words().as_deref(), Some("not known now"));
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
    #[test]
    fn the_name_column_holds_the_longest_name_where_the_band_has_the_room() {
        // A mono face's char is 0.6 of a rem: 13 chars at the name size.
        let short = fit_names(13, 0.6, 20.);
        assert!((short.width - (17. / 16. + 0.25 + 13. * 0.6 * TYPE_LABEL)).abs() < 1e-4);
        // A long name in a narrow room: the room.
        let long = fit_names(34, 0.6, 10.);
        assert_eq!(long.width, 10.);
        // No room at all: the least column.
        assert_eq!(fit_names(34, 0.6, 2.).width, NAME_LEAST);
        // The room of a band in the pane a 1200 window leaves beside the
        // view's 220 list: enough for the 34-character name in the shot.
        let pane = (1200. - 64. - 220.) / 16.;
        let room = name_room(pane, COLUMNS_BARE);
        assert!(room * 16. > 290. && room * 16. < 310., "{}", room * 16.);
        assert!(fit_names(34, 0.62, room).width <= room);
        // The account's column leaves a name of a dozen chars its room.
        let room = name_room(pane, COLUMNS);
        assert!(room * 16. > 125. && room * 16. < 140., "{}", room * 16.);
        assert!(fit_names(12, 0.62, room).width <= room);
        // A pane twice as wide holds the longest name whole.
        let wide = name_room(1900. / 16., COLUMNS);
        assert!(fit_names(34, 0.6, wide).width < wide);
    }

    /// The Routing entry lists a route where a link of it names an agent
    /// group, or a group the yard's groups do not have: one whose every
    /// group is a script's or a person's is not the agents' to read, and a
    /// `wait` names no group.
    #[test]
    fn a_route_is_listed_where_a_link_names_an_agent_group() {
        let groups = vec![
            herdr("builders", "claude", "", "", 2),
            group("line-script", "exec", 1),
            group("elders", "manual", 1),
        ];
        let chain = |first: &str, others: &[&str]| Route {
            otherwise: others.iter().map(|name| link(name, "")).collect(),
            ..route("r", "new", first)
        };
        assert!(agent_route(&chain("builders", &[]), &groups));
        assert!(agent_route(&chain("elders", &["builders"]), &groups));
        assert!(!agent_route(&chain("line-script", &[]), &groups));
        assert!(!agent_route(
            &chain("elders", &["line-script", WAIT]),
            &groups
        ));
        // A group not read, or not yet: it may be an agent's.
        assert!(agent_route(&chain("ghost", &[]), &groups));
        assert!(agent_route(&chain("line-script", &[]), &[]));
    }

    /// Each state the yard says reads in the drawing's words with its lamp:
    /// green where it takes, red where it is held or used up (with the
    /// reset in local time), hollow where it is paused or not known; a state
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
            (Some("takes now"), Some(Lamp::Ok))
        );
        let held = state(
            "held",
            "Claude's Weekly window is 38% used, the route asks under target 17% + 10",
            &resets,
        );
        assert_eq!(
            (held.words().as_deref(), held.lamp()),
            (Some("held \u{b7} Weekly over pace"), Some(Lamp::Failed))
        );
        assert_eq!(state("held", "", "").words().as_deref(), Some("held"));
        let paused = state("paused", "", "");
        assert_eq!(
            (paused.words().as_deref(), paused.lamp()),
            (Some("paused"), Some(Lamp::Paused))
        );
        let until = when(&resets, &at);
        assert!(!until.is_empty());
        let used = state("used_up", "Claude's 5h window is 100% used", &resets);
        assert_eq!(used, LinkState::UsedUp(until.clone()));
        assert_eq!(
            (used.words(), used.lamp()),
            (Some(format!("used up until {until}")), Some(Lamp::Failed))
        );
        assert_eq!(state("used_up", "", "").words().as_deref(), Some("used up"));
        let unknown = state("unknown", "the limits of builders were not known", "");
        assert_eq!(
            (unknown.words().as_deref(), unknown.lamp()),
            (Some("not known now"), Some(Lamp::Off))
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

    /// Who takes a plain task: the first route of the stage that sets no
    /// filter, by its `now`: the group of the link that takes, not known
    /// where it ends at a link the yard cannot judge, waits where it ends at
    /// its wait or runs out; no route where none sets no filter, and nothing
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
        assert_eq!(plain_task(&[&urgent, &waits]), Some(PlainTask::Waits));
        assert_eq!(PlainTask::Waits.words(), "a plain task: waits");
        assert_eq!(PlainTask::Waits.lamp(), Lamp::Failed);
        // A chain that runs out with none taking waits too.
        let ran_out = plain(vec![held.clone(), now("muse-builders", "paused", "")]);
        assert_eq!(plain_task(&[&ran_out]), Some(PlainTask::Waits));
        let takes = plain(vec![now("builders", "takes", "")]);
        let answer = plain_task(&[&urgent, &takes]).unwrap();
        assert_eq!(answer, PlainTask::Takes("builders".into()));
        assert_eq!(answer.words(), "a plain task: \u{2192} builders");
        assert_eq!(answer.lamp(), Lamp::Ok);
        let unknown = plain(vec![now(
            "builders",
            "unknown",
            "the limits of builders were not known",
        )]);
        let answer = plain_task(&[&unknown]).unwrap();
        assert_eq!(
            (answer.words().as_str(), answer.lamp()),
            ("a plain task: not known", Lamp::Off)
        );
        // The first plain route is the one the yard picks.
        assert_eq!(
            plain_task(&[&takes, &waits]),
            Some(PlainTask::Takes("builders".into()))
        );
        let answer = plain_task(&[&urgent]).unwrap();
        assert_eq!(
            (answer.words().as_str(), answer.lamp()),
            ("a plain task: no route", Lamp::Off)
        );
        // A yard from before `now`: no answer at all.
        let old = route("r-old", "new", "builders");
        assert_eq!(plain_task(&[&old]), None);
        assert_eq!(plain_task(&[]), None);
    }

    /// A route's menu opens Agent groups at the first of its groups that
    /// band draws, and copies the stage's routes as the yard lists them,
    /// the stage quoted for a shell where it needs it.
    #[test]
    fn a_route_s_menu_shows_its_group_and_copies_its_stage_s_list() {
        let agents = vec!["builders".to_string(), "muse-builders".to_string()];
        let chain = Route {
            otherwise: vec![link("builders", ""), link("muse-builders", "")],
            ..route("r-1", "new", "elders")
        };
        assert_eq!(route_group(&chain, &agents), "builders");
        assert_eq!(route_group(&route("r-2", "new", "ghost"), &agents), "ghost");
        assert_eq!(route_command("new"), "yardr route list --stage new");
        assert_eq!(
            route_command("it's new"),
            "yardr route list --stage 'it'\\''s new'"
        );
        assert_eq!(
            route_menu_items().map(|(word, label, _, separated)| (word, label, separated)),
            [
                ("group", "Show its group", false),
                ("copy", "Copy command", false),
                ("edit", "Edit links\u{2026}", false),
                ("delete", "Delete route\u{2026}", true)
            ]
        );
        assert_eq!(route_menu_items()[0].2, "G");
        // The Takes column holds the frame's 150 at the least, the stage's
        // longest words where they need more, and no more than its most.
        let width = takes_column(10, 0.6);
        assert_eq!(width, TAKES_LEAST);
        let width = takes_column(30, 0.6);
        assert!(width > TAKES_LEAST && width < TAKES_MOST, "{width}");
        assert_eq!(takes_column(80, 0.6), TAKES_MOST);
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
        // A model back to the harness's own: unset, over the one read.
        let edit = with(&|now| now.model = String::new()).unwrap();
        assert_eq!(edit.unset, vec!["model"]);
        assert_eq!(edit.expect, serde_json::json!({"model": "opus"}));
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
    #[test]
    fn the_edit_panel_lists_what_changed_and_offers_the_default_and_the_listed() {
        let read = Settings {
            model: String::new(),
            effort: "high".into(),
            limit: 1,
        };
        let now = Settings {
            model: "opus".into(),
            effort: String::new(),
            limit: 2,
        };
        assert_eq!(
            edit_rows(&read, &now),
            vec![
                ("Model", "harness default".to_string(), "opus".to_string()),
                ("Effort", "high".to_string(), "harness default".to_string()),
                ("At once", "1".to_string(), "2".to_string()),
            ]
        );
        assert!(edit_rows(&read, &read).is_empty());
        let listed = vec!["fable".to_string(), "opus".to_string()];
        assert_eq!(model_choices("opus", &listed), vec!["", "fable", "opus"]);
        assert_eq!(
            model_choices("o3", &listed),
            vec!["", "o3", "fable", "opus"]
        );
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
