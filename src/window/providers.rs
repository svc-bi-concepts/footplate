//! The Providers page of the Agents view: the open yard's harness kinds as
//! the yard's `Providers` call answers them, and what its store says of its
//! providers as `ProviderStatus` does, read, with a row's steps asked of the
//! yard. "Providers" is what is available: what needs the person first (a
//! sign-in lost, a usage window used up, a kind whose agent lists no models),
//! then a row for each provider that a group or crew member burns: its name
//! and plan, its usage windows, each kind that reaches it (the models its
//! agent lists behind the pointer) and how much it is used, with its ⋯ menu
//! and its switch at the end, and what needs the person whole under them;
//! then the kinds not in use, a group of their own, and one line for the
//! kinds the yard cannot bring in. The
//! rail's item, the list column and the other two pages are
//! [`super::agents`]'s. The rows are plain functions of the reads, tested
//! with no screen; the model decides what needs the person
//! ([`Model::providers_needing`]) and when the yard is asked.

use std::fmt::Display;

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use gpui::{
    AnyElement, Context, Div, Entity, MouseButton, Rgba, SharedString, Stateful, div, prelude::*,
    px, relative, rems,
};
use gpui_kit::component::{Disableable as _, menu::PopupMenu};

use super::Footplate;
use super::agents::{
    BAND_END, CELL_GAP, CONFIRM_TALL, END_GAP, Hang, MARK_BOX, MARK_ROOM, MenuEntry, MenuMore,
    PanelSpots, Question, RowState as RowFill, WHY_TALL, confirm_popover, dots_control, kit_hang,
    menu_frame, menu_on_right_press, own_press, page_group, page_row, switch_control, why_panel,
};
use super::keys::{Row, row};
use super::metrics::{PANE_SIDE, TABLE_MAX, ledger_fits};
use super::ui::{self, status_mark, text_measured};
use super::words::{capital, lamp_color, lamp_shape};
use super::yard::YardEntry;
use crate::api::{
    LimitWindow, ProviderKind, ProviderLimits, ProviderStatus, ProviderUse, Providers,
};
use crate::model::{self, AMBIENT, Model, Need, ProviderStep, StepCard, why_failed};
use crate::select::{self, Tooltip};
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META};

/// What a group's or a crew member's model says where it names none: the
/// harness's own default applies.
pub(crate) const DEFAULT_MODEL: &str = "harness default";

/// The one quiet line while the yard is asked, over what was read or alone.
pub(crate) const ASKING: &str = "Asking the yard";

/// What a provider's block says where the source could not read its usage:
/// the source's own words stand behind the pointer.
const USAGE_NOT_READ: &str = "Usage not read";

/// How long after a provider was asked its numbers stand with no word of
/// their age: they are asked for every ten minutes while the window is in
/// front, and an answer can take half a minute.
const FRESH: TimeDelta = TimeDelta::minutes(15);

/// How strong a kept number's bar or ring is drawn, and those of a yard that
/// is away.
const KEPT_FAINT: f32 = 0.45;

/// What stands before the yard's words of why kept numbers are not newer.
pub(crate) const NEWER_FAILED: &str = "newer read failed";

/// What a provider's usage says where the yard has its answers and none
/// tells of a window: the source read it, and the provider knows of no limit.
const NO_LIMITS: &str = "No limits known";

/// What a row signed in and on that no stage uses says, alone and after the
/// name of the one kind of several it is said of.
const UNSTAGED: &str = "No stage uses it yet";
const UNSTAGED_AFTER: &str = "no stage uses it yet";

/// What stands for a step whose card is open: a press opens it.
pub(crate) const OPEN_IN_DECIDE: &str = "Open in Decide";

/// What a kind says that is not on the yard's machine and that the yard has
/// the file to install from.
const NOT_INSTALLED: &str = "Not installed, the yard can install it on this machine";

/// The label over the kinds the yard can bring in.
const NOT_IN_USE: &str = "Not in Use";

/// A kind's name for people: the harness's label, its kind where the yard
/// sent none.
pub(crate) fn label(kind: &ProviderKind) -> &str {
    match kind.label.is_empty() {
        true => &kind.kind,
        false => &kind.label,
    }
}

/// A provider word as people read it: the maker the yard's table gives it
/// (`Anthropic` for `claude`), and the word as it comes where the table has
/// none. The one place a provider word is turned into words.
pub(crate) fn provider_label<'a>(providers: &'a Providers, word: &'a str) -> &'a str {
    providers
        .providers
        .iter()
        .find(|known| known.name == word && !known.label.is_empty())
        .map_or(word, |known| &known.label)
}

/// What a block is of. A word is the provider as the yard's uses name it, so
/// two words of one maker are two blocks; what a use names no word of falls
/// where it fell before the yard named any: with the harness's maker, or
/// alone where it has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key<'a> {
    /// A provider word a group or crew member burns (`claude`).
    Word(&'a str),
    /// The maker of the harness (`Anthropic`).
    Maker(&'a str),
    /// A harness with no maker of its own, standing alone: its kind.
    Kind(&'a str),
}

/// One provider's block: the kinds that reach it and are in use, in the
/// yard's order. A kind stands in the block of each provider its groups and
/// crew members burn, so a harness that reaches several stands in several.
pub(crate) struct Block<'a> {
    key: Key<'a>,
    head: &'a str,
    pub kinds: Vec<&'a ProviderKind>,
}

impl<'a> Block<'a> {
    /// The block's head: the provider by its maker where the yard names one
    /// for the word, the word as it comes where not, and for a harness with
    /// no maker of its own, its label.
    pub fn head(&self) -> &'a str {
        self.head
    }

    /// What names the block among the others, which the head does not: two
    /// words of one maker are two blocks under one head.
    fn id(&self) -> String {
        match self.key {
            Key::Word(word) => format!("word {word}"),
            Key::Maker(maker) => format!("maker {maker}"),
            Key::Kind(kind) => format!("kind {kind}"),
        }
    }
}

/// The blocks a kind in use stands in, each with its head: one for each
/// provider its groups and crew members burn, in the order they come, and
/// the block it stood in before the yard named providers where a use of it
/// names none, or where no use is there to say.
fn stands_in<'a>(providers: &'a Providers, kind: &'a ProviderKind) -> Vec<(Key<'a>, &'a str)> {
    let mut words: Vec<&str> = Vec::new();
    let mut bare = false;
    for used in kind.groups.iter().chain(&kind.crew) {
        match used.provider.as_str() {
            "" => bare = true,
            word if !words.contains(&word) => words.push(word),
            _ => {}
        }
    }
    let mut stands: Vec<(Key, &str)> = words
        .into_iter()
        .map(|word| (Key::Word(word), provider_label(providers, word)))
        .collect();
    if bare || stands.is_empty() {
        stands.push(match kind.provider.is_empty() {
            false => (Key::Maker(&kind.provider), &kind.provider),
            true => (Key::Kind(&kind.kind), label(kind)),
        });
    }
    stands
}

/// The blocks of one read: a block for each provider that a kind in use
/// reaches, in the order its first such kind comes. A kind that reaches two
/// providers stands in both.
pub(crate) fn blocks(providers: &Providers) -> Vec<Block<'_>> {
    let mut blocks: Vec<Block> = Vec::new();
    for kind in providers.kinds.iter().filter(|kind| kind.in_use) {
        for (key, head) in stands_in(providers, kind) {
            match blocks.iter_mut().find(|block| block.key == key) {
                Some(block) => block.kinds.push(kind),
                None => blocks.push(Block {
                    key,
                    head,
                    kinds: vec![kind],
                }),
            }
        }
    }
    blocks
}

/// The kinds the yard does not run and cannot bring in, in its order: the
/// ones a row of their own under "Not in use" leaves to the quiet line.
pub(crate) fn idle(providers: &Providers) -> Vec<&ProviderKind> {
    providers
        .kinds
        .iter()
        .filter(|kind| !kind.in_use && !offered(kind))
        .collect()
}

/// Whether a kind not in use has a row of its own under "Not in use": the
/// yard can bring it in today, since it is installed or has a file to fetch,
/// and it has a way to sign in. A yard from before it said sends neither,
/// and none has.
pub(crate) fn offered(kind: &ProviderKind) -> bool {
    !kind.in_use && (kind.installed.unwrap_or(false) || kind.fetch) && !kind.ways.is_empty()
}

/// The kinds that have a row of their own under "Not in use", in the yard's
/// order.
pub(crate) fn not_in_use(providers: &Providers) -> Vec<&ProviderKind> {
    providers
        .kinds
        .iter()
        .filter(|kind| offered(kind))
        .collect()
}

/// How a kind signs in, in a row's words: by a subscription (a way of its
/// own login), by a key (the yard's `API key`), or by either. Nothing where
/// it names no way.
pub(crate) fn ways_words(ways: &[String]) -> &'static str {
    let key = |way: &String| way.to_lowercase().ends_with("key");
    match (ways.iter().any(|way| !key(way)), ways.iter().any(key)) {
        (true, true) => "Subscription or key",
        (true, false) => "Subscription",
        (false, true) => "Key",
        (false, false) => "",
    }
}

/// What a row says of a kind's way to being used: its three lamps, the next
/// step it offers, the steps its menu offers, and whether no stage uses it
/// though it is signed in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowState {
    pub installed: bool,
    pub signed_in: bool,
    pub in_use: bool,
    /// The one step the row offers, where it offers any.
    pub next: Option<Next>,
    /// The steps of the row's menu, in the order they stand: what the kind
    /// can take now, which is none until the yard has said what is paused.
    pub menu: Vec<Next>,
    /// Signed in and on, and no group of it is named by a route: no stage's
    /// bead reaches it. A kind turned off says nothing of it: no bead reaches
    /// it either way.
    pub unstaged: bool,
}

/// A row's next step, and the open card that stands for it already, by bead
/// and ask, where one does: the row then says "in Decide" and opens it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Next {
    pub step: ProviderStep,
    pub card: Option<(String, u64)>,
}

/// The state of a kind's row, from what the yard said of the kind, what needs
/// the person, the groups the status says are paused, and the open cards that
/// stand for a step. The next step is the first that applies: signing in
/// again where the kind's sign-in was lost, installing where it is not
/// installed and the yard has a file for it, signing in where it is
/// installed, has a way and is not signed in, and none otherwise; a yard from
/// before it said offers none. The menu's steps are [`menu_steps`]'s.
pub(crate) fn row_state(
    kind: &ProviderKind,
    needing: &[Need],
    status: Option<&ProviderStatus>,
    cards: &[StepCard],
) -> RowState {
    let signed_out = needing
        .iter()
        .any(|need| matches!(need, Need::SignedOut { kind: out, .. } if *out == kind.kind));
    let installed = kind.installed.unwrap_or(false);
    let signed_in = !kind.signed_in.is_empty();
    // `SignedOut` predates these fields. Keep an old yard's cause visible,
    // but do not offer a write it cannot serve.
    let step = if kind.installed.is_none() {
        None
    } else if signed_out {
        Some(ProviderStep::SignInAgain)
    } else if !installed && kind.fetch {
        Some(ProviderStep::Install)
    } else if can_sign_in(kind) && !signed_in {
        Some(ProviderStep::SignIn)
    } else {
        None
    };
    // The same gate for the menu: a yard from before the fields serves none
    // of these steps, and what is paused is the status's to say.
    let menu = match (kind.installed, status) {
        (Some(_), Some(status)) => menu_steps(kind, status),
        _ => Vec::new(),
    };
    // On where the menu offers no Turn on; a yard from before the menu's
    // fields offers none, so its kind reads as on, as it did.
    let on = !menu.contains(&ProviderStep::On);
    let routed = kind.groups.iter().any(|group| group.routed);
    RowState {
        installed,
        signed_in,
        in_use: kind.in_use,
        next: step.map(|step| next(&kind.kind, step, cards)),
        menu: menu
            .into_iter()
            .map(|step| next(&kind.kind, step, cards))
            .collect(),
        unstaged: signed_in && on && !routed,
    }
}

/// Whether the yard can sign `kind` in: it is installed and has a way to.
/// The row's Sign in stands on it, and so does a band's Sign in again…,
/// which the yard takes whatever it believes of the sign-in.
pub(crate) fn can_sign_in(kind: &ProviderKind) -> bool {
    kind.installed == Some(true) && !kind.ways.is_empty()
}

/// The steps a kind's menu offers, in the order they stand, from the groups
/// of it the status says are paused: Turn off while a group of it works, Turn
/// on once every one is paused, and with it Remove sign-in where the kind is
/// signed in. A kind no group runs is off too, as the yard counts it, so it
/// offers Remove sign-in alone; it has nothing to turn on or off. A crew
/// member that runs the kind does not hold either back: the yard refuses
/// Turn off and Remove sign-in in one line that says which member to move,
/// and the row shows it.
pub(crate) fn menu_steps(kind: &ProviderKind, status: &ProviderStatus) -> Vec<ProviderStep> {
    let paused = |group: &ProviderUse| {
        status
            .paused
            .iter()
            .any(|paused| paused.group == group.name && paused.kind == kind.kind)
    };
    let off = kind.groups.iter().all(paused);
    let mut steps = Vec::new();
    if !kind.groups.is_empty() {
        steps.push(match off {
            true => ProviderStep::On,
            false => ProviderStep::Off,
        });
    }
    if off && !kind.signed_in.is_empty() {
        steps.push(ProviderStep::Remove);
    }
    steps
}

/// A step of `kind` with the open card that stands for it, where one does.
pub(crate) fn next(kind: &str, step: ProviderStep, cards: &[StepCard]) -> Next {
    Next {
        step,
        card: cards
            .iter()
            .find(|card| card.kind == kind && card.step == step.word())
            .map(|card| (card.bead.clone(), card.ask)),
    }
}

/// One crew member that runs a kind: a band of the Agent groups entry's Crew
/// section.
pub(crate) struct Use<'a> {
    pub kind: &'a ProviderKind,
    pub name: &'a str,
    /// Empty where the harness's own default applies.
    pub model: &'a str,
}

impl Use<'_> {
    /// The model as the band says it.
    pub fn model_words(&self) -> &str {
        match self.model.is_empty() {
            true => DEFAULT_MODEL,
            false => self.model,
        }
    }
}

/// Every crew member that runs a harness kind, the kinds in the yard's order
/// and each kind's members in theirs.
pub(crate) fn crew(providers: &Providers) -> Vec<Use<'_>> {
    providers
        .kinds
        .iter()
        .flat_map(|kind| {
            kind.crew.iter().map(move |used| Use {
                kind,
                name: &used.name,
                model: &used.model,
            })
        })
        .collect()
}

/// Each harness has its own list and, where the yard kept an earlier
/// list, its own quiet line under it.
fn models_tip(kind: &ProviderKind) -> (String, Option<String>) {
    let models = match (kind.models_unknown.is_empty(), kind.models.is_empty()) {
        (false, _) => format!("not listed ({})", kind.models_unknown),
        (true, true) => "none listed".to_string(),
        (true, false) => kind.models.join(" \u{b7} "),
    };
    let earlier = (!kind.models_earlier.is_empty())
        .then(|| format!("models from an earlier read: {}", kind.models_earlier));
    (format!("{}: {models}", label(kind)), earlier)
}

/// The quiet line under the bands: the kinds not in use that the yard
/// cannot bring in, by label.
pub(crate) fn idle_line(kinds: &[&ProviderKind]) -> String {
    let labels: Vec<&str> = kinds.iter().map(|kind| label(kind)).collect();
    format!("Not brought in by this yard: {}.", labels.join(", "))
}

/// The `limits` rows of the yard's status that a block shows, each once, in
/// the yard's order: for a block of a provider word, the rows that name the
/// word, and for a block of a maker or of a harness alone, the rows of the
/// words its kinds map to. A kind maps to a word through the status's
/// `kinds`, which is the yard's own: the word of the source that says the
/// kind's limits, none where no source does. Two kinds that burn one word,
/// or map to it, show its row once. A group's own login is not told apart:
/// the yard maps by kind and provider word alone, so every row of the word
/// shows.
pub(crate) fn block_limits<'a>(
    block: &Block<'_>,
    status: &'a ProviderStatus,
) -> Vec<&'a ProviderLimits> {
    let words = block_words(block, Some(status));
    status
        .limits
        .iter()
        .filter(|row| words.contains(&row.provider.as_str()))
        .collect()
}

/// The provider words whose rows a block shows, as [`block_limits`] says:
/// its own word, or the words its kinds map to through the status's table,
/// none where there is no status to say.
fn block_words<'a>(block: &Block<'a>, status: Option<&'a ProviderStatus>) -> Vec<&'a str> {
    match block.key {
        Key::Word(word) => vec![word],
        Key::Maker(_) | Key::Kind(_) => block
            .kinds
            .iter()
            .filter_map(|kind| {
                status.and_then(|status| status.kinds.iter().find(|row| row.kind == kind.kind))
            })
            .map(|row| row.provider.as_str())
            .filter(|word| !word.is_empty())
            .collect(),
    }
}

/// Which of the things that need the person stand in which block's row, and
/// which in none: a lost sign-in and a kind that lists no models in each
/// block the kind stands in, a used-up window in each block that shows its
/// provider's rows. The first part has one list for each block, in the
/// blocks' order; the second is what no block shows (a kind not in use, or
/// not in the read of the providers at all, a provider no use burns), which
/// stands as a row of its own above the rest.
pub(crate) fn needs_by_block<'n, 'a>(
    blocks: &[Block<'_>],
    needing: &'n [Need<'a>],
    providers: &Providers,
    status: Option<&ProviderStatus>,
) -> (Vec<Vec<&'n Need<'a>>>, Vec<&'n Need<'a>>) {
    let mut by_block: Vec<Vec<&Need>> = blocks.iter().map(|_| Vec::new()).collect();
    let mut alone = Vec::new();
    for need in needing {
        let keys: Vec<Key> = match need {
            Need::SignedOut { kind, .. } => providers
                .kinds
                .iter()
                .find(|known| known.kind == *kind && known.in_use)
                .map(|known| {
                    stands_in(providers, known)
                        .into_iter()
                        .map(|(key, _)| key)
                        .collect()
                })
                .unwrap_or_default(),
            Need::ModelsUnknown(kind) => stands_in(providers, kind)
                .into_iter()
                .map(|(key, _)| key)
                .collect(),
            Need::UsedUp { provider, .. } => blocks
                .iter()
                .filter(|block| block_words(block, status).contains(provider))
                .map(|block| block.key)
                .collect(),
        };
        let mut placed = false;
        for (n, block) in blocks.iter().enumerate() {
            if keys.contains(&block.key) {
                by_block[n].push(need);
                placed = true;
            }
        }
        if !placed {
            alone.push(need);
        }
    }
    (by_block, alone)
}

/// What a row that needs the person says under its name: each cause's
/// words, joined by a middle dot.
pub(crate) fn cause_line<Tz: TimeZone>(
    needs: &[&Need],
    providers: &Providers,
    now: &DateTime<Tz>,
) -> String
where
    Tz::Offset: Display,
{
    needs
        .iter()
        .map(|need| need_words(need, providers, now))
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// The name a row of its own is headed by, for a need that no block shows:
/// the kind's label (its word where the read of the providers has not got
/// it), or the provider by its maker.
pub(crate) fn need_head<'a>(need: &Need<'a>, providers: &'a Providers) -> &'a str {
    match need {
        Need::SignedOut { kind, .. } => providers
            .kinds
            .iter()
            .find(|known| known.kind == *kind)
            .map_or(*kind, label),
        Need::UsedUp { provider, .. } => provider_label(providers, provider),
        Need::ModelsUnknown(kind) => label(kind),
    }
}

/// How the usage column names a login the yard read a provider under: the
/// yard's `ambient` is the machine's own, an `env:` word a key a group was
/// given (the rest of the word is its hash, which says nothing to a person),
/// and any other word as it came.
pub(crate) fn login_words(login: &str) -> &str {
    match login {
        AMBIENT => "the yard's login",
        login if login.starts_with("env:") => "a group's own login",
        login => login,
    }
}

/// Whose login `limits` is, for a provider that has several: a group's own by
/// the groups it is known to be of, and of several that are known by their
/// digest alone, by its first letters, which is all that tells them apart. It
/// names no account: the yard tells of none.
pub(crate) fn login_named(limits: &ProviderLimits, all: &[&ProviderLimits]) -> String {
    let words = login_words(&limits.login);
    if !limits.groups.is_empty() {
        return format!("{words} ({})", limits.groups.join(", "));
    }
    let same = |other: &&&ProviderLimits| {
        other.provider == limits.provider
            && other.groups.is_empty()
            && login_words(&other.login) == words
    };
    let digest = limits.login.strip_prefix("env:").unwrap_or_default();
    match digest.is_empty() || all.iter().filter(same).count() < 2 {
        true => words.to_string(),
        false => format!("{words} {}", digest.chars().take(4).collect::<String>()),
    }
}

/// Whether a row's answers, of which it has some, tell of no limit: none
/// failed and none has a window the usage column would draw. Its source
/// read the provider, and the provider knows of no limit.
pub(crate) fn no_limits_known<Tz: TimeZone>(limits: &[&ProviderLimits], now: &DateTime<Tz>) -> bool
where
    Tz::Offset: Display,
{
    !limits.is_empty()
        && limits.iter().all(|limits| {
            limits.unknown.is_empty()
                && limits.windows.iter().all(|window| {
                    let shown = window_row(window, now);
                    shown.label.is_empty() && shown.percent.is_none() && shown.reset.is_empty()
                })
        })
}

/// A kind's line in the usage column where no source of the yard says its
/// limits, so that its row has no windows: not a thing that needs the
/// person, and said in the yard's own terms of what is missing.
pub(crate) fn no_usage_line(kind: &ProviderKind) -> String {
    format!("No source of this yard reads {}'s limits", label(kind))
}

/// Whether the status says no source reads the limits of `kind`.
pub(crate) fn unread_by_sources(status: &ProviderStatus, kind: &ProviderKind) -> bool {
    status
        .kinds
        .iter()
        .any(|row| row.kind == kind.kind && !row.unknown.is_empty())
}

/// A time as the view says it, in the zone of `now`: the time of day alone
/// where it is today's, and after the day where it is not, in the words
/// Decide's history heads a day with (`Yesterday 09:30`, `4 Dec 01:27`).
/// Nothing for a time that cannot be read.
pub(crate) fn when<Tz: TimeZone>(at: &str, now: &DateTime<Tz>) -> String
where
    Tz::Offset: Display,
{
    let zone = now.timezone();
    match DateTime::parse_from_rfc3339(at) {
        Ok(time) => {
            let day = time.with_timezone(&zone).date_naive();
            let clock = model::clock_time(at, &zone);
            match day == now.date_naive() {
                true => clock,
                false => format!(
                    "{} {clock}",
                    model::decided_day(Some(day), now.date_naive())
                ),
            }
        }
        Err(_) => String::new(),
    }
}

/// How long ago a time was, in the window's short words: `now`, `5m ago`,
/// `2h ago`, `3d ago`. Nothing for a time that cannot be read.
fn ago<Tz: TimeZone>(at: &str, now: &DateTime<Tz>) -> String
where
    Tz::Offset: Display,
{
    match model::waits(at, now).as_str() {
        "" => String::new(),
        "now" => "now".to_string(),
        waited => format!("{waited} ago"),
    }
}

/// How far a window is used, as a whole percent: the provider's own where it
/// gives one, else what it has used of its limit. Never 100 for a window that
/// is not used up, which 99.6 is not.
fn used_percent(window: &LimitWindow) -> Option<u32> {
    let percent = window.used_percent.or(match (window.used, window.limit) {
        (Some(used), Some(limit)) if limit > 0. => Some(used / limit * 100.),
        _ => None,
    })?;
    let whole = percent.round().max(0.);
    Some(match percent < 100. {
        true => whole.min(99.) as u32,
        false => whole as u32,
    })
}

/// One usage window as its row says it, in five parts: the label (with the
/// model after it where the window counts for one alone), how far it is used
/// as a whole percent where the provider says, where the yard would have it
/// by now (the target's tick), whether it is used up, and the reset's words.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WindowRow {
    pub label: String,
    pub percent: Option<u32>,
    /// The share of the window that has passed, as a whole percent up to
    /// 100, where the provider says.
    pub target: Option<u32>,
    pub used_up: bool,
    /// When it resets (`14:30`, `4 Dec 01:53`), or `until 14:30` while it
    /// is used up; empty where the provider names no reset.
    pub reset: String,
}

impl WindowRow {
    /// What stands after the bar: the percent, or `used up`.
    pub fn amount(&self) -> String {
        match (self.used_up, self.percent) {
            (true, _) => "used up".to_string(),
            (false, Some(percent)) => format!("{percent}%"),
            (false, None) => String::new(),
        }
    }

    /// Whether it is used further than the target, so that its fill and
    /// percent stand in the ink: not while used up, which says more.
    pub fn over(&self) -> bool {
        !self.used_up
            && matches!((self.percent, self.target), (Some(percent), Some(target)) if percent > target)
    }

    /// How much of the bar is filled, from 0 to 1: all of it while used
    /// up, none where there is no percent.
    pub fn filled(&self) -> f32 {
        match (self.used_up, self.percent) {
            (true, _) => 1.,
            (false, Some(percent)) => percent.min(100) as f32 / 100.,
            (false, None) => 0.,
        }
    }
}

/// A usage window's row. What the provider does not say is left out: a
/// window with no percent has no bar and says its reset alone, and one with
/// neither is its label.
pub(crate) fn window_row<Tz: TimeZone>(window: &LimitWindow, now: &DateTime<Tz>) -> WindowRow
where
    Tz::Offset: Display,
{
    let label = with_model(&window.label, &window.model);
    let reset = when(&window.resets_at, now);
    let used_up = model::window_used_up(window, &now.with_timezone(&Utc));
    let reset = match (used_up, reset.is_empty()) {
        (true, false) => format!("until {reset}"),
        _ => reset,
    };
    WindowRow {
        label: label.trim().to_string(),
        percent: used_percent(window),
        target: window
            .target_percent
            .map(|target| target.round().clamp(0., 100.) as u32),
        used_up,
        reset,
    }
}

/// A window's label with the one model it counts for after it, where the
/// label does not already end with that model as a word of its own: the
/// yard may name it in the label ("Weekly Fable") as well as in `model`,
/// and the caption names it once.
fn with_model(label: &str, model: &str) -> String {
    let (label, model) = (label.trim(), model.trim());
    let named = label.len() >= model.len()
        && label.is_char_boundary(label.len() - model.len())
        && label[label.len() - model.len()..].eq_ignore_ascii_case(model)
        && label[..label.len() - model.len()]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace);
    match model.is_empty() || named {
        true => label.to_string(),
        false => format!("{label} {model}"),
    }
}

/// How old a login's numbers are, in a few words: `as of 5m ago` where the
/// provider was asked for them, and `changed 5m ago` where the daemon told
/// them, since its answer's time is when it last changed: long ago for a
/// provider that stays quiet, and no sign that they are old. Nothing where
/// there are no numbers.
pub(crate) fn age_line<Tz: TimeZone>(limits: &ProviderLimits, now: &DateTime<Tz>) -> String
where
    Tz::Offset: Display,
{
    match (limits.windows.is_empty(), ago(&limits.at, now).as_str()) {
        (true, _) | (_, "") => String::new(),
        (_, told) if limits.asked => format!("as of {told}"),
        (_, told) => format!("changed {told}"),
    }
}

/// Whether a login's numbers are to say how old they are wherever they stand:
/// they were kept since a newer read failed, or the provider was asked for
/// them longer ago than it is asked again ([`FRESH`]). What the daemon told
/// is not old for its time alone.
pub(crate) fn is_old<Tz: TimeZone>(limits: &ProviderLimits, now: &DateTime<Tz>) -> bool {
    let asked = || DateTime::parse_from_rfc3339(&limits.at).ok();
    limits.is_kept()
        || limits.asked && asked().is_some_and(|at| now.clone().signed_duration_since(at) > FRESH)
}

/// Why no newer numbers took the place of a login's, in the yard's words
/// whole: of its own read or, as `failed` has them, of the read of all of
/// them. Empty where they were not kept.
fn why_kept<'a>(limits: &'a ProviderLimits, failed: Option<&'a str>) -> &'a str {
    match (limits.is_kept(), limits.unknown.is_empty()) {
        (false, _) => "",
        (true, true) => failed.unwrap_or_default(),
        (true, false) => &limits.unknown,
    }
}

/// The line under a login's windows on the page, once they are old
/// ([`is_old`]): their age, and for kept ones the end of why the newer read
/// failed ([`why_kept`]), whose whole words stand under the pointer.
fn old_line<Tz: TimeZone>(
    limits: &ProviderLimits,
    failed: Option<&str>,
    now: &DateTime<Tz>,
) -> Option<String>
where
    Tz::Offset: Display,
{
    if !is_old(limits, now) {
        return None;
    }
    let age = age_line(limits, now);
    if !limits.is_kept() {
        return Some(capital(&age));
    }
    let why = why_failed(why_kept(limits, failed));
    let said = ["Kept", &age, NEWER_FAILED];
    let said: Vec<&str> = said.into_iter().filter(|part| !part.is_empty()).collect();
    Some(match why.is_empty() {
        true => said.join(", "),
        false => format!("{}: {why}", said.join(", ")),
    })
}

/// What a cause says under the name of the row it stands in, which names
/// the provider already: a lost sign-in by the kind's label, how long ago
/// and whose session it was, a window used up by its label and until when,
/// and a kind that lists no models by its label and the yard's reason.
pub(crate) fn need_words<Tz: TimeZone>(
    need: &Need,
    providers: &Providers,
    now: &DateTime<Tz>,
) -> String
where
    Tz::Offset: Display,
{
    match need {
        Need::SignedOut { kind, at, who } => {
            let name = providers
                .kinds
                .iter()
                .find(|known| known.kind == *kind)
                .map_or(*kind, label);
            let mut words = format!("{name} sign-in lost");
            let ago = ago(at, now);
            if !ago.is_empty() {
                words = format!("{words} {ago}");
            }
            if !who.is_empty() {
                words = format!("{words} \u{b7} {who}");
            }
            words
        }
        Need::UsedUp {
            window,
            model,
            resets_at,
            ..
        } => {
            let window = [*window, *model]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            match when(resets_at, now).as_str() {
                "" => format!("{window} used up"),
                until => format!("{window} used up until {until}"),
            }
        }
        Need::ModelsUnknown(kind) => {
            format!("{} lists no models: {}", label(kind), kind.models_unknown)
        }
    }
}

/// What names a cause that stands as a row of its own, for the debug
/// selectors of the tests: a kind that lists no models by its kind, and each
/// of the others by what it is about.
fn need_key(need: &Need) -> String {
    match need {
        Need::SignedOut { kind, .. } => format!("signed out {kind}"),
        Need::UsedUp {
            provider,
            window,
            model,
            ..
        } => match model.is_empty() {
            true => format!("used up {provider} {window}"),
            false => format!("used up {provider} {window} {model}"),
        },
        Need::ModelsUnknown(kind) => kind.kind.clone(),
    }
}

/// A line of small words in the faint colour, as the quiet lines of the
/// pane and the words under a provider's name are.
pub(crate) fn meta_line(words: String, palette: Palette) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(words)
}

/// A quiet line, as the view says what it has no rows for: small and in the
/// faint colour, with no red.
pub(crate) fn quiet(selector: &'static str, words: String, palette: Palette) -> Div {
    meta_line(words, palette).debug_selector(move || selector.to_string())
}

/// A row's state lamp, in the shapes and colours every lamp of the window
/// has.
pub(crate) fn lamp(state: Lamp, palette: Palette) -> Div {
    let word = lamp_word(state);
    let color = lamp_color(word, palette).unwrap_or(palette.disabled);
    status_mark(lamp_shape(word), color, palette)
}

/// The lamp of `words::lamp_color` a row's state burns: what needs the person
/// is lit, and what is off, paused or only next is at rest, with what it
/// wants in words beside it.
fn lamp_word(state: Lamp) -> &'static str {
    match state {
        Lamp::Ok => "moving",
        Lamp::Failed => "fault",
        Lamp::Needs => "you",
        Lamp::Paused | Lamp::Off | Lamp::Next => "turn",
    }
}

/// What a row's lamp says. A step's lamp is green where the step is done,
/// and a ring otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lamp {
    Ok,
    /// The row's last act failed: red, as look.md has a failure at the row.
    Failed,
    /// It works, and something of it needs the person.
    Needs,
    Paused,
    Off,
    Next,
}

/// A count of things as a pill says it: `1 group`, `2 groups`.
pub(crate) fn counted(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// What a window says under the pointer: its whole label and when it resets,
/// or until when it is used up; the line itself has no room for the reset.
pub(crate) fn window_tip(shown: &WindowRow) -> String {
    match (shown.reset.is_empty(), shown.used_up) {
        (true, _) => shown.label.clone(),
        // `reset` already says `until 16:08` while it is used up.
        (false, true) => format!("{}: used up {}", shown.label, shown.reset),
        (false, false) => format!("{}: resets {}", shown.label, shown.reset),
    }
}

/// The widths of the page's columns, in rems: the name's at the least, the
/// usage's (three windows and their gaps), the harness's and the count's of
/// who burns the provider. A window holds its bar, the gap after it and
/// `used up`, the widest amount it says: a cell too narrow for the words ran
/// them over the next window on a Mac (footplate-4ffe).
const NAME_CELL: f32 = 150. / 16.;
const WINDOWS_CELL: f32 = 412. / 16.;
const WINDOW_CELL: f32 = 132. / 16.;
const HARNESS_CELL: f32 = 116. / 16.;
const USES_CELL: f32 = 88. / 16.;

/// The least room of the usage where the row is stacked, in rems: two
/// windows, each as wide as its bar and `used up`.
const USAGE_LEAST: f32 = 232. / 16.;

/// The least room of a cause beside its button, in rems.
const CAUSE_LEAST: f32 = 12.;

/// The cells of a row's line together, with the gap after each, in rems, and
/// the room of its end after them, for the least pane that holds it
/// ([`LEDGER_LEAST`](super::metrics::LEDGER_LEAST)).
pub(crate) const BAND_CELLS: f32 =
    MARK_ROOM + NAME_CELL + WINDOWS_CELL + HARNESS_CELL + 3. * CELL_GAP;
pub(crate) const END_LEAST: f32 = USES_CELL + CELL_GAP + BAND_END;

/// The room at a row's sides with its container's edges, in rems.
pub(crate) const ROW_EDGES: f32 = (2. * ui::GROUP_SIDE + 2.) / 16.;

/// The line of a window's caption and of a value, in rems.
const CAPTION_LINE: f32 = 14. / 16.;
const VALUE_LINE: f32 = 17. / 16.;

/// The usage bar, in pixels: the frame's 72 by 4, its pace tick 2 wide and
/// standing 4 over it at each end.
const BAR_WIDE: f32 = 72.;
const BAR_HIGH: f32 = 4.;
const TICK_WIDE: f32 = 2.;
const TICK_OVER: f32 = 4.;

/// What a band's name says after its plan where a window is used past
/// where the yard would have it by now.
pub(crate) const OVER_PACE: &str = "over pace";

/// One usage window, as it stands inline in its band (the frame's H2): its
/// label over a grey bar of how far it is used with a tick in the ink where
/// the yard would have it by now, and the percent after it; the reset is
/// under the pointer ([`window_tip`]). The bar is never coloured, used up or
/// over its pace: the band's lamp says so. One that was `kept` is drawn
/// fainter, its amount too.
fn window_line(
    shown: &WindowRow,
    kept: bool,
    selector: String,
    layout: LedgerLayout,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    let bar = {
        let bar_selector = format!("{selector} bar");
        let fill_selector = format!("{selector} fill");
        let tick_selector = format!("{selector} tick");
        div()
            .debug_selector(move || bar_selector.clone())
            .relative()
            .flex_none()
            .w(px(BAR_WIDE))
            .h(px(BAR_HIGH))
            .rounded(px(BAR_HIGH / 2.))
            .bg(palette.open)
            .child(
                div()
                    .debug_selector(move || fill_selector.clone())
                    .h_full()
                    .rounded(px(BAR_HIGH / 2.))
                    .bg(kept_ink(palette.faint, kept))
                    .w(relative(shown.filled())),
            )
            .children(shown.target.map(|target| {
                div()
                    .debug_selector(move || tick_selector.clone())
                    .absolute()
                    .top(px(-TICK_OVER))
                    .h(px(BAR_HIGH + 2. * TICK_OVER))
                    .w(px(TICK_WIDE))
                    .rounded(px(1.))
                    .left(relative(target as f32 / 100.))
                    .ml(px(-TICK_WIDE / 2.))
                    .bg(palette.text)
            }))
    };
    let percent_selector = format!("{selector} percent");
    let tip = window_tip(shown);
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .map(|el| match layout {
            LedgerLayout::Line(_) => el.w(rems(WINDOW_CELL)),
            LedgerLayout::Stacked => el.min_w(rems((USAGE_LEAST - 0.5) / 2.)),
        })
        .flex()
        .flex_col()
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(caption(shown.label.clone(), palette))
        .child(
            div().flex().items_center().gap_2().child(bar).child(
                div()
                    .debug_selector(move || percent_selector.clone())
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(rems(TYPE_CODE))
                    .line_height(rems(VALUE_LINE))
                    .when(kept, |el| el.text_color(palette.faint))
                    // `used up` is words, and narrower in the window's face.
                    .when_some(mono.filter(|_| !shown.used_up).cloned(), |el, mono| {
                        el.font_family(mono)
                    })
                    .child(shown.amount()),
            ),
        )
}

/// `ink` as it is drawn for a number that was `kept`.
pub(crate) fn kept_ink(ink: Rgba, kept: bool) -> Rgba {
    Rgba {
        a: if kept { KEPT_FAINT } else { ink.a },
        ..ink
    }
}

/// A field's small caption, over its value (the frame's `cap`).
fn caption(words: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .min_w_0()
        .truncate()
        .overflow_hidden()
        .text_size(rems(TYPE_META))
        .line_height(rems(CAPTION_LINE))
        .text_color(palette.faint)
        .child(words.into())
}

/// One provider's band, as the providers page has it: what it needs of the
/// person, its answers from the yard's status, and the kinds that reach it.
pub(crate) struct Ledger<'a> {
    /// The band's name: the provider's maker, or a harness alone.
    head: &'a str,
    /// The block it is, where it is one; none for a need that no block
    /// shows, which is a band of its own.
    block: Option<&'a Block<'a>>,
    needs: Vec<&'a Need<'a>>,
    limits: Vec<&'a ProviderLimits>,
    /// The kinds of the block that no source reads the limits of.
    unread: Vec<&'a ProviderKind>,
    /// What the band offers or says: a kind's "Sign in again", and a kind
    /// no stage uses.
    extras: Vec<Extra>,
}

/// What the acts of a band can reach, from the reads alone: the key its
/// menu and the keys' walk know it by, the groups of its kinds that burn
/// its provider, its switch where it holds one kind that can be turned off
/// or on (the kind, and whether it stands on as read), the kinds of several
/// it can turn off or on from its menu, the kinds its menu can sign in
/// again, and the kinds whose sign-in its menu can remove, each with its
/// label. The same for the page's drawing and its keys, so that a key does
/// what the band offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BandActs {
    pub key: String,
    pub groups: Vec<String>,
    pub switch: Option<(String, bool)>,
    pub turns: Vec<(String, String, bool)>,
    pub sign_ins: Vec<(String, String)>,
    pub removes: Vec<(String, String)>,
}

impl BandActs {
    /// Whether it is a row of a provider in use, whose limits can be asked
    /// again.
    fn in_use(&self) -> bool {
        self.key.starts_with("block ")
    }

    /// Whether the row has a menu: every one in use, and one not in use
    /// whose sign-in can be removed.
    pub(crate) fn has_menu(&self) -> bool {
        self.in_use() || !self.removes.is_empty()
    }
}

/// The groups of `kind` that burn the provider of `block`, as
/// [`band_uses`] counts them.
fn block_groups<'a>(block: &Block<'_>, kind: &'a ProviderKind) -> Vec<&'a str> {
    kind.groups
        .iter()
        .filter(|used| match block.key {
            Key::Word(word) => used.provider == word,
            Key::Maker(_) | Key::Kind(_) => used.provider.is_empty(),
        })
        .map(|used| used.name.as_str())
        .collect()
}

/// The acts of every band the keys walk, in the page's order: a band for
/// each provider a kind in use reaches, then one for each kind under "Not
/// in use". A band of one kind turns it off or on by its switch, and one of
/// several by an item for each in its menu; a kind the yard can sign in
/// ([`can_sign_in`]) has its Sign in again item on a band in use, whatever
/// the yard believes of its sign-in (a sign-in can end in words the yard
/// does not know, and then the band offered no way back); a kind whose
/// sign-in can go ([`menu_steps`]) has its Remove item.
pub(crate) fn band_acts(providers: &Providers, status: Option<&ProviderStatus>) -> Vec<BandActs> {
    let shown = blocks(providers);
    let menu = |kind: &ProviderKind| match (kind.installed, status) {
        (Some(_), Some(status)) => menu_steps(kind, status),
        _ => Vec::new(),
    };
    let mut acts: Vec<BandActs> = shown
        .iter()
        .map(|block| {
            let mut band = BandActs {
                key: format!("block {}", block.id()),
                groups: Vec::new(),
                switch: None,
                turns: Vec::new(),
                sign_ins: Vec::new(),
                removes: Vec::new(),
            };
            for kind in &block.kinds {
                if can_sign_in(kind) {
                    band.sign_ins
                        .push((kind.kind.clone(), label(kind).to_string()));
                }
                for name in block_groups(block, kind) {
                    if !band.groups.iter().any(|held| held == name) {
                        band.groups.push(name.to_string());
                    }
                }
                for step in menu(kind) {
                    let on = step == ProviderStep::Off;
                    match step {
                        ProviderStep::Off | ProviderStep::On if block.kinds.len() == 1 => {
                            band.switch = Some((kind.kind.clone(), on))
                        }
                        ProviderStep::Off | ProviderStep::On => {
                            band.turns
                                .push((kind.kind.clone(), label(kind).to_string(), on))
                        }
                        ProviderStep::Remove => band
                            .removes
                            .push((kind.kind.clone(), label(kind).to_string())),
                        _ => {}
                    }
                }
            }
            band
        })
        .collect();
    acts.extend(not_in_use(providers).into_iter().map(|kind| {
        BandActs {
            key: format!("offer {}", kind.kind),
            groups: Vec::new(),
            switch: None,
            turns: Vec::new(),
            sign_ins: Vec::new(),
            removes: menu(kind)
                .into_iter()
                .filter(|step| *step == ProviderStep::Remove)
                .map(|_| (kind.kind.clone(), label(kind).to_string()))
                .collect(),
        }
    }));
    acts
}

/// What the popover of a refused step of a kind says first: where it went
/// back to, as it was read (look.md's failure at the row).
pub(crate) fn stayed(label: &str, step: ProviderStep) -> String {
    match step {
        ProviderStep::Off => format!("{label} stayed on"),
        ProviderStep::On => format!("{label} stayed off"),
        ProviderStep::Remove => format!("{label} stayed signed in"),
        ProviderStep::Install => format!("{label} was not installed"),
        ProviderStep::SignIn | ProviderStep::SignInAgain => format!("{label} was not signed in"),
    }
}

/// What the popover of Remove sign-in… asks, once: it cannot be undone.
pub(crate) fn remove_question(label: &str) -> String {
    format!(
        "Remove {label}'s sign-in from the yard? This deletes its key and signs it out. It cannot be undone."
    )
}

/// A band's menu item that asks for a kind's sign-in again, ending in "…"
/// since it files a card: the kind named where the band holds several.
pub(crate) fn sign_in_words(label: &str, several: bool) -> String {
    match several {
        true => format!("Sign In to {label} Again\u{2026}"),
        false => "Sign In Again\u{2026}".to_string(),
    }
}

/// The menu item that opens that popover, ending in "…" since it asks.
pub(crate) fn remove_words(label: &str) -> String {
    format!("Remove {label}'s Sign-In\u{2026}")
}

/// The fix a refused step's popover offers for a kind: the step it needs
/// first where that is a sign-in or an install, as its band offers it (with
/// the open card that stands for it), and the words of its button (`Sign in
/// to Kimi…`). None where it needs neither.
pub(crate) fn kind_fix(
    kind: &ProviderKind,
    needing: &[Need],
    status: Option<&ProviderStatus>,
    cards: &[StepCard],
) -> Option<(String, Next, String)> {
    let next = row_state(kind, needing, status, cards).next?;
    let words = match next.step {
        ProviderStep::Install => format!("Install {}\u{2026}", label(kind)),
        ProviderStep::SignIn | ProviderStep::SignInAgain => {
            format!("Sign In to {}\u{2026}", label(kind))
        }
        _ => return None,
    };
    Some((kind.kind.clone(), next, words))
}

/// What a band says after its groups' count: `7 groups`, `4 groups · 1
/// paused` where some of them and not all are paused, and `1 crew` where
/// crew alone burn it.
pub(crate) fn band_uses(block: &Block<'_>, paused: &[&str]) -> String {
    let groups: Vec<&str> = block
        .kinds
        .iter()
        .flat_map(|kind| block_groups(block, kind))
        .collect();
    let crew: usize = block
        .kinds
        .iter()
        .map(|kind| {
            kind.crew
                .iter()
                .filter(|used| match block.key {
                    Key::Word(word) => used.provider == word,
                    Key::Maker(_) | Key::Kind(_) => used.provider.is_empty(),
                })
                .count()
        })
        .sum();
    let held = groups.iter().filter(|name| paused.contains(name)).count();
    match (groups.len(), held) {
        (0, _) if crew > 0 => format!("{crew} crew"),
        (0, _) => String::new(),
        (n, held) if held > 0 && held < n => {
            format!("{} \u{b7} {held} paused", counted(n, "group", "groups"))
        }
        (n, _) => counted(n, "group", "groups"),
    }
}

/// One thing a band of the providers offers or says, for one kind of it.
enum Extra {
    /// The kind's sign-in was lost: its "Sign in again", or the card that
    /// stands for it, at the band's right end.
    Step {
        kind: String,
        label: String,
        next: Next,
    },
    /// The kind is signed in and no stage uses it: a line. `label` names it
    /// where the row has several kinds.
    Unstaged { kind: String, label: Option<String> },
}

impl<'a> Ledger<'a> {
    /// The plan beside the name: the answers' that name one, where it is one
    /// plan. Of several logins with a plan each, each says its own.
    fn plan(&self) -> Option<&'a str> {
        let mut plans = (self.limits.iter().map(|row| row.plan.as_str())).filter(|p| !p.is_empty());
        let first = plans.next()?;
        plans.all(|plan| plan == first).then_some(first)
    }

    /// How old the provider's numbers are, for the name's tooltip: of each
    /// login by its name where it has several, and nothing where it has no
    /// answer.
    fn told<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> String
    where
        Tz::Offset: Display,
    {
        let several = self.limits.len() > 1;
        let told = self.limits.iter().filter_map(|row| {
            let age = age_line(row, now);
            match (age.is_empty(), several) {
                (true, _) => None,
                (false, true) => Some(format!("{} {age}", login_named(row, &self.limits))),
                (false, false) => Some(age),
            }
        });
        told.collect::<Vec<_>>().join(", ")
    }

    /// Whether a window of the band is used past its pace.
    fn over<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> bool
    where
        Tz::Offset: Display,
    {
        self.limits
            .iter()
            .flat_map(|limits| &limits.windows)
            .any(|window| window_row(window, now).over())
    }
}

/// A lister can fail while the harness keeps working. Its warning gives
/// way to a lost sign-in, a used-up or over-pace window or a refused act.
fn band_lamp(needs: &[&Need], red: bool, off: bool) -> Lamp {
    if red
        || needs
            .iter()
            .any(|need| !matches!(need, Need::ModelsUnknown(_)))
    {
        Lamp::Failed
    } else if !needs.is_empty() {
        Lamp::Needs
    } else if off {
        Lamp::Off
    } else {
        Lamp::Ok
    }
}

pub(crate) fn cause_color(first: Option<&Need>, palette: Palette) -> Rgba {
    match first {
        Some(Need::ModelsUnknown(_)) => palette.text_accent,
        _ => palette.warn,
    }
}

/// The words under the pointer on a band's name: the name, its plan whole
/// where it has one (the line under the name may cut it), then the whole
/// cause, or else when the yard last told of it.
fn name_tip(head: &str, plan: Option<&str>, cause: Option<&str>, told: &str) -> String {
    let head = match plan {
        Some(plan) => format!("{head} \u{b7} plan {plan}"),
        None => head.to_string(),
    };
    match (cause, told.is_empty()) {
        (Some(cause), _) => format!("{head}: {cause}"),
        (None, false) => format!("{head}, {told}"),
        (None, true) => head,
    }
}

/// How a row of the page stands: on one line under heads said once, its
/// name's cell this wide, in rems; or, where the pane has no room for the
/// line, the name over what the row holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LedgerLayout {
    Line(f32),
    Stacked,
}

/// [`LedgerLayout`] for a pane `pane` pixels wide at the text size `rem`:
/// the name has what the row has over.
pub(crate) fn ledger_layout(pane: f32, rem: f32) -> LedgerLayout {
    if !ledger_fits(pane, rem) {
        return LedgerLayout::Stacked;
    }
    let inside = ((pane - 2. * PANE_SIDE) / rem).min(TABLE_MAX / 16.) - ROW_EDGES;
    LedgerLayout::Line(NAME_CELL + (inside - BAND_CELLS - END_LEAST).max(0.))
}

/// A row's name cell: its mark, the provider's name, and under it its plan,
/// with `over pace` where a window is. What needs the person stands whole
/// under the row's cells ([`row_lines`]).
#[allow(clippy::too_many_arguments)]
fn name_cell<Tz: TimeZone>(
    row: &Ledger<'_>,
    state: Lamp,
    over: bool,
    layout: LedgerLayout,
    providers: &Providers,
    now: &DateTime<Tz>,
    quiet: bool,
    palette: Palette,
) -> Stateful<Div>
where
    Tz::Offset: Display,
{
    let head = row.head.to_string();
    let named = |what: &str| format!("providers {what} {head}");
    let plan = row.plan();
    let cause = (!row.needs.is_empty()).then(|| cause_line(&row.needs, providers, now));
    let under = (plan.is_some() || over).then(|| {
        div()
            .min_w_0()
            .flex()
            .items_baseline()
            .gap_1()
            .text_size(rems(TYPE_META))
            .line_height(rems(1.))
            .text_color(palette.faint)
            .whitespace_nowrap()
            .children(plan.map(|plan| {
                let selector = named("plan");
                div()
                    .debug_selector({
                        let selector = selector.clone();
                        move || selector.clone()
                    })
                    .min_w_0()
                    .truncate()
                    .child(text_measured(&selector, super::usage::account_tag(plan)))
            }))
            .when(plan.is_some() && over, |el| el.child("\u{b7}"))
            .when(over, |el| {
                let selector = named("over");
                el.child(
                    div()
                        .debug_selector(move || selector.clone())
                        .flex_none()
                        .text_color(palette.warn)
                        .child(OVER_PACE),
                )
            })
    });
    let tip = name_tip(&head, plan, cause.as_deref(), &row.told(now));
    let selector = named("name");
    let cell = div();
    #[cfg(all(debug_assertions, unix))]
    let cell = crate::shot::model_tip(cell, &head, "agents-models-unknown");
    named_cell(
        cell.id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone()),
        (state, named("dot")),
        &head,
        under,
        layout,
        quiet,
        palette,
    )
    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
}

/// The first cell of a row, `cell`: a mark, `name` in the window's face, and
/// what stands `under` it. `mark` is the lamp and its debug selector.
fn named_cell(
    cell: Stateful<Div>,
    (state, dot): (Lamp, String),
    name: &str,
    under: Option<Div>,
    layout: LedgerLayout,
    quiet: bool,
    palette: Palette,
) -> Stateful<Div> {
    let shape = format!("{} {state:?}", dot.replacen("dot", "lamp", 1));
    cell.min_w_0()
        .flex()
        .items_center()
        .gap(rems(CELL_GAP))
        .map(|el| match layout {
            LedgerLayout::Line(width) => el.flex_none().w(rems(MARK_ROOM + width)),
            LedgerLayout::Stacked => el.flex_1(),
        })
        .child(
            div()
                .flex_none()
                .w(rems(MARK_BOX))
                .debug_selector(move || shape.clone())
                .child(lamp(state, palette).debug_selector(move || dot.clone())),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(rems(TYPE_LABEL))
                        .line_height(rems(1.25))
                        .text_color(match quiet {
                            true => palette.faint,
                            false => palette.text,
                        })
                        .child(name.to_string()),
                )
                .children(under),
        )
}

/// The button of a step, or, where its card is open, the one that opens the
/// card in Decide. While a step is `out` every button is inert, since the
/// yard is asked one at a time.
fn step_control(
    kind: &str,
    next: &Next,
    words: String,
    out: bool,
    cx: &mut Context<Footplate>,
) -> AnyElement {
    if let Some((bead, ask)) = next.card.clone() {
        return ui::in_row(ui::button_bezel(
            format!("providers in decide {kind}"),
            OPEN_IN_DECIDE,
        ))
        .on_click(cx.listener(move |this, _, _, cx| this.open_card(bead.clone(), ask, cx)))
        .into_any_element();
    }
    let step = next.step;
    let named = kind.to_string();
    ui::in_row(ui::button_bezel(format!("providers step {kind}"), words))
        .disabled(out)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.next_provider_act();
            this.change(cx, |m| m.provider_step(&named, step));
        }))
        .into_any_element()
}

/// The words of a step's button, which files a card and so ends in "…": the
/// kind named where the row has several to sign in.
fn step_words(step: ProviderStep, label: &str, several: bool) -> String {
    match (step, several) {
        (ProviderStep::Install, _) => "Install\u{2026}".to_string(),
        (ProviderStep::SignInAgain, _) => sign_in_words(label, several),
        (ProviderStep::SignIn, _) => "Sign In\u{2026}".to_string(),
        (ProviderStep::Off | ProviderStep::On | ProviderStep::Remove, _) => {
            step.label().to_string()
        }
    }
}

/// The entries of a Providers row's ⋯ menu (for the kit's `PopupMenu`):
/// Show Groups and Refresh Limits, then, under a separator, Turn Off or Turn
/// On each kind of a row of several, Sign In Again… for each kind the yard
/// can sign in (Open in Decide where its card is open among `cards`), and
/// Remove <Label>'s Sign-In… in red for each kind that can.
pub(crate) fn provider_menu_entries(
    acts: &BandActs,
    out: bool,
    cards: &[StepCard],
) -> Vec<MenuEntry> {
    let key = acts.key.clone();
    let mut entries = Vec::new();
    if !acts.groups.is_empty() {
        let key = key.clone();
        entries.push(MenuEntry {
            selector: format!("providers menu item {key} groups"),
            label: "Show Groups".to_string(),
            separated: false,
            danger: false,
            disabled: false,
            act: Box::new(move |this, _, cx| this.show_provider_groups(&key, cx)),
            more: MenuMore::default(),
        });
    }
    if acts.in_use() {
        entries.push(MenuEntry {
            selector: format!("providers menu item {key} limits"),
            label: "Refresh Limits".to_string(),
            separated: false,
            danger: false,
            disabled: false,
            act: Box::new(|this, _, cx| this.ask_limits_again(cx)),
            more: MenuMore::default(),
        });
    }
    let mut need_sep = !entries.is_empty();
    for (kind, label, on) in &acts.turns {
        let (kind, on) = (kind.clone(), *on);
        let (step, turn) = match on {
            true => (ProviderStep::Off, "Turn Off"),
            false => (ProviderStep::On, "Turn On"),
        };
        let separated = std::mem::take(&mut need_sep);
        entries.push(MenuEntry {
            selector: format!("providers menu item {kind} {}", step.word()),
            label: format!("{turn} {label}"),
            separated,
            danger: false,
            disabled: out,
            act: Box::new(move |this, _, cx| this.pull_provider(&kind, !on, cx)),
            more: MenuMore::default(),
        });
    }
    for (kind, label) in &acts.sign_ins {
        let separated = std::mem::take(&mut need_sep);
        let selector = format!("providers menu item {kind} sign_in");
        if let Some((bead, ask)) = next(kind, ProviderStep::SignIn, cards).card {
            entries.push(MenuEntry {
                selector,
                label: OPEN_IN_DECIDE.to_string(),
                separated,
                danger: false,
                disabled: false,
                act: Box::new(move |this, _, cx| this.open_card(bead.clone(), ask, cx)),
                more: MenuMore::default(),
            });
            continue;
        }
        let kind = kind.clone();
        entries.push(MenuEntry {
            selector,
            label: sign_in_words(label, acts.sign_ins.len() > 1),
            separated,
            danger: false,
            disabled: out,
            act: Box::new(move |this, _, cx| this.sign_in_kind_again(&kind, cx)),
            more: MenuMore::default(),
        });
    }
    for (kind, label) in &acts.removes {
        let kind = kind.clone();
        let separated = std::mem::take(&mut need_sep);
        entries.push(MenuEntry {
            selector: format!("providers menu item {kind} remove"),
            label: remove_words(label),
            separated,
            danger: true,
            disabled: out,
            act: Box::new(move |this, _, cx| this.confirm_remove(&kind, cx)),
            more: MenuMore::default(),
        });
    }
    entries
}

/// The keys of the page's hint bar: Tab, which walks the rows; what the row
/// walked to answers, and no key it does not; and ⌘R, which is the page's.
/// None where the page has no row to walk.
pub(crate) fn provider_bar_keys(acts: &[BandActs], walked: Option<&str>, mac: bool) -> Vec<Row> {
    if acts.is_empty() {
        return Vec::new();
    }
    let mut keys = vec![row("tab", "switch", mac)];
    if let Some(band) = walked.and_then(|key| acts.iter().find(|band| band.key == key)) {
        if let Some((_, on)) = band.switch {
            let turn = match on {
                true => "turn off",
                false => "turn on",
            };
            keys.push(row("space", turn, mac));
        }
        if band.has_menu() {
            keys.push(row(".", "menu", mac));
        }
        if !band.groups.is_empty() {
            keys.push(row("g", "groups", mac));
        }
        if !band.removes.is_empty() {
            keys.push(row("secondary-backspace", "remove sign-in", mac));
        }
    }
    keys.push(row("secondary-r", "refresh limits", mac));
    keys
}

/// The popover of Remove <Label>'s Sign-In…, at the control that opened it:
/// the one question, with Cancel and Remove in red, which acts at once. A
/// press outside it shuts it, asking nothing.
fn confirm_panel(
    kind: &str,
    label: &str,
    hang: Hang,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let removed = kind.to_string();
    confirm_popover(
        Question::new(
            format!("providers {kind} confirm"),
            remove_question(label),
            hang,
        ),
        "remove",
        "Remove",
        true,
        palette,
        cx,
        |this, cx| {
            this.providers_confirm = None;
            cx.notify();
        },
        move |this, cx| this.remove_sign_in(&removed, cx),
    )
}

/// The lines under a row's cells, the row's width: what needs the person,
/// whole on as many lines as it takes, with the step that mends it at its
/// end (of a list of models that failed, asking for it again, inert while
/// the yard is asked); and a kind signed in and on that no stage uses. None
/// where it has nothing to say.
fn row_lines(
    row: &Ledger<'_>,
    cause: Option<(String, String)>,
    out: bool,
    asking: bool,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Vec<AnyElement> {
    let steps = row
        .extras
        .iter()
        .filter(|extra| matches!(extra, Extra::Step { .. }))
        .count();
    let (mut buttons, mut lines) = (Vec::new(), Vec::new());
    for extra in &row.extras {
        match extra {
            Extra::Step { kind, label, next } => buttons.push(step_control(
                kind,
                next,
                step_words(next.step, label, steps > 1),
                out,
                cx,
            )),
            Extra::Unstaged { kind, label } => {
                let words = match label {
                    Some(label) => format!("{label}: {UNSTAGED_AFTER}"),
                    None => UNSTAGED.to_string(),
                };
                let selector = format!("providers unstaged {kind}");
                lines.push(
                    meta_line(words, palette)
                        .debug_selector(move || selector.clone())
                        .into_any_element(),
                )
            }
        }
    }
    // One read asks every agent of the yard for its models.
    let unlisted = row.needs.iter().find_map(|need| match need {
        Need::ModelsUnknown(kind) => Some(&kind.kind),
        _ => None,
    });
    buttons.extend(unlisted.map(|kind| {
        let again = ui::button_bezel(format!("providers list again {kind}"), "Try Again");
        ui::in_row(again)
            .disabled(out || asking)
            .on_click(cx.listener(|this, _, _, cx| this.change(cx, Model::ask_providers)))
            .into_any_element()
    }));
    let first = row.needs.first().copied();
    let mut all = Vec::new();
    if cause.is_some() || !buttons.is_empty() {
        all.push(cause_row(cause, buttons, cause_color(first, palette)).into_any_element());
    }
    all.extend(lines);
    all
}

/// A row's cause and the buttons that mend it, on one line where the row has
/// the room for both. `cause` is its debug selector and its words.
fn cause_row(cause: Option<(String, String)>, buttons: Vec<AnyElement>, color: Rgba) -> Div {
    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(rems(CELL_GAP))
        .gap_y_1()
        .children(cause.map(|(selector, words)| {
            let words = text_measured(&selector, words);
            div()
                .debug_selector(move || selector.clone())
                .flex_1()
                .min_w(rems(CAUSE_LEAST))
                .text_size(rems(TYPE_BODY))
                .text_color(color)
                .child(words)
        }))
        .when(!buttons.is_empty(), |el| {
            el.child(
                // A press on a button, of either side, is no press on the row.
                own_press(div())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex_none()
                    .ml_auto()
                    .flex()
                    .gap_2()
                    .children(buttons),
            )
        })
}

/// What a kind the yard can bring in says of how far it is, in one sentence
/// where the usage of a row in use stands.
fn offer_words(state: &RowState) -> &'static str {
    // A sign-in that was lost is none, whatever the kind still names.
    let lost = matches!(&state.next, Some(next) if next.step == ProviderStep::SignInAgain);
    match (state.installed, state.signed_in && !lost, state.unstaged) {
        (false, ..) => NOT_INSTALLED,
        (true, false, _) => "Installed, not signed in",
        (true, true, true) => "Signed in, no stage uses it yet",
        (true, true, false) => "Signed in, turned off",
    }
}

/// A kind the yard can bring in and does not run, a row under "Not in Use":
/// its state, and what needs the person of it (a sign-in lost).
struct Offer<'a> {
    kind: &'a ProviderKind,
    state: RowState,
    needs: Vec<&'a Need<'a>>,
}

/// A row's usage: the windows of its answer and, once they are old, how old
/// ([`old_line`]). Where the provider was read under several logins each has a
/// block of its own under its name and plan, so that no percent of one stands
/// for another. An answer with no window to draw says why: the source could
/// not read it (its words under the pointer), the answers tell of no window,
/// or no source reads it. Windows past the cell's three wrap under them.
/// `failed` is why the last read of all of them failed, where it did.
fn usage_cell<Tz: TimeZone>(
    row: &Ledger<'_>,
    failed: Option<&str>,
    layout: LedgerLayout,
    now: &DateTime<Tz>,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Div
where
    Tz::Offset: Display,
{
    // A quiet line, with what `tip` has under the pointer.
    let line = |selector: String, words: String, tip: Option<String>| {
        let words = text_measured(&format!("{selector} words"), words);
        let tipped = selector.clone();
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .min_w_0()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(words)
            .map(|el| match tip {
                Some(tip) => ui::tipped_row(el, &tipped, ui::tip_words(tip)),
                None => el,
            })
    };
    let several = row.limits.len() > 1;
    let mut blocks: Vec<Div> = Vec::new();
    for (at, limits) in row.limits.iter().enumerate() {
        let word = limits.provider.clone();
        let named = |what: &str| format!("providers {what} {word} {at}");
        let mut windows: Vec<Stateful<Div>> = Vec::new();
        for (n, window) in limits.windows.iter().enumerate() {
            let shown = window_row(window, now);
            if shown.label.is_empty() && shown.percent.is_none() && shown.reset.is_empty() {
                continue;
            }
            windows.push(window_line(
                &shown,
                limits.is_kept(),
                format!("{} {n}", named("window")),
                layout,
                mono,
                palette,
            ));
        }
        let mut block = div().min_w_0().flex().flex_col().gap_1();
        if several {
            let mut whose = capital(&login_named(limits, &row.limits));
            let plan = super::usage::account_tag(&limits.plan);
            if !plan.is_empty() {
                whose = format!("{whose} \u{b7} {plan}");
            }
            let words = text_measured(&format!("{} words", named("login")), whose.clone());
            let selector = named("login");
            block = block.child(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .min_w_0()
                    .truncate()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.text)
                    .child(words)
                    .tooltip(move |window, cx| Tooltip::new(whose.clone()).build(window, cx)),
            );
        }
        // A failed read with no number to keep: the person's words, and the
        // source's whole behind the pointer, as they came.
        let unread = (windows.is_empty() && !limits.unknown.is_empty()).then(|| {
            line(
                named("unknown"),
                USAGE_NOT_READ.to_string(),
                Some(limits.unknown.clone()),
            )
        });
        let old = (!windows.is_empty())
            .then(|| old_line(limits, failed, now))
            .flatten()
            .map(|words| {
                let whole = why_kept(limits, failed);
                let whole = (!whole.is_empty()).then(|| whole.to_string());
                line(named("age"), words, whole)
            });
        let none = (several && no_limits_known(&[limits], now))
            .then(|| line(named("no limits"), NO_LIMITS.to_string(), None));
        blocks.push(
            block
                .when(!windows.is_empty(), |el| {
                    el.child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .gap_x_2()
                            .gap_y_1()
                            .children(windows),
                    )
                })
                .children(unread)
                .children(old)
                .children(none),
        );
    }
    let mut said = Vec::new();
    if !several && no_limits_known(&row.limits, now) {
        let selector = format!("providers no limits {}", row.head);
        said.push(line(selector, NO_LIMITS.to_string(), None));
    }
    if row.limits.is_empty() {
        for kind in &row.unread {
            let selector = format!("providers usage {}", kind.kind);
            said.push(line(selector, no_usage_line(kind), None));
        }
    }
    usage_room(layout)
        .flex()
        .flex_col()
        .map(|el| if several { el.gap_3() } else { el.gap_1() })
        .children(blocks)
        .children(said)
}

/// The room of the usage column: its width on one line, and what the line
/// leaves where the row is stacked, two windows at the least.
fn usage_room(layout: LedgerLayout) -> Div {
    div().min_w_0().map(|el| match layout {
        LedgerLayout::Line(_) => el.flex_none().w(rems(WINDOWS_CELL)),
        LedgerLayout::Stacked => el.flex_1().min_w(rems(USAGE_LEAST)),
    })
}

/// A row's harnesses: the labels of the kinds that reach the provider; the
/// models each lists, or why it lists none, under the pointer.
fn harness_cell(row: &Ledger<'_>, layout: LedgerLayout, palette: Palette) -> Stateful<Div> {
    let kinds = row.block.map(|block| block.kinds.as_slice());
    let kinds = kinds.unwrap_or_default();
    let labels: Vec<&str> = kinds.iter().map(|kind| label(kind)).collect();
    let tip: Vec<_> = kinds.iter().map(|kind| models_tip(kind)).collect();
    let selector = format!("providers harness {}", row.head);
    let cell = div();
    #[cfg(all(debug_assertions, unix))]
    let cell = crate::shot::model_tip(cell, row.head, "agents-models-earlier");
    harness_room(cell, layout)
        .id(SharedString::from(selector.clone()))
        .when(!kinds.is_empty(), |el| {
            el.debug_selector(move || selector.clone())
                .tooltip(move |window, cx| {
                    let tip = tip.clone();
                    Tooltip::element(move |_, _| {
                        div()
                            .flex()
                            .flex_col()
                            .children(tip.iter().map(|(models, earlier)| {
                                div().child(models.clone()).when_some(
                                    earlier.clone(),
                                    |el, words| {
                                        el.child(div().text_color(palette.faint).child(words))
                                    },
                                )
                            }))
                    })
                    .build(window, cx)
                })
        })
        .child(div().min_w_0().truncate().child(labels.join(", ")))
}

/// The harness column's cell, at the size of its words.
fn harness_room(cell: Div, layout: LedgerLayout) -> Div {
    cell.flex_none()
        .min_w_0()
        .text_size(rems(TYPE_CODE))
        .line_height(rems(VALUE_LINE))
        .map(|el| match layout {
            LedgerLayout::Line(_) => el.w(rems(HARNESS_CELL)),
            // A long list of them ends at the row's edge.
            LedgerLayout::Stacked => el.max_w_full(),
        })
}

/// The column that counts who burns the provider, a line for each part of
/// its words.
fn uses_cell(uses: Option<(String, String)>, layout: LedgerLayout, palette: Palette) -> Div {
    let cell = div().flex_none().map(|el| match layout {
        LedgerLayout::Line(_) => el.w(rems(USES_CELL)).flex_col(),
        LedgerLayout::Stacked => el.gap_x_1p5(),
    });
    let Some((selector, words)) = uses else {
        return cell;
    };
    let parts: Vec<String> = words.split(" \u{b7} ").map(str::to_string).collect();
    cell.debug_selector(move || selector.clone())
        .flex()
        .text_size(rems(TYPE_META))
        .line_height(rems(VALUE_LINE))
        .text_color(palette.faint)
        .whitespace_nowrap()
        .children(parts)
}

/// The heads of the page's columns, over its first row where the rows stand
/// on one line. The name's stands over the names and not their marks.
fn ledger_heads(layout: LedgerLayout, palette: Palette) -> Option<Div> {
    let LedgerLayout::Line(name) = layout else {
        return None;
    };
    let cells = [
        ("", MARK_BOX),
        ("Provider", name),
        ("Usage", WINDOWS_CELL),
        ("Harness", HARNESS_CELL),
        ("Used By", USES_CELL),
    ];
    let cells = cells.map(|(words, width)| (words.into(), rems(width).into()));
    Some(ui::group_heads(cells.into(), palette).debug_selector(|| "providers heads".to_string()))
}

/// What the page keeps of its acts, for the rows it draws: the row whose
/// menu stands open under its ⋯, the one whose menu a right press opened at
/// the pointer, the kind whose Remove asks, the kind whose last step
/// failed with the step and the yard's words, the kind pulled and its way,
/// and the row the keys walked to.
pub(crate) struct PageActs<'a> {
    pub open: Option<&'a str>,
    pub pressed: Option<&'a str>,
    pub menu: Option<&'a Entity<PopupMenu>>,
    pub spots: &'a PanelSpots,
    pub confirm: Option<&'a str>,
    pub failed: Option<(&'a str, ProviderStep, &'a str)>,
    pub pulled: Option<&'a (String, bool)>,
    pub focused: Option<&'a str>,
}

impl PageActs<'_> {
    /// How the row of `acts` stands: walked to, or with its menu or its
    /// question open.
    fn row_state(&self, acts: Option<&BandActs>) -> RowFill {
        let Some(acts) = acts else {
            return RowFill::Rest;
        };
        let key = Some(acts.key.as_str());
        let asks = self
            .confirm
            .is_some_and(|kind| acts.removes.iter().any(|(held, _)| held == kind));
        RowFill::of(
            self.focused == key,
            self.open == key || self.pressed == key || asks,
        )
    }
}

impl Footplate {
    /// Each act on the Providers page ends what the last one left: a
    /// refused step's popover, a confirm, an open menu, and the Edit panel
    /// that stands in view. One that waits on another page is none of its.
    pub(crate) fn next_provider_act(&mut self) {
        self.agents_failed = None;
        self.agents_undo_failed = None;
        if self.group_panel_shown() {
            self.agents_editing = None;
        }
        if self.route_panel_shown() {
            self.agents_route_editing = None;
        }
        self.agents_route_confirm = None;
        self.agents_route_failed = None;
        self.depots.confirm = None;
        self.depots.failed = None;
        self.providers_failed = None;
        self.providers_confirm = None;
        self.providers_menu = None;
        self.menu_point = None;
        self.agents_group_scroll_to = None;
    }

    /// The menu of the band `key` stands open under its ⋯, or shuts again:
    /// one at a time, as the yard card's does.
    pub(crate) fn toggle_providers_menu(&mut self, key: &str, cx: &mut Context<Self>) {
        let open = self.providers_menu.as_deref() == Some(key);
        let holds =
            (self.provider_band_acts().iter()).any(|band| band.key == key && band.has_menu());
        self.next_provider_act();
        if !open && holds {
            self.providers_menu = Some(key.to_string());
        }
        cx.notify();
    }

    /// A press on a row: the keys act on it from here on.
    fn press_provider(&mut self, key: &str, cx: &mut Context<Self>) {
        self.next_provider_act();
        self.agents_band = Some(key.to_string());
        cx.notify();
    }

    /// A pull of a band's switch, or a band of several kinds' Turn off or
    /// Turn on: the switch stands as pulled at once, and the yard is asked
    /// to turn the kind off or on, with no card and no question. Nothing
    /// while a step is out, or where the model asks nothing.
    pub(crate) fn pull_provider(&mut self, kind: &str, on: bool, cx: &mut Context<Self>) {
        self.next_provider_act();
        if self.providers_pulled.is_some() {
            cx.notify();
            return;
        }
        let step = match on {
            true => ProviderStep::On,
            false => ProviderStep::Off,
        };
        let effects = (self.model.as_mut()).map_or_else(Vec::new, |m| m.provider_step(kind, step));
        if !effects.is_empty() {
            self.providers_pulled = Some((kind.to_string(), on));
            self.change(cx, move |_| effects);
        }
        cx.notify();
    }

    /// The yard's answer to a step of the open yard's: a pull's switch
    /// stands as the status now says; a refusal leaves it as it was read,
    /// with the band red and the popover saying why, until the next act.
    pub(crate) fn provider_stepped(
        &mut self,
        session: u64,
        kind: &str,
        step: ProviderStep,
        refused: bool,
        cx: &mut Context<Self>,
    ) {
        if session != self.session {
            return;
        }
        if self
            .providers_pulled
            .as_ref()
            .is_some_and(|(out, _)| out == kind)
        {
            self.providers_pulled = None;
        }
        if refused {
            self.providers_failed = Some((kind.to_string(), step));
        }
        cx.notify();
    }

    /// Remove <Label>'s sign-in…: its popover stands at the band's ⋯,
    /// asking nothing of the yard yet.
    pub(crate) fn confirm_remove(&mut self, kind: &str, cx: &mut Context<Self>) {
        if self
            .model
            .as_ref()
            .is_some_and(|model| model.provider_step_out().is_some())
        {
            return;
        }
        self.next_provider_act();
        self.providers_confirm = Some(kind.to_string());
        cx.notify();
    }

    /// A band's Sign in again…: the yard is asked for the kind's sign-in
    /// card, as the band's own Sign in button asks, whatever it believes of
    /// the sign-in; the card opens in Decide when it is filed. Nothing while
    /// a step is out.
    pub(crate) fn sign_in_kind_again(&mut self, kind: &str, cx: &mut Context<Self>) {
        if self
            .model
            .as_ref()
            .is_some_and(|model| model.provider_step_out().is_some())
        {
            return;
        }
        self.next_provider_act();
        let kind = kind.to_string();
        self.change(cx, move |m| m.provider_step(&kind, ProviderStep::SignIn));
        cx.notify();
    }

    /// The popover's Remove: the yard removes the kind's sign-in at once.
    pub(crate) fn remove_sign_in(&mut self, kind: &str, cx: &mut Context<Self>) {
        if self
            .model
            .as_ref()
            .is_some_and(|model| model.provider_step_out().is_some())
        {
            return;
        }
        self.next_provider_act();
        let kind = kind.to_string();
        self.change(cx, move |m| m.provider_step(&kind, ProviderStep::Remove));
        cx.notify();
    }

    /// The acts of the page's bands, as the yard was read.
    pub(crate) fn provider_band_acts(&self) -> Vec<BandActs> {
        let Some(model) = self.model.as_ref() else {
            return Vec::new();
        };
        match model.providers() {
            Some(providers) => band_acts(providers, model.provider_status()),
            None => Vec::new(),
        }
    }

    /// Show its groups: Agent groups, with the first of the band's groups
    /// walked to.
    pub(crate) fn show_provider_groups(&mut self, key: &str, cx: &mut Context<Self>) {
        self.next_provider_act();
        let acts = self.provider_band_acts();
        let Some(band) = acts.iter().find(|band| band.key == key) else {
            return;
        };
        match band.groups.first().cloned() {
            Some(group) => self.show_group(&group, cx),
            None => {
                self.agents_entry = YardEntry::Groups;
                self.agents_row_to = true;
                self.agents_band = None;
                cx.notify();
            }
        }
    }

    /// Ask its limits again: the status read once more.
    pub(crate) fn ask_limits_again(&mut self, cx: &mut Context<Self>) {
        self.next_provider_act();
        self.change(cx, Model::ask_limits_again);
        cx.notify();
    }
}

/// A row's controls at its end: its ⋯ with the menu or the question floating
/// under it, and its switch with a refused step's popover under that; the
/// popover hangs from the end itself, `end_spot`, where the row has neither.
#[allow(clippy::too_many_arguments)]
fn row_end(
    end_spot: String,
    step: Option<AnyElement>,
    acts: Option<&BandActs>,
    on: Option<bool>,
    page: &PageActs<'_>,
    why: Option<Div>,
    out: bool,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let mut end = div()
        .flex_none()
        .min_w(rems(BAND_END))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(END_GAP))
        // A press on a control is not the row's.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(step.map(|step| own_press(div()).flex_none().child(step)));
    let mut why = why;
    if let Some(acts) = acts.filter(|acts| acts.has_menu()) {
        let spot = format!("providers menu {}", acts.key);
        let open = page.open == Some(acts.key.as_str());
        let confirm = page.confirm.and_then(|kind| {
            let (kind, label) = acts.removes.iter().find(|(held, _)| held == kind)?;
            let hang = page.spots.hang(&spot, CONFIRM_TALL);
            Some(confirm_panel(kind, label, hang, palette, cx))
        });
        let menu = open
            .then_some(page.menu.cloned())
            .flatten()
            .map(|popup| menu_frame(format!("providers menu list {}", acts.key), popup, cx));
        let dots = dots_control(
            spot.clone(),
            open,
            cx.listener({
                let key = acts.key.clone();
                move |this, _, _, cx| this.toggle_providers_menu(&key, cx)
            }),
        );
        let float = confirm
            .or(menu)
            .or_else(|| on.is_none().then(|| why.take()).flatten());
        end = end.child(kit_hang(dots, spot, page.spots, float));
    }
    if let (Some(on), Some((kind, _))) = (on, acts.and_then(|acts| acts.switch.as_ref())) {
        let spot = format!("providers switch {kind}");
        let tip = match on {
            true => "Turn Off",
            false => "Turn On",
        };
        let click = (!out).then(|| {
            let kind = kind.clone();
            cx.listener(move |this, _: &bool, window, cx| {
                // The kit's Switch focuses itself on click even with
                // tab_stop(false); returning focus keeps Agents keys active
                // when Tab leaves this entry.
                window.focus(&this.focus, cx);
                this.pull_provider(&kind, !on, cx);
            })
        });
        let switch = switch_control(spot.clone(), on, tip.to_string(), click);
        end = end.child(kit_hang(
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
            spot,
            page.spots,
            why.take(),
        ));
    }
    kit_hang(end.relative(), end_spot, page.spots, why)
}

/// What the page draws a row of, whatever stands in it: its selector, how
/// it stands, its acts and whether it is the first and the last of its group.
struct Shell<'a> {
    selector: String,
    acts: Option<&'a BandActs>,
    fill: RowFill,
    ends: (bool, bool),
}

/// A row of the page: `cells` on one line, or the first and the `end` over
/// the others where it is stacked, and `lines` under them, the row's width.
/// A press on it has the keys act on it, and a right press opens its menu.
fn ledger_row(
    shell: Shell<'_>,
    (name, cells, end): (AnyElement, Vec<AnyElement>, AnyElement),
    lines: Vec<AnyElement>,
    layout: LedgerLayout,
    scroll: Option<AnyElement>,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> AnyElement {
    let line = || div().w_full().flex().items_center().gap(rems(CELL_GAP));
    let under = || div().w_full().pl(rems(MARK_ROOM));
    let inside = div().flex_1().min_w_0().flex().flex_col().gap_1();
    let inside = match layout {
        LedgerLayout::Line(_) => inside.child(line().child(name).children(cells).child(end)),
        LedgerLayout::Stacked => inside.child(line().child(name).child(end)).child(
            under()
                .flex()
                .flex_wrap()
                .items_end()
                .gap_x(rems(CELL_GAP))
                .gap_y_1()
                .children(cells),
        ),
    };
    let inside = inside.children(lines.into_iter().map(|line| under().child(line)));
    let row = page_row(
        shell.selector,
        shell.ends,
        shell.fill,
        shell.acts.is_some(),
        palette,
    )
    .child(inside)
    .children(scroll);
    let Some(acts) = shell.acts else {
        return row.into_any_element();
    };
    let key = acts.key.clone();
    let row = row.on_click(cx.listener(move |this, _, _, cx| this.press_provider(&key, cx)));
    match acts.has_menu() {
        true => menu_on_right_press(row, acts.key.clone(), cx).into_any_element(),
        false => row.into_any_element(),
    }
}

/// The "Providers" entry's page: a row for each provider that a kind in use
/// reaches, its mark, its name with its plan, its usage windows, its harness,
/// who burns it, its ⋯ and its switch, and under them what needs the person;
/// then a row for each thing that needs the person and is of no provider's
/// row; then, under "Not in Use", a row for each kind the yard can bring in,
/// with how far it is and its next step; and the kinds it cannot on a quiet
/// line under them. Before the read of `Providers`, the page holds the rows
/// of the needs alone, which the status says. `page` is what the window keeps
/// of the page's acts, and `scroll` what brings a row in view, by its key.
#[allow(clippy::too_many_arguments)]
pub(crate) fn providers_available(
    body: Stateful<Div>,
    model: &Model,
    needing: &[Need<'_>],
    providers: Option<&Providers>,
    status: Option<&ProviderStatus>,
    layout: LedgerLayout,
    page: PageActs<'_>,
    scroll: impl Fn(&str, bool, &mut Context<Footplate>) -> Option<AnyElement>,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Stateful<Div> {
    let now = chrono::Local::now();
    let mono = select::mono(cx);
    let none = Providers::default();
    let known = providers.unwrap_or(&none);
    let blocks = blocks(known);
    let acts = band_acts(known, status);
    let cards = model.step_cards();
    let out = model.provider_step_out().is_some();
    let paused: Vec<&str> = status
        .map(|status| status.paused.iter().map(|p| p.group.as_str()).collect())
        .unwrap_or_default();
    let offers: Vec<Offer> = not_in_use(known)
        .into_iter()
        .map(|kind| Offer {
            kind,
            state: row_state(kind, needing, status, &cards),
            needs: needing
                .iter()
                .filter(
                    |need| matches!(need, Need::SignedOut { kind: out, .. } if *out == kind.kind),
                )
                .collect(),
        })
        .collect();
    let (by_block, alone) = needs_by_block(&blocks, needing, known, status);
    // A sign-in lost of a kind that has a row under "Not in Use" stands in
    // that row, and not in one of its own as well.
    let alone: Vec<Ledger> = alone
        .into_iter()
        .filter(|need| {
            !matches!(need, Need::SignedOut { kind, .. }
                if offers.iter().any(|offer| offer.kind.kind == *kind))
        })
        .map(|need| {
            let mut extras = Vec::new();
            if let Need::SignedOut { kind, .. } = need {
                extras.push(Extra::Step {
                    kind: kind.to_string(),
                    label: need_head(need, known).to_string(),
                    next: next(kind, ProviderStep::SignInAgain, &cards),
                });
            }
            Ledger {
                head: need_head(need, known),
                block: None,
                needs: vec![need],
                limits: Vec::new(),
                unread: Vec::new(),
                extras,
            }
        })
        .collect();
    let mut rows: Vec<(Ledger, Option<&BandActs>)> = Vec::new();
    for ((block, needs), band) in blocks.iter().zip(by_block).zip(&acts) {
        // What the row offers of its kinds: "Sign In Again…" for each whose
        // sign-in was lost, and the line of each signed in that no stage
        // uses.
        let several = block.kinds.len() > 1;
        let mut extras = Vec::new();
        for kind in &block.kinds {
            let state = row_state(kind, needing, status, &cards);
            if let Some(next) = state
                .next
                .filter(|next| next.step == ProviderStep::SignInAgain)
            {
                extras.push(Extra::Step {
                    kind: kind.kind.clone(),
                    label: label(kind).to_string(),
                    next,
                });
            }
            if state.unstaged {
                extras.push(Extra::Unstaged {
                    kind: kind.kind.clone(),
                    label: several.then(|| label(kind).to_string()),
                });
            }
        }
        rows.push((
            Ledger {
                head: block.head(),
                block: Some(block),
                needs,
                limits: status
                    .map(|status| block_limits(block, status))
                    .unwrap_or_default(),
                unread: block
                    .kinds
                    .iter()
                    .copied()
                    .filter(|kind| status.is_some_and(|status| unread_by_sources(status, kind)))
                    .collect(),
                extras,
            },
            Some(band),
        ));
    }
    rows.extend(alone.into_iter().map(|row| (row, None)));
    // The popover of a refused step, for the row that holds its kind.
    let why_for = |kinds: &[&ProviderKind], end: &str, cx: &mut Context<Footplate>| {
        let (kind, step, words) = page.failed?;
        let held = kinds.iter().find(|held| held.kind == kind)?;
        Some(why_panel(
            format!("providers {kind}"),
            stayed(label(held), step),
            words,
            kind_fix(held, needing, status, &cards),
            page.spots.hang(end, WHY_TALL),
            palette,
            cx,
        ))
    };
    let headed = matches!(layout, LedgerLayout::Line(_));
    let mut body = body;
    if !rows.is_empty() {
        let count = rows.len();
        let mut drawn = Vec::new();
        for (place, (row, band)) in rows.iter().enumerate() {
            let kinds: Vec<&ProviderKind> = match row.block {
                Some(block) => block.kinds.clone(),
                None => row
                    .needs
                    .iter()
                    .filter_map(|need| match need {
                        Need::SignedOut { kind, .. } => {
                            known.kinds.iter().find(|known| known.kind == *kind)
                        }
                        _ => None,
                    })
                    .collect(),
            };
            let failed = page
                .failed
                .is_some_and(|(kind, ..)| kinds.iter().any(|held| held.kind == kind));
            let on = band.and_then(|band| {
                let (kind, read) = band.switch.as_ref()?;
                Some(match page.pulled {
                    Some((pulled, on)) if pulled == kind => *on,
                    _ => *read,
                })
            });
            // Off where every kind of it is turned off: its switch, or each
            // of its menu's turns, stands off.
            let off = band.is_some_and(|band| {
                (on.is_some() || !band.turns.is_empty())
                    && on != Some(true)
                    && band.turns.iter().all(|(.., on)| !on)
            });
            let over = row.over(&now);
            let state = band_lamp(&row.needs, failed || over, off);
            let head = row.head.to_string();
            let selector = match (row.block, row.needs.first()) {
                (None, Some(need)) => format!("providers need {}", need_key(need)),
                _ => format!("providers block {head}"),
            };
            let end_spot = format!("{selector} end");
            let why = why_for(&kinds, &end_spot, cx);
            let uses = row
                .block
                .map(|block| (format!("providers uses {head}"), band_uses(block, &paused)));
            let cause = (!row.needs.is_empty()).then(|| {
                (
                    format!("providers cause {head}"),
                    cause_line(&row.needs, known, &now),
                )
            });
            // Its place in its columns is kept where one row stands under
            // another's heads, and no empty cell where it is stacked.
            let mut cells = Vec::new();
            if headed || !row.limits.is_empty() || !row.unread.is_empty() {
                let failed = model.limits_failed();
                let usage = usage_cell(row, failed, layout, &now, mono.as_ref(), palette);
                cells.push(usage.into_any_element());
            }
            if headed || row.block.is_some() {
                cells.push(harness_cell(row, layout, palette).into_any_element());
                cells.push(uses_cell(uses, layout, palette).into_any_element());
            }
            let name = name_cell(row, state, over, layout, known, &now, off, palette);
            let end = row_end(end_spot, None, *band, on, &page, why, out, palette, cx);
            drawn.push(ledger_row(
                Shell {
                    selector,
                    acts: *band,
                    fill: page.row_state(*band),
                    ends: (place == 0 && !headed, place + 1 == count),
                },
                (name.into_any_element(), cells, end.into_any_element()),
                row_lines(row, cause, out, model.providers_asking(), palette, cx),
                layout,
                band.and_then(|band| scroll(&band.key, place == 0, cx)),
                palette,
                cx,
            ));
        }
        body = body.child(
            page_group("providers rows", palette)
                .children(ledger_heads(layout, palette))
                .children(drawn),
        );
    }
    if !offers.is_empty() {
        body = body.child(
            div()
                .debug_selector(|| "providers not in use".to_string())
                .flex_none()
                .child(ui::section_label("providers-spare", NOT_IN_USE, palette)),
        );
        let count = offers.len();
        let mut drawn = Vec::new();
        for (place, offer) in offers.iter().enumerate() {
            let word = offer.kind.kind.clone();
            let band = acts.iter().find(|band| band.key == format!("offer {word}"));
            let failed = page.failed.is_some_and(|(kind, ..)| kind == word);
            let end_spot = format!("providers offer {word} end");
            let why = why_for(&[offer.kind], &end_spot, cx);
            let step = offer.state.next.as_ref().map(|next| {
                step_control(
                    &word,
                    next,
                    step_words(next.step, label(offer.kind), false),
                    out,
                    cx,
                )
            });
            let ways = ways_words(&offer.kind.ways);
            let under = (!ways.is_empty()).then(|| {
                let word = word.clone();
                meta_line(ways.to_string(), palette)
                    .line_height(rems(1.))
                    .debug_selector(move || format!("providers ways {word}"))
            });
            let said = offer_words(&offer.state);
            let name = named_cell(
                div()
                    .id(SharedString::from(format!("providers offer name {word}")))
                    .debug_selector({
                        let word = word.clone();
                        move || format!("providers offer name {word}")
                    }),
                (
                    band_lamp(&offer.needs, failed, true),
                    format!("providers dot {word}"),
                ),
                match offer.kind.provider.as_str() {
                    "" => label(offer.kind),
                    maker => maker,
                },
                under,
                layout,
                true,
                palette,
            );
            let state =
                usage_room(layout).child(meta_line(said.to_string(), palette).debug_selector({
                    let word = word.clone();
                    move || match said == NOT_INSTALLED {
                        true => format!("providers installs {word}"),
                        false => format!("providers state {word}"),
                    }
                }));
            let harness = harness_room(div(), layout)
                .text_color(palette.faint)
                .child(label(offer.kind).to_string());
            let end = row_end(end_spot, step, band, None, &page, why, out, palette, cx)
                .when(headed, |el| el.flex_1());
            let lines = (!offer.needs.is_empty()).then(|| {
                let cause = (
                    format!("providers cause {word}"),
                    cause_line(&offer.needs, known, &now),
                );
                let color = cause_color(offer.needs.first().copied(), palette);
                cause_row(Some(cause), Vec::new(), color).into_any_element()
            });
            drawn.push(ledger_row(
                Shell {
                    selector: format!("providers offer {word}"),
                    acts: band,
                    fill: page.row_state(band),
                    ends: (place == 0, place + 1 == count),
                },
                (
                    name.into_any_element(),
                    vec![state.into_any_element(), harness.into_any_element()],
                    end.into_any_element(),
                ),
                lines.into_iter().collect(),
                layout,
                band.and_then(|band| scroll(&band.key, place == 0 && rows.is_empty(), cx)),
                palette,
                cx,
            ));
        }
        body = body.child(page_group("providers spare rows", palette).children(drawn));
    }
    if let Some(providers) = providers {
        let idle = idle(providers);
        if !idle.is_empty() {
            body = body.child(
                quiet("providers idle", idle_line(&idle), palette)
                    .pt_3()
                    .px(px(ui::GROUP_SIDE)),
            );
        }
        if providers.kinds.is_empty() {
            body = body.child(quiet(
                "providers none",
                "The yard names no harness kinds".to_string(),
                palette,
            ));
        }
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{LimitsKind, PausedGroup, ProviderName};

    fn kind(kind: &str, label: &str, provider: &str, in_use: bool) -> ProviderKind {
        ProviderKind {
            kind: kind.into(),
            label: label.into(),
            provider: provider.into(),
            in_use,
            ..Default::default()
        }
    }

    fn used(name: &str, model: &str, provider: &str) -> ProviderUse {
        ProviderUse {
            name: name.into(),
            model: model.into(),
            provider: provider.into(),
            routed: true,
        }
    }

    fn maker(name: &str, label: &str) -> ProviderName {
        ProviderName {
            name: name.into(),
            label: label.into(),
        }
    }

    /// A kind the yard can bring in, as it says it: installed or not, a file
    /// to fetch, the ways it signs in, and how it is signed in.
    fn bringable(installed: bool, fetch: bool, signed_in: &str) -> ProviderKind {
        ProviderKind {
            installed: Some(installed),
            fetch,
            ways: vec!["ChatGPT".into(), "API key".into()],
            signed_in: signed_in.into(),
            ..kind("codex", "Codex", "OpenAI", false)
        }
    }

    /// A card that stands open for a step, as the yard marks it.
    fn card(kind: &str, step: &str, ask: u64) -> StepCard {
        StepCard {
            kind: kind.into(),
            step: step.into(),
            bead: "yard-providers".into(),
            ask,
        }
    }

    /// Each row's next step is the first that applies, its lamps are the
    /// yard's three words, and a step whose card is open names it, so that
    /// the row says "in Decide" and opens that card.
    #[test]
    fn a_row_offers_the_first_step_that_applies_and_the_card_that_stands_for_it() {
        let none: [Need; 0] = [];
        // Not installed, with a file to fetch: Install.
        let state = row_state(&bringable(false, true, ""), &none, None, &[]);
        assert_eq!(
            (state.installed, state.signed_in, state.in_use),
            (false, false, false)
        );
        assert_eq!(
            state.next,
            Some(Next {
                step: ProviderStep::Install,
                card: None
            })
        );
        assert!(!state.unstaged);
        // Not installed and nothing to fetch: no step.
        assert_eq!(
            row_state(&bringable(false, false, ""), &none, None, &[]).next,
            None
        );
        // Installed and not signed in: Sign in.
        let state = row_state(&bringable(true, true, ""), &none, None, &[]);
        assert!(state.installed && !state.signed_in);
        assert_eq!(state.next.unwrap().step, ProviderStep::SignIn);
        // Installed with no way to sign in: no step.
        let wayless = ProviderKind {
            ways: Vec::new(),
            ..bringable(true, true, "")
        };
        assert_eq!(row_state(&wayless, &none, None, &[]).next, None);
        // Signed in: no step.
        let state = row_state(&bringable(true, true, "key"), &none, None, &[]);
        assert!(state.signed_in);
        assert_eq!(state.next, None);
        // A sign-in lost comes first, signed in or not, and asks `sign_in`.
        let lost = [Need::SignedOut {
            kind: "codex",
            at: "",
            who: String::new(),
        }];
        let state = row_state(&bringable(true, true, "key"), &lost, None, &[]);
        assert_eq!(state.next.as_ref().unwrap().step, ProviderStep::SignInAgain);
        assert_eq!(ProviderStep::SignInAgain.word(), "sign_in");
        // Another kind's sign-in lost is not this one's.
        let others = [Need::SignedOut {
            kind: "claude",
            at: "",
            who: String::new(),
        }];
        assert_eq!(
            row_state(&bringable(true, true, "key"), &others, None, &[]).next,
            None
        );
        // A card open for the step stands for it, and one for another step
        // or kind does not.
        let cards = [
            card("codex", "sign_in", 7),
            card("claude", "install", 8),
            card("codex", "install", 9),
        ];
        let state = row_state(&bringable(false, true, ""), &none, None, &cards);
        assert_eq!(
            state.next,
            Some(Next {
                step: ProviderStep::Install,
                card: Some(("yard-providers".into(), 9))
            })
        );
        let state = row_state(&bringable(true, true, "key"), &lost, None, &cards[1..]);
        assert_eq!(state.next.unwrap().card, None);
        // No step sends `use`.
        for step in [
            ProviderStep::Install,
            ProviderStep::SignIn,
            ProviderStep::SignInAgain,
            ProviderStep::Off,
            ProviderStep::On,
            ProviderStep::Remove,
        ] {
            assert_ne!(step.word(), "use");
        }
    }

    /// A kind that groups run, as the yard says it: installed, with its ways,
    /// signed in as `signed_in` says (nothing, where it is not), and run by
    /// the groups named.
    fn run_by(signed_in: &str, groups: &[&str]) -> ProviderKind {
        ProviderKind {
            in_use: !groups.is_empty(),
            groups: groups.iter().map(|name| used(name, "", "codex")).collect(),
            ..bringable(true, true, signed_in)
        }
    }

    /// What the status says is paused: each group named, of the kind Codex.
    fn status_pausing(groups: &[&str]) -> ProviderStatus {
        ProviderStatus {
            paused: groups
                .iter()
                .map(|group| PausedGroup {
                    group: group.to_string(),
                    kind: "codex".into(),
                })
                .collect(),
            ..Default::default()
        }
    }

    /// The steps a kind's menu offers, in the order they stand, while the
    /// groups named are paused.
    fn menu_of(kind: &ProviderKind, paused: &[&str]) -> Vec<ProviderStep> {
        let status = status_pausing(paused);
        let state = row_state(kind, &[], Some(&status), &[]);
        state.menu.iter().map(|next| next.step).collect()
    }

    /// A row's menu offers what the kind can take now, from the groups the
    /// status says are paused: Turn off while a group works, Turn on once
    /// every one is paused, and with it Remove sign-in where the kind is
    /// signed in. A kind no group runs is off already, as the yard counts it,
    /// and can be signed out. No status read, or a yard from before the
    /// fields, offers none. A card open for a step stands for its item.
    #[test]
    fn a_rows_menu_offers_turn_off_turn_on_and_remove_by_what_the_status_says() {
        use ProviderStep::{Off, On, Remove};
        let groups = ["a", "b"];
        // A group works: Turn off, signed in or not, and while only some are
        // paused.
        assert_eq!(menu_of(&run_by("key", &groups), &[]), [Off]);
        assert_eq!(menu_of(&run_by("", &groups), &[]), [Off]);
        assert_eq!(menu_of(&run_by("key", &groups), &["a"]), [Off]);
        // Every group paused: Turn on, and Remove sign-in where it is signed
        // in.
        assert_eq!(menu_of(&run_by("key", &groups), &groups), [On, Remove]);
        assert_eq!(menu_of(&run_by("", &groups), &groups), [On]);
        // The status names the groups of every kind: only a kind's own count.
        assert_eq!(menu_of(&run_by("key", &["a"]), &["x", "y"]), [Off]);
        let other_kind_paused = ProviderStatus {
            paused: vec![PausedGroup {
                group: "a".into(),
                kind: "claude".into(),
            }],
            ..Default::default()
        };
        assert_eq!(
            row_state(&run_by("key", &["a"]), &[], Some(&other_kind_paused), &[])
                .menu
                .iter()
                .map(|next| next.step)
                .collect::<Vec<_>>(),
            [Off]
        );
        // No group runs it: nothing to turn on or off, and a sign-in to remove
        // where there is one.
        assert_eq!(menu_of(&run_by("key", &[]), &[]), [Remove]);
        assert!(menu_of(&run_by("", &[]), &[]).is_empty());
        // A crew member that runs the kind is no group: its groups decide,
        // and the yard says in a line which member to move.
        let crewed = ProviderKind {
            crew: vec![used("porter", "", "codex")],
            ..run_by("key", &["a"])
        };
        assert_eq!(menu_of(&crewed, &[]), [Off]);
        // Nothing is said of what is paused before the status is read, and a
        // yard from before the fields serves none of the steps.
        assert!(
            row_state(&run_by("key", &["a"]), &[], None, &[])
                .menu
                .is_empty()
        );
        let old = ProviderKind {
            installed: None,
            ..run_by("key", &["a"])
        };
        let status = status_pausing(&["a"]);
        assert!(row_state(&old, &[], Some(&status), &[]).menu.is_empty());
        // The menu is the next step's no more than the next step is the
        // menu's: a signed in kind has no next step.
        let state = row_state(&run_by("key", &["a"]), &[], Some(&status), &[]);
        assert_eq!(state.next, None);
        assert_eq!(state.menu.len(), 2);
        // A card open for a step of this kind stands for its item, and one
        // for another kind or step does not.
        let cards = [
            card("codex", "remove", 4),
            card("codex", "off", 5),
            card("claude", "on", 6),
        ];
        let state = row_state(&run_by("key", &["a"]), &[], Some(&status), &cards);
        assert_eq!(
            state.menu,
            [
                Next {
                    step: On,
                    card: None
                },
                Next {
                    step: Remove,
                    card: Some(("yard-providers".into(), 4))
                }
            ]
        );
        // What each step asks the yard for, and what its item says.
        assert_eq!(
            [Off, On, Remove].map(ProviderStep::word),
            ["off", "on", "remove"]
        );
        assert_eq!(
            [Off, On, Remove].map(ProviderStep::label),
            ["Turn off", "Turn on", "Remove sign-in"]
        );
    }

    /// A band of one kind turns it off and on by its switch, which stands
    /// as the status reads it; a band of several by an item for each kind in
    /// its menu, named; a kind whose groups are all paused and that is
    /// signed in can have its sign-in removed. The bands under "Not in use"
    /// follow, with Remove alone. The words a refusal and a confirm say.
    #[test]
    fn a_band_of_one_kind_has_a_switch_and_one_of_several_names_each_in_its_menu() {
        let burning = |name: &str, harness: &str, word: &str| {
            let mut run = bringable(true, true, "key");
            run.kind = harness.into();
            run.label = harness.into();
            run.provider = String::new();
            run.in_use = true;
            run.groups = vec![used(name, "", word)];
            run
        };
        let opencode = burning("a", "opencode", "claude");
        let spare = bringable(true, true, "ChatGPT");
        let providers = Providers {
            kinds: vec![
                burning("e", "claude", "claude"),
                burning("f", "codex", "codex"),
                opencode,
                burning("g", "grok", "grok"),
                ProviderKind {
                    kind: "spare".into(),
                    label: "Spare".into(),
                    ..spare
                },
            ],
            ..Default::default()
        };
        let status = ProviderStatus {
            paused: vec![PausedGroup {
                group: "g".into(),
                kind: "grok".into(),
            }],
            ..Default::default()
        };
        let acts = band_acts(&providers, Some(&status));
        let keys: Vec<&str> = acts.iter().map(|band| band.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "block word claude",
                "block word codex",
                "block word grok",
                "offer spare"
            ]
        );
        // Two kinds in a band: no switch, each kind's turn named, on.
        assert_eq!(acts[0].switch, None);
        assert_eq!(
            acts[0].turns,
            [
                ("claude".to_string(), "claude".to_string(), true),
                ("opencode".to_string(), "opencode".to_string(), true)
            ]
        );
        assert_eq!(acts[0].groups, ["e", "a"]);
        // One kind, working: its switch on, nothing to remove.
        assert_eq!(acts[1].switch, Some(("codex".to_string(), true)));
        assert!(acts[1].removes.is_empty());
        // One kind, its group paused: its switch off, and its sign-in can go.
        assert_eq!(acts[2].switch, Some(("grok".to_string(), false)));
        assert_eq!(acts[2].removes, [("grok".to_string(), "grok".to_string())]);
        // A kind no group runs is off as the yard counts it: Remove alone.
        assert_eq!(
            acts[3].removes,
            [("spare".to_string(), "Spare".to_string())]
        );
        assert!(acts[3].switch.is_none() && acts[3].groups.is_empty());
        // Every kind in use that the yard can sign in has its Sign in again,
        // signed in or not; a kind not in use has its own row's step instead.
        assert_eq!(
            acts[0].sign_ins,
            [
                ("claude".to_string(), "claude".to_string()),
                ("opencode".to_string(), "opencode".to_string())
            ]
        );
        assert_eq!(
            acts[1].sign_ins,
            [("codex".to_string(), "codex".to_string())]
        );
        assert!(acts[3].sign_ins.is_empty());
        // Not installed, or with no way to sign in, it has none.
        let mut wayless = providers.clone();
        wayless.kinds[1].ways.clear();
        wayless.kinds[2].installed = Some(false);
        let wayless = band_acts(&wayless, Some(&status));
        assert!(wayless[1].sign_ins.is_empty());
        assert_eq!(
            wayless[0].sign_ins,
            [("claude".to_string(), "claude".to_string())]
        );
        // Before the status, nothing to switch or remove; signing in needs
        // no status.
        assert!(
            band_acts(&providers, None)
                .iter()
                .all(|band| band.switch.is_none() && band.removes.is_empty())
        );
        assert_eq!(band_acts(&providers, None)[1].sign_ins.len(), 1);
        // The menu: after the turns and before the removes, under the one
        // separator; the kind named on a band of several; off while a step is
        // out; and `in Decide →` where its card stands open.
        let items =
            |band: &BandActs, out: bool, cards: &[StepCard]| -> Vec<(String, String, bool, bool)> {
                provider_menu_entries(band, out, cards)
                    .into_iter()
                    .map(|entry| (entry.selector, entry.label, entry.separated, entry.disabled))
                    .collect()
            };
        let mut both = acts[0].clone();
        both.removes = vec![("claude".to_string(), "claude".to_string())];
        let labels: Vec<String> = items(&both, false, &[])
            .into_iter()
            .map(|(_, label, ..)| label)
            .collect();
        assert_eq!(
            labels,
            [
                "Show Groups",
                "Refresh Limits",
                "Turn Off claude",
                "Turn Off opencode",
                "Sign In to claude Again\u{2026}",
                "Sign In to opencode Again\u{2026}",
                "Remove claude's Sign-In\u{2026}",
            ]
        );
        assert_eq!(
            items(&acts[1], false, &[]),
            [
                (
                    "providers menu item block word codex groups".to_string(),
                    "Show Groups".to_string(),
                    false,
                    false
                ),
                (
                    "providers menu item block word codex limits".to_string(),
                    "Refresh Limits".to_string(),
                    false,
                    false
                ),
                (
                    "providers menu item codex sign_in".to_string(),
                    "Sign In Again\u{2026}".to_string(),
                    true,
                    false
                ),
            ]
        );
        assert!(items(&acts[1], true, &[])[2].3);
        let open = [card("codex", "sign_in", 7)];
        assert_eq!(
            items(&acts[1], true, &open)[2],
            (
                "providers menu item codex sign_in".to_string(),
                OPEN_IN_DECIDE.to_string(),
                true,
                false
            )
        );
        // Another step's card does not stand for it.
        assert_eq!(
            items(&acts[1], false, &[card("codex", "install", 7)])[2].1,
            "Sign In Again\u{2026}"
        );
        // The words.
        assert_eq!(stayed("Codex", ProviderStep::Off), "Codex stayed on");
        assert_eq!(stayed("Kimi", ProviderStep::On), "Kimi stayed off");
        assert_eq!(
            stayed("Kimi", ProviderStep::Remove),
            "Kimi stayed signed in"
        );
        assert_eq!(remove_words("Kimi"), "Remove Kimi's Sign-In\u{2026}");
        assert_eq!(
            remove_question("Kimi"),
            "Remove Kimi's sign-in from the yard? This deletes its key and signs it out. It cannot be undone."
        );
        // A band's lamp: red over all, hollow where off, green otherwise.
        assert_eq!(band_lamp(&[], true, true), Lamp::Failed);
        assert_eq!(band_lamp(&[], false, true), Lamp::Off);
        assert_eq!(band_lamp(&[], false, false), Lamp::Ok);
    }

    /// A kind signed in and on that no route names a group of is unstaged:
    /// no group at all, or groups no route names. One not signed in is not,
    /// nor one turned off.
    #[test]
    fn a_kind_signed_in_that_no_route_reaches_is_unstaged() {
        let none: [Need; 0] = [];
        let signed = bringable(true, true, "ChatGPT");
        assert!(row_state(&signed, &none, None, &[]).unstaged);
        let unrouted = ProviderKind {
            groups: vec![ProviderUse {
                routed: false,
                ..used("codex-workers", "", "codex")
            }],
            in_use: true,
            ..signed.clone()
        };
        let state = row_state(&unrouted, &none, None, &[]);
        assert!(state.unstaged && state.in_use);
        // On as the status reads it: its menu offers Turn off.
        let working = status_pausing(&[]);
        assert!(row_state(&unrouted, &none, Some(&working), &[]).unstaged);
        // Off: every group of it paused, so the menu offers Turn on, and no
        // bead would reach it either way.
        let paused = status_pausing(&["codex-workers"]);
        let state = row_state(&unrouted, &none, Some(&paused), &[]);
        assert!(state.signed_in && !state.unstaged);
        let routed = ProviderKind {
            groups: vec![
                ProviderUse {
                    routed: false,
                    ..used("codex-workers", "", "codex")
                },
                used("workers", "", "codex"),
            ],
            ..unrouted.clone()
        };
        assert!(!row_state(&routed, &none, None, &[]).unstaged);
        assert!(!row_state(&bringable(true, true, ""), &none, None, &[]).unstaged);
    }

    /// A yard from before the fields sends none of them: its kinds offer no
    /// step, even where the older status says a sign-in was lost; none is
    /// unstaged (every group reads as routed), none has a row under "Not in
    /// use", and the quiet line names every kind not in use.
    #[test]
    fn a_kind_from_a_yard_before_the_steps_offers_none_and_stands_in_the_quiet_line() {
        let old: Providers = serde_json::from_str(
            r#"{"kinds": [
                {"kind": "claude", "label": "Claude Code", "in_use": true,
                 "groups": [{"name": "builders"}]},
                {"kind": "codex", "label": "Codex", "in_use": false}]}"#,
        )
        .unwrap();
        // Nor does its menu, whatever the status says is paused.
        let paused = status_pausing(&["builders"]);
        for kind in &old.kinds {
            let state = row_state(kind, &[], Some(&paused), &[]);
            assert_eq!(state.next, None);
            assert!(state.menu.is_empty());
            assert!(!state.unstaged);
            assert!(!offered(kind));
        }
        let lost = [Need::SignedOut {
            kind: "claude",
            at: "",
            who: String::new(),
        }];
        let state = row_state(&old.kinds[0], &lost, None, &[]);
        assert_eq!(state.next, None);
        assert!(!state.unstaged);
        assert!(not_in_use(&old).is_empty());
        assert_eq!(
            idle_line(&idle(&old)),
            "Not brought in by this yard: Codex."
        );
        // A yard that says it can bring Codex in gives it a row, and leaves
        // the quiet line to the kinds it cannot.
        let new = Providers {
            kinds: vec![
                bringable(false, true, ""),
                kind("grok", "Grok", "xAI", false),
            ],
            ..Default::default()
        };
        assert_eq!(
            not_in_use(&new)
                .iter()
                .map(|kind| kind.kind.as_str())
                .collect::<Vec<_>>(),
            ["codex"]
        );
        assert_eq!(idle_line(&idle(&new)), "Not brought in by this yard: Grok.");
    }

    /// How a kind signs in, in the row's words.
    #[test]
    fn the_ways_to_sign_in_are_a_subscription_a_key_or_either() {
        let ways = |ways: &[&str]| ways.iter().map(|way| way.to_string()).collect::<Vec<_>>();
        assert_eq!(
            ways_words(&ways(&["ChatGPT", "API key"])),
            "Subscription or key"
        );
        assert_eq!(
            ways_words(&ways(&[
                "Claude subscription",
                "Anthropic Console (API usage billing)"
            ])),
            "Subscription"
        );
        assert_eq!(ways_words(&ways(&["API key"])), "Key");
        assert_eq!(ways_words(&[]), "");
    }

    /// The line the yard writes on a step's card names its kind and step,
    /// and no other line does.
    #[test]
    fn a_step_card_is_known_by_the_line_the_yard_writes_on_it() {
        assert_eq!(
            model::step_marker(r#"provider_step: {"kind":"codex","step":"install"}"#),
            Some(("codex".into(), "install".into()))
        );
        assert_eq!(model::step_marker("requested_by: jo"), None);
        assert_eq!(model::step_marker("provider_step: nonsense"), None);
    }

    /// A provider word is shown by the maker the yard's table gives it, and
    /// as it comes where the table has none for it, or has it with no label,
    /// as a yard from before the table has none at all.
    #[test]
    fn a_provider_word_is_shown_by_its_maker_and_as_it_comes_where_the_yard_names_none() {
        let providers = Providers {
            providers: vec![maker("claude", "Anthropic"), maker("kimi", "")],
            ..Default::default()
        };
        assert_eq!(provider_label(&providers, "claude"), "Anthropic");
        assert_eq!(provider_label(&providers, "codex"), "codex");
        assert_eq!(provider_label(&providers, "kimi"), "kimi");
        assert_eq!(provider_label(&Providers::default(), "claude"), "claude");
    }

    /// A block for each provider with a kind in use, in the order its first
    /// such kind comes, the kinds under it in the yard's order; a kind not
    /// in use is in none, and a harness with no provider is its own block
    /// under its label.
    #[test]
    fn the_blocks_are_the_providers_that_have_a_kind_in_use() {
        let providers = Providers {
            kinds: vec![
                kind("claude", "Claude Code", "Anthropic", true),
                kind("codex", "Codex", "OpenAI", false),
                kind("opencode", "opencode", "", true),
                kind("pi", "pi", "", true),
                // Another harness of a provider that has one in use: it
                // joins that block, though it comes after the others.
                kind("claude-two", "Claude Two", "Anthropic", true),
                kind("grok", "Grok", "xAI", false),
            ],
            ..Default::default()
        };
        let blocks = blocks(&providers);
        let heads: Vec<&str> = blocks.iter().map(Block::head).collect();
        assert_eq!(heads, ["Anthropic", "opencode", "pi"]);
        let anthropic: Vec<&str> = blocks[0].kinds.iter().map(|k| k.kind.as_str()).collect();
        assert_eq!(anthropic, ["claude", "claude-two"]);
        let idle = idle(&providers);
        assert_eq!(
            idle.iter().map(|k| k.kind.as_str()).collect::<Vec<_>>(),
            ["codex", "grok"]
        );
        assert_eq!(
            idle_line(&idle),
            "Not brought in by this yard: Codex, Grok."
        );
    }

    /// A harness may reach several providers, so a kind stands in the block
    /// of each provider its groups and crew members burn, each block headed
    /// by the provider's maker where the yard names one and by the word as it
    /// comes where not: two words of one maker are two blocks with one head.
    /// A use that names no provider leaves its kind in the block it stood in
    /// before the yard named any, and from a yard that names none every use
    /// is such a use, so the blocks are those of a yard with no uses at all.
    #[test]
    fn a_kind_stands_in_the_block_of_each_provider_its_uses_burn() {
        let mut claude = kind("claude", "Claude Code", "Anthropic", true);
        claude.groups = vec![
            used("builders", "opus", "claude"),
            used("labs", "", "claude-work"),
        ];
        claude.crew = vec![used("yardmaster", "", "claude")];
        let mut codex = kind("codex", "Codex", "OpenAI", true);
        codex.groups = vec![used("workers", "", "codex")];
        // opencode brings others' models: two providers, and a use that
        // names none, which leaves it a block of its own under its label.
        let mut opencode = kind("opencode", "opencode", "", true);
        opencode.groups = vec![
            used("a", "", "codex"),
            used("b", "", "claude"),
            used("c", "", ""),
        ];
        opencode.crew = vec![used("d", "", "codex")];
        // A word the yard has no maker for stands as it comes.
        let mut pi = kind("pi", "pi", "", true);
        pi.groups = vec![used("e", "", "kimi")];
        let mut providers = Providers {
            kinds: vec![
                claude,
                codex,
                opencode,
                pi,
                kind("grok", "Grok", "xAI", false),
            ],
            providers: vec![
                maker("claude", "Anthropic"),
                maker("claude-work", "Anthropic"),
                maker("codex", "OpenAI"),
            ],
        };
        let shown: Vec<(&str, Vec<&str>)> = blocks(&providers)
            .iter()
            .map(|block| {
                (
                    block.head(),
                    block.kinds.iter().map(|kind| kind.kind.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Anthropic", vec!["claude", "opencode"]),
                ("Anthropic", vec!["claude"]),
                ("OpenAI", vec!["codex", "opencode"]),
                ("opencode", vec!["opencode"]),
                ("kimi", vec!["pi"]),
            ]
        );
        // From a yard that names no provider, every use is bare: each kind
        // stands once, under its maker or its label.
        for kind in &mut providers.kinds {
            for used in kind.groups.iter_mut().chain(kind.crew.iter_mut()) {
                used.provider.clear();
            }
        }
        providers.providers.clear();
        let heads: Vec<&str> = blocks(&providers).iter().map(Block::head).collect();
        assert_eq!(heads, ["Anthropic", "OpenAI", "opencode", "pi"]);
    }

    /// The crew members are every one that runs a kind, the kinds in the
    /// yard's order and each kind's members in theirs, each with the model it
    /// asks for, the harness's default where it names none; and a kind in use
    /// says what its agent lists, or why it lists none.
    #[test]
    fn the_crew_is_every_member_that_runs_a_kind_and_a_kind_says_what_its_agent_lists() {
        let mut claude = kind("claude", "Claude Code", "Anthropic", true);
        claude.groups = vec![
            used("builders", "opus", "claude"),
            used("keepers", "", "claude"),
        ];
        claude.crew = vec![used("yardmaster", "sonnet", "claude")];
        claude.models = vec!["fable".into(), "opus".into(), "sonnet".into()];
        let mut codex = kind("codex", "Codex", "OpenAI", true);
        codex.groups = vec![used("workers", "", "")];
        let mut opencode = kind("opencode", "opencode", "", true);
        opencode.groups = vec![used("sonnet-reviewers", "anthropic/sonnet", "claude")];
        opencode.crew = vec![used("signalman", "", "")];
        let providers = Providers {
            kinds: vec![
                claude.clone(),
                codex,
                kind("grok", "Grok", "xAI", false),
                opencode,
            ],
            providers: vec![maker("claude", "Anthropic")],
        };
        let listed = crew(&providers);
        let members: Vec<(&str, &str, &str)> = listed
            .iter()
            .map(|member| (member.kind.kind.as_str(), member.name, member.model_words()))
            .collect();
        // The groups are `Groups`' to say: only the crew stand here.
        assert_eq!(
            members,
            [
                ("claude", "yardmaster", "sonnet"),
                ("opencode", "signalman", "harness default"),
            ]
        );
        // A yard that runs nothing has none.
        assert!(crew(&Providers::default()).is_empty());

        // The models stand beside the label as they are typed, with no
        // word before them.
        let listed = "Claude Code: fable \u{b7} opus \u{b7} sonnet".to_string();
        assert_eq!(models_tip(&claude), (listed.clone(), None));
        claude.models_earlier = "list timed out".into();
        assert_eq!(
            models_tip(&claude),
            (
                listed,
                Some("models from an earlier read: list timed out".into())
            )
        );
        claude.models_earlier.clear();
        // The agent could not list them: the yard's words, whole, as words.
        claude.models.clear();
        claude.models_unknown = "claude: not signed in".into();
        assert_eq!(
            models_tip(&claude),
            (
                "Claude Code: not listed (claude: not signed in)".to_string(),
                None
            )
        );
        // Listed, and none: said as that.
        claude.models_unknown.clear();
        assert_eq!(
            models_tip(&claude),
            ("Claude Code: none listed".to_string(), None)
        );
        // A yard that sent no label is named by the kind.
        assert_eq!(label(&kind("codex", "", "OpenAI", true)), "codex");
    }

    /// 12:00 UTC on 8 October 2026, which the tests of the words hold times
    /// against.
    fn noon() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 10, 8, 12, 0, 0).unwrap()
    }

    fn window(label: &str, percent: Option<f64>, resets: &str) -> LimitWindow {
        LimitWindow {
            label: label.into(),
            used_percent: percent,
            resets_at: resets.into(),
            ..Default::default()
        }
    }

    fn row(provider: &str, login: &str) -> ProviderLimits {
        ProviderLimits {
            provider: provider.into(),
            login: login.into(),
            ..Default::default()
        }
    }

    fn mapped(kind: &str, provider: &str, unknown: &str) -> LimitsKind {
        LimitsKind {
            kind: kind.into(),
            provider: provider.into(),
            unknown: unknown.into(),
            ..Default::default()
        }
    }

    /// A block shows the rows of the yard's status for its provider, each
    /// once, above its kinds: a block of a provider word the rows that name
    /// the word, and a block of a maker or of a harness alone the rows of the
    /// words its kinds map to through the status's own table of kinds. Two
    /// kinds that burn or map to one word show its row once, a provider the
    /// status has no row for shows none, and a kind no source reads says so.
    #[test]
    fn a_block_shows_the_rows_of_its_provider_once_by_its_word_or_through_its_kinds() {
        let mut claude = kind("claude", "Claude Code", "Anthropic", true);
        claude.groups = vec![used("builders", "", "claude")];
        // Burns two words: it stands in the block of each.
        let mut opencode = kind("opencode", "opencode", "", true);
        opencode.groups = vec![used("a", "", "claude"), used("b", "", "moonshot")];
        // Two kinds of one maker that no use names a word for: one block, the
        // words of the status's table, both to `claude`.
        let providers = Providers {
            kinds: vec![
                claude,
                opencode,
                kind("claude-b", "Claude B", "Anthropic", true),
                kind("claude-c", "Claude C", "Anthropic", true),
                kind("kimi", "Kimi", "Moonshot", true),
                kind("pi", "pi", "", true),
            ],
            providers: vec![maker("claude", "Anthropic"), maker("moonshot", "Moonshot")],
        };
        let status = ProviderStatus {
            limits: vec![
                row("claude", "ambient"),
                row("claude", "env:3f9a"),
                row("moonshot", "ambient"),
            ],
            kinds: vec![
                mapped("claude", "claude", ""),
                mapped("claude-b", "claude", ""),
                mapped("claude-c", "claude", ""),
                mapped("kimi", "moonshot", ""),
                mapped("opencode", "", "no source of this yard says its limits"),
                mapped("pi", "", "no source of this yard says its limits"),
            ],
            ..Default::default()
        };
        let shown: Vec<(&str, Vec<(&str, &str)>)> = blocks(&providers)
            .iter()
            .map(|block| {
                (
                    block.head(),
                    block_limits(block, &status)
                        .iter()
                        .map(|row| (row.provider.as_str(), row.login.as_str()))
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                // By the word: both logins of it, each once, though two
                // kinds burn it.
                (
                    "Anthropic",
                    vec![("claude", "ambient"), ("claude", "env:3f9a")]
                ),
                ("Moonshot", vec![("moonshot", "ambient")]),
                // By the kinds: claude-b and claude-c map to one word.
                (
                    "Anthropic",
                    vec![("claude", "ambient"), ("claude", "env:3f9a")]
                ),
                ("Moonshot", vec![("moonshot", "ambient")]),
                // A harness no source reads has no row, and says so.
                ("pi", vec![]),
            ]
        );
        let all = blocks(&providers);
        // A status that has no row for the word shows none.
        let rowless = ProviderStatus {
            kinds: status.kinds.clone(),
            ..Default::default()
        };
        assert!(
            all.iter()
                .all(|block| block_limits(block, &rowless).is_empty())
        );

        // A kind says what no source reads: the kinds' own table says so,
        // and a kind it has no row for says nothing.
        let [_, opencode, _, _, _, pi] = &providers.kinds[..] else {
            panic!("six kinds");
        };
        assert!(unread_by_sources(&status, opencode));
        assert!(unread_by_sources(&status, pi));
        assert!(!unread_by_sources(&status, &providers.kinds[0]));
        assert!(!unread_by_sources(&ProviderStatus::default(), pi));
        assert_eq!(
            no_usage_line(&kind("codex", "Codex", "OpenAI", true)),
            "No source of this yard reads Codex's limits"
        );
        // A yard that sent no label is named by the kind.
        assert_eq!(
            no_usage_line(&kind("agy", "", "", true)),
            "No source of this yard reads agy's limits"
        );
    }

    /// The words under the pointer on a band's name hold its plan whole,
    /// which the line under the name may cut, before the cause or when the
    /// yard last told of it.
    #[test]
    fn a_band_s_name_says_its_plan_whole_under_the_pointer() {
        let plan = Some("max/default_claude_max_20x");
        assert_eq!(
            [
                name_tip("Anthropic", plan, None, ""),
                name_tip("Anthropic", plan, None, "as of 4m ago"),
                name_tip(
                    "Anthropic",
                    plan,
                    Some("Claude Code is signed out"),
                    "as of 4m ago"
                ),
                name_tip("Anthropic", None, None, "as of 4m ago"),
                name_tip("Anthropic", None, Some("Claude Code is signed out"), ""),
                name_tip("Anthropic", None, None, ""),
            ],
            [
                "Anthropic \u{b7} plan max/default_claude_max_20x",
                "Anthropic \u{b7} plan max/default_claude_max_20x, as of 4m ago",
                "Anthropic \u{b7} plan max/default_claude_max_20x: Claude Code is signed out",
                "Anthropic, as of 4m ago",
                "Anthropic: Claude Code is signed out",
                "Anthropic",
            ]
        );
    }

    /// A window says its label, the one model it counts for where it counts
    /// for one and the label does not name it already, how far it is used
    /// (the provider's percent, or what it has used of its limit, which
    /// fills its bar) and when it resets, in today's time of day or after its
    /// day as Decide heads a day; used up and the reset ahead, it says so and
    /// until when, with its bar full. What the provider leaves out is left
    /// out, and a window never says 100 until it is used up.
    #[test]
    fn a_window_says_how_far_it_is_used_and_when_it_resets_or_that_it_is_used_up_until_then() {
        let now = noon();
        let (today, tomorrow, earlier, later) = (
            "2026-10-08T14:30:00Z",
            "2026-10-09T09:30:00Z",
            "2026-10-08T09:30:00Z",
            "2026-12-04T01:27:00Z",
        );
        let counted = |used: f64, limit: f64| LimitWindow {
            used: Some(used),
            limit: Some(limit),
            ..window("weekly", None, tomorrow)
        };
        let rows = |windows: Vec<LimitWindow>| -> Vec<(String, String, String)> {
            windows
                .iter()
                .map(|window| {
                    let row = window_row(window, &now);
                    (row.label.clone(), row.amount(), row.reset)
                })
                .collect()
        };
        let row = |label: &str, amount: &str, reset: &str| {
            (label.to_string(), amount.to_string(), reset.to_string())
        };
        assert_eq!(
            rows(vec![
                window("5h", Some(46.), today),
                // The one model it counts for, after the label; a count
                // is its share of the limit.
                LimitWindow {
                    model: "Fable".into(),
                    ..counted(38., 100.)
                },
                // A label that names the model already names it once, by
                // a word of its own, case aside; one that only begins with
                // it is another word.
                LimitWindow {
                    label: "Weekly Fable".into(),
                    model: "Fable".into(),
                    ..counted(38., 100.)
                },
                LimitWindow {
                    label: "weekly fable ".into(),
                    model: " Fable".into(),
                    ..counted(38., 100.)
                },
                LimitWindow {
                    label: "Weekly Fablex".into(),
                    model: "Fable".into(),
                    ..counted(38., 100.)
                },
                counted(38., 50.),
                // A day further off, by its day and month, never `12-04`.
                window("weekly", Some(61.), later),
                // Used up while its reset is ahead.
                window("5h", Some(100.), today),
                LimitWindow {
                    model: "Fable".into(),
                    ..counted(100., 100.)
                },
                // Used up and its reset gone: the answer is stale, so it
                // says what it said, the day before by its word.
                window("5h", Some(100.), earlier),
                window("5h", Some(120.), "2026-10-07T09:30:00Z"),
                // Whole percents, and none says 100 that is not.
                window("5h", Some(46.4), today),
                window("5h", Some(46.5), today),
                window("5h", Some(99.6), today),
                // What the provider leaves out.
                window("5h", None, today),
                window("5h", Some(12.), ""),
                window("daily", None, ""),
            ]),
            [
                row("5h", "46%", "14:30"),
                row("weekly Fable", "38%", "9 Oct 09:30"),
                row("Weekly Fable", "38%", "9 Oct 09:30"),
                row("weekly fable", "38%", "9 Oct 09:30"),
                row("Weekly Fablex Fable", "38%", "9 Oct 09:30"),
                row("weekly", "76%", "9 Oct 09:30"),
                row("weekly", "61%", "4 Dec 01:27"),
                row("5h", "used up", "until 14:30"),
                row("weekly Fable", "used up", "until 9 Oct 09:30"),
                row("5h", "100%", "09:30"),
                row("5h", "120%", "Yesterday 09:30"),
                row("5h", "46%", "14:30"),
                row("5h", "47%", "14:30"),
                row("5h", "99%", "14:30"),
                row("5h", "", "14:30"),
                row("5h", "12%", ""),
                row("daily", "", ""),
            ]
        );
        // The bar: the percent's share, full past 100 or used up, and none
        // to fill where there is no percent.
        let filled = |window: LimitWindow| window_row(&window, &now).filled();
        assert_eq!(filled(window("5h", Some(46.), today)), 0.46);
        assert_eq!(filled(window("5h", Some(100.), today)), 1.);
        assert_eq!(filled(window("5h", Some(120.), earlier)), 1.);
        assert_eq!(filled(window("5h", None, today)), 0.);
        assert!(window_row(&window("5h", Some(100.), today), &now).used_up);
        assert!(!window_row(&window("5h", Some(100.), earlier), &now).used_up);
        // The day is the reader's, in the zone of `now`: late in the evening
        // of UTC is the next morning east of it.
        let east = chrono::FixedOffset::east_opt(5 * 3600 + 1800).unwrap();
        let late = east.with_ymd_and_hms(2026, 10, 9, 8, 0, 0).unwrap();
        assert_eq!(
            window_row(&window("5h", Some(46.), "2026-10-09T09:30:00Z"), &late).reset,
            "15:00"
        );

        // The target's tick: the share that has passed, whole, never past
        // the bar's end, and none where the provider says none. A window
        // used further than its target stands in the ink; one used up says
        // more than that, and one with no target or no percent is never
        // past it.
        let targeted = |percent: f64, target: f64| LimitWindow {
            target_percent: Some(target),
            ..window("weekly", Some(percent), tomorrow)
        };
        let shown = window_row(&targeted(61., 57.4), &now);
        assert_eq!((shown.target, shown.over()), (Some(57), true));
        let shown = window_row(&targeted(38., 57.), &now);
        assert_eq!((shown.target, shown.over()), (Some(57), false));
        assert!(!window_row(&targeted(57., 57.), &now).over());
        assert_eq!(window_row(&targeted(12., 140.), &now).target, Some(100));
        let used_up = LimitWindow {
            target_percent: Some(40.),
            ..window("5h", Some(100.), today)
        };
        assert!(!window_row(&used_up, &now).over());
        let shown = window_row(&window("5h", Some(46.), today), &now);
        assert_eq!((shown.target, shown.over()), (None, false));
        let shown = window_row(&targeted(0., 50.), &now);
        assert!(!shown.over());
        let unsaid = LimitWindow {
            target_percent: Some(50.),
            ..window("5h", None, today)
        };
        assert!(!window_row(&unsaid, &now).over());

        // The reset has no room on the band's line: it is under the pointer,
        // with the whole label.
        let tip = |window: LimitWindow| window_tip(&window_row(&window, &now));
        assert_eq!(tip(window("5h", Some(46.), today)), "5h: resets 14:30");
        assert_eq!(
            tip(window("5h", Some(100.), today)),
            "5h: used up until 14:30"
        );
        assert_eq!(
            tip(window("monthly premium", Some(3.), "")),
            "monthly premium"
        );

        // How old the numbers are: as of an ask, or since the daemon's answer
        // changed, and nothing for a time it cannot read or no number at all.
        let mut told = self::row("claude", "ambient");
        told.windows = vec![window("5h", Some(34.), "")];
        for (at, asked, words) in [
            ("2026-10-08T11:55:00Z", true, "as of 5m ago"),
            ("2026-10-08T11:59:40Z", true, "as of now"),
            ("2026-10-08T07:00:00Z", false, "changed 5h ago"),
            ("2026-10-05T12:00:00Z", false, "changed 3d ago"),
            ("", true, ""),
            ("long ago", false, ""),
        ] {
            (told.at, told.asked) = (at.into(), asked);
            assert_eq!(age_line(&told, &now), words, "{at}");
        }
        told.at = "2026-10-08T11:55:00Z".into();
        told.windows.clear();
        assert_eq!(age_line(&told, &now), "");
    }

    /// Each cause says its own words under the name of its row: a sign-in
    /// lost by the kind's label, how long ago and whose session it was, a
    /// window used up by its label and until when, and a kind that lists no
    /// models by its label.
    #[test]
    fn each_cause_of_needing_the_person_says_its_own_words() {
        let now = noon();
        let providers = Providers {
            kinds: vec![kind("codex", "Codex", "OpenAI", true)],
            providers: vec![maker("claude", "Anthropic")],
        };
        let words = |need: Need| need_words(&need, &providers, &now);
        let signed_out = |kind: &'static str, who: &str| Need::SignedOut {
            kind,
            at: "2026-10-08T09:55:00Z",
            who: who.into(),
        };
        assert_eq!(
            words(signed_out("codex", "group reviewers")),
            "Codex sign-in lost 2h ago \u{b7} group reviewers"
        );
        assert_eq!(
            words(signed_out("codex", "crew yardmaster")),
            "Codex sign-in lost 2h ago \u{b7} crew yardmaster"
        );
        // A kind the read of the providers has not (or not yet) stands by
        // its word, and a session the yard names neither for says no more.
        assert_eq!(words(signed_out("kimi", "")), "kimi sign-in lost 2h ago");
        assert_eq!(
            words(Need::SignedOut {
                kind: "codex",
                at: "",
                who: String::new()
            }),
            "Codex sign-in lost"
        );
        let used_up =
            |provider: &'static str, window: &'static str, model: &'static str| Need::UsedUp {
                provider,
                window,
                model,
                resets_at: "2026-10-09T09:30:00Z",
            };
        // The row names the provider: the window says its label alone.
        assert_eq!(
            words(used_up("claude", "5h", "")),
            "5h used up until 9 Oct 09:30"
        );
        assert_eq!(
            words(used_up("claude", "weekly", "Fable")),
            "weekly Fable used up until 9 Oct 09:30"
        );
        let today = Need::UsedUp {
            provider: "codex",
            window: "5h",
            model: "",
            resets_at: "2026-10-08T14:21:00Z",
        };
        assert_eq!(words(today), "5h used up until 14:21");
        let mut silent = kind("opencode", "opencode", "", true);
        silent.models_unknown = "list timed out".into();
        assert_eq!(
            words(Need::ModelsUnknown(&silent)),
            "opencode lists no models: list timed out"
        );

        // The rows are keyed by what they are about: the old rows by their
        // kind, as before.
        assert_eq!(need_key(&Need::ModelsUnknown(&silent)), "opencode");
        assert_eq!(need_key(&signed_out("codex", "")), "signed out codex");
        assert_eq!(need_key(&used_up("claude", "5h", "")), "used up claude 5h");
        assert_eq!(
            need_key(&used_up("claude", "weekly", "Fable")),
            "used up claude weekly Fable"
        );

        // A row of its own is headed by the kind's label, its word where the
        // read has no such kind, or the provider by its maker.
        assert_eq!(need_head(&signed_out("codex", ""), &providers), "Codex");
        assert_eq!(need_head(&signed_out("kimi", ""), &providers), "kimi");
        assert_eq!(
            need_head(&used_up("claude", "5h", ""), &providers),
            "Anthropic"
        );
        assert_eq!(
            need_head(&used_up("moonshot", "5h", ""), &providers),
            "moonshot"
        );
        assert_eq!(
            need_head(&Need::ModelsUnknown(&silent), &providers),
            "opencode"
        );
    }

    /// What needs the person stands in the row of each provider it is
    /// about: a lost sign-in and a kind that lists no models in every block
    /// the kind stands in, a used-up window in each block that shows its
    /// provider's rows (by its word, or through the status's table of kinds
    /// for a block of a maker); what no block shows (a kind not in use or
    /// not read, a provider no use burns) stands alone. A row's cause line
    /// joins its causes' words, and a chip takes the accent for a cause about
    /// its kind alone.
    #[test]
    fn each_need_stands_in_the_rows_of_the_providers_it_is_about_and_the_rest_alone() {
        let now = noon();
        let mut claude = kind("claude", "Claude Code", "Anthropic", true);
        claude.groups = vec![used("builders", "", "claude")];
        claude.crew = vec![used("shaper", "", "claude")];
        let mut codex = kind("codex", "Codex", "OpenAI", true);
        codex.groups = vec![used("workers", "", "codex")];
        // Burns both: its causes stand in both rows.
        let mut opencode = kind("opencode", "opencode", "", true);
        opencode.groups = vec![used("a", "", "claude"), used("b", "", "codex")];
        opencode.models_unknown = "no lister".into();
        // A kind of a maker that no use names a word for: a block of the
        // maker, whose rows come through the status's table.
        let gemini = kind("gemini", "Gemini", "Google", true);
        let providers = Providers {
            kinds: vec![
                claude,
                codex,
                opencode.clone(),
                gemini,
                kind("grok", "Grok", "xAI", false),
            ],
            providers: vec![maker("claude", "Anthropic"), maker("codex", "OpenAI")],
        };
        let status = ProviderStatus {
            kinds: vec![mapped("gemini", "google", "")],
            ..Default::default()
        };
        let signed_out = |kind: &'static str| Need::SignedOut {
            kind,
            at: "2026-10-08T10:00:00Z",
            who: "crew shaper".into(),
        };
        let used_up = |provider: &'static str| Need::UsedUp {
            provider,
            window: "5h",
            model: "",
            resets_at: "2026-10-08T14:21:00Z",
        };
        let silent = &providers.kinds[2];
        let needing = vec![
            signed_out("claude"),
            // Not in use, and not read at all: rows of their own.
            signed_out("grok"),
            signed_out("kimi"),
            used_up("codex"),
            used_up("google"),
            // Burned by no use: a row of its own.
            used_up("moonshot"),
            Need::ModelsUnknown(silent),
        ];
        let blocks = blocks(&providers);
        let heads: Vec<&str> = blocks.iter().map(Block::head).collect();
        assert_eq!(heads, ["Anthropic", "OpenAI", "Google"]);
        let (by_block, alone) = needs_by_block(&blocks, &needing, &providers, Some(&status));
        assert_eq!(
            by_block,
            [
                vec![&needing[0], &needing[6]],
                vec![&needing[3], &needing[6]],
                vec![&needing[4]],
            ]
        );
        assert_eq!(alone, [&needing[1], &needing[2], &needing[5]]);
        // Before the status is read a block of a maker shows no rows, so
        // its used-up window stands alone.
        let (by_block, alone) = needs_by_block(&blocks, &needing, &providers, None);
        assert!(by_block[2].is_empty());
        assert_eq!(alone, [&needing[1], &needing[2], &needing[4], &needing[5]]);
        // Before the providers are read nothing has a block.
        let (by_block, alone) = needs_by_block(&[], &needing, &Providers::default(), None);
        assert!(by_block.is_empty());
        assert_eq!(alone.len(), needing.len());

        // The cause line: each cause's words, by a middle dot; none, none.
        assert_eq!(
            cause_line(&[&needing[0]], &providers, &now),
            "Claude Code sign-in lost 2h ago \u{b7} crew shaper"
        );
        assert_eq!(
            cause_line(&[&needing[3], &needing[6]], &providers, &now),
            "5h used up until 14:21 \u{b7} opencode lists no models: no lister"
        );
        assert_eq!(band_lamp(&[&needing[6]], false, false), Lamp::Needs);
        assert_eq!(
            (lamp_word(Lamp::Needs), lamp_word(Lamp::Next)),
            ("you", "turn")
        );
        assert_eq!(band_lamp(&[&needing[6]], true, false), Lamp::Failed);
        assert_eq!(
            band_lamp(&[&needing[0], &needing[6]], false, false),
            Lamp::Failed
        );
        assert_eq!(cause_line(&[], &providers, &now), "");
    }

    /// A band's words count the groups of its kinds that burn its
    /// provider: by its word for a block of a word, and those that name none
    /// for a block of a maker or of a harness alone; crew alone are crew,
    /// none is nothing, and the paused among them are counted where some
    /// and not all are.
    #[test]
    fn a_band_counts_the_groups_that_burn_its_provider_and_the_paused_among_them() {
        let mut claude = kind("claude", "Claude Code", "Anthropic", true);
        claude.groups = (0..6)
            .map(|n| used(&format!("g{n}"), "", "claude"))
            .collect();
        claude.crew = (0..3)
            .map(|n| used(&format!("c{n}"), "", "claude"))
            .collect();
        let mut codex = kind("codex", "Codex", "OpenAI", true);
        codex.groups = vec![used("workers", "", "codex")];
        codex.crew = vec![used("lampman", "", "codex")];
        let mut opencode = kind("opencode", "opencode", "", true);
        opencode.groups = vec![
            used("a", "", "claude"),
            used("b", "", "codex"),
            used("c", "", "codex"),
            used("d", "", ""),
        ];
        let mut lone = kind("pi", "pi", "", true);
        lone.crew = vec![used("e", "", "")];
        let unused = kind("agy", "Antigravity", "Google", true);
        let providers = Providers {
            kinds: vec![claude, codex, opencode, lone, unused],
            providers: vec![maker("claude", "Anthropic"), maker("codex", "OpenAI")],
        };
        let shown = |paused: &[&str]| -> Vec<(String, String)> {
            blocks(&providers)
                .iter()
                .map(|block| (block.head().to_string(), band_uses(block, paused)))
                .collect()
        };
        let words = |list: &[(&str, &str)]| {
            list.iter()
                .map(|(head, words)| (head.to_string(), words.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shown(&[]),
            words(&[
                ("Anthropic", "7 groups"),
                ("OpenAI", "3 groups"),
                ("opencode", "1 group"),
                ("pi", "1 crew"),
                ("Google", ""),
            ])
        );
        // Some paused: counted; all paused: the lamp says it, not the words.
        assert_eq!(shown(&["g0", "a"])[0].1, "7 groups \u{b7} 2 paused");
        assert_eq!(shown(&["workers", "b", "c"])[1].1, "3 groups");

        assert_eq!(counted(1, "group", "groups"), "1 group");
        assert_eq!(counted(9, "group", "groups"), "9 groups");
    }

    /// A row's line under the name is when the yard last told of the
    /// provider, and nothing where it has no answer: the kinds no source
    /// reads say so in the usage column alone.
    #[test]
    fn a_row_says_when_it_was_told_and_nothing_under_its_name_where_no_source_reads_it() {
        let now = noon();
        let agy = kind("agy", "Antigravity", "Google", true);
        let unread = Ledger {
            head: "Google",
            block: None,
            needs: Vec::new(),
            limits: Vec::new(),
            unread: vec![&agy],
            extras: Vec::new(),
        };
        assert_eq!(unread.told(&now), "");
        let mut told = row("claude", "ambient");
        told.at = "2026-10-08T11:55:00Z".into();
        told.windows = vec![window("5h", Some(34.), "")];
        let read = Ledger {
            head: "Anthropic",
            block: None,
            needs: Vec::new(),
            limits: vec![&told],
            unread: Vec::new(),
            extras: Vec::new(),
        };
        assert_eq!(read.told(&now), "changed 5m ago");
    }

    /// A row says how old its numbers are once they are: asked for longer ago
    /// than they are asked for again, or kept since a newer read failed, with
    /// why. What the daemon told is not old for its time.
    #[test]
    fn numbers_say_how_old_they_are_once_they_are_not_fresh() {
        let now = noon();
        let mut told = row("claude", "ambient");
        told.windows = vec![window("5h", Some(53.), "")];
        for (at, asked, failed_at, unknown, whole, line) in [
            ("11:50", true, "", "", None, None),
            ("09:00", true, "", "", None, Some("As of 3h ago")),
            ("09:00", false, "", "", None, None),
            (
                "09:00",
                true,
                "11:59",
                "limits command x: exit status 1; its stderr ended: timed out",
                None,
                Some("Kept, as of 3h ago, newer read failed: timed out"),
            ),
            (
                "09:00",
                false,
                "11:59",
                "timed out",
                None,
                Some("Kept, changed 3h ago, newer read failed: timed out"),
            ),
            (
                "11:50",
                true,
                "11:59",
                "",
                Some("the yard is busy"),
                Some("Kept, as of 10m ago, newer read failed: the yard is busy"),
            ),
        ] {
            let time = |clock: &str| match clock.is_empty() {
                true => String::new(),
                false => format!("2026-10-08T{clock}:00Z"),
            };
            (told.at, told.asked, told.failed_at) = (time(at), asked, time(failed_at));
            told.unknown = unknown.into();
            assert_eq!(old_line(&told, whole, &now).as_deref(), line, "{at}");
            assert_eq!(is_old(&told, &now), line.is_some(), "{at}");
        }
    }

    /// The logins of one provider are told apart: by the groups they are known
    /// to be of, and two that are known by a digest alone by its first letters.
    #[test]
    fn two_logins_of_a_provider_never_have_one_name() {
        let ambient = row("claude", "ambient");
        let (one, two) = (row("claude", "env:9b1e4f0c"), row("claude", "env:4f1c77aa"));
        let mut named = row("claude", "env:reviewers");
        named.groups = vec!["reviewers".into(), "testers".into()];
        let all = [&ambient, &one, &two, &named];
        assert_eq!(
            all.map(|limits| login_named(limits, &all)),
            [
                "the yard's login",
                "a group's own login 9b1e",
                "a group's own login 4f1c",
                "a group's own login (reviewers, testers)",
            ]
        );
        assert_eq!(login_named(&one, &[&ambient, &one]), "a group's own login");
    }

    /// A login is named in words: the machine's own, a group's own key
    /// (whatever its hash), and a word the yard has no other name for as it
    /// came. No hash is shown.
    #[test]
    fn a_login_is_named_in_words_and_never_by_its_hash() {
        assert_eq!(login_words(AMBIENT), "the yard's login");
        assert_eq!(
            login_words("env:9b1e4f0c2a7d83e5f61b04c9d2e7a3f58c0b19d46e2f7a83c5d0e19b4f6a2c71"),
            "a group's own login"
        );
        assert_eq!(login_words("env:"), "a group's own login");
        assert_eq!(login_words("work"), "work");
        assert_eq!(login_words(""), "");
    }

    /// A row whose answers tell of no window says no limits are known; one
    /// with a window, or a failed read (which says "usage not read"), or no
    /// answer at all (which says what no source reads) does not. A window
    /// that would draw nothing counts as none.
    #[test]
    fn a_row_whose_answers_carry_no_window_says_no_limits_are_known() {
        let now = noon();
        let kimi = row("kimi", "ambient");
        assert!(no_limits_known(&[&kimi], &now));
        let mut blank = row("kimi", "ambient");
        blank.windows = vec![window("", None, "")];
        assert!(no_limits_known(&[&blank, &kimi], &now));
        let mut windowed = row("claude", "ambient");
        windowed.windows = vec![window("5h", Some(34.), "")];
        assert!(!no_limits_known(&[&windowed], &now));
        assert!(!no_limits_known(&[&kimi, &windowed], &now));
        let mut failed = row("codex", "ambient");
        failed.unknown = "exit status 1".into();
        assert!(!no_limits_known(&[&failed], &now));
        assert!(!no_limits_known(&[], &now));
    }

    /// A window's cell holds its bar, the gap after it (8 pixels, gpui's
    /// `gap_2`) and `used up` in the code face at a Mac's 0.6 em a glyph,
    /// and the windows' cell holds three of them and the gaps between them.
    /// The test platform's text does not show the overflow; a Mac shot does
    /// (footplate-4ffe).
    #[test]
    fn a_window_cell_holds_used_up_after_its_bar() {
        let words = "used up".chars().count() as f32 * 0.6 * TYPE_CODE * 16.;
        assert!(
            WINDOW_CELL * 16. >= BAR_WIDE + 8. + words,
            "{} < {}",
            WINDOW_CELL * 16.,
            BAR_WIDE + 8. + words
        );
        assert_eq!(WINDOWS_CELL, 3. * WINDOW_CELL + 2. * 0.5);
    }

    /// The bar under the page names the keys that act on the row walked to
    /// and no other, and Refresh Limits, which is the page's.
    #[test]
    fn the_bar_names_what_acts_on_the_row_walked_to() {
        let keys = |acts: &[BandActs], walked: Option<&str>| {
            let words: Vec<_> = provider_bar_keys(acts, walked, true)
                .into_iter()
                .map(|key| key.what)
                .collect();
            words
        };
        let mut codex = BandActs {
            key: "block word codex".into(),
            groups: vec!["codex-workers".into()],
            switch: Some(("codex".into(), true)),
            turns: Vec::new(),
            sign_ins: Vec::new(),
            removes: vec![("codex".into(), "Codex".into())],
        };
        assert!(keys(&[], None).is_empty());
        assert_eq!(keys(&[codex.clone()], None), ["switch", "refresh limits"]);
        assert_eq!(
            keys(&[codex.clone()], Some("another")),
            ["switch", "refresh limits"]
        );
        assert_eq!(
            keys(&[codex.clone()], Some("block word codex")),
            [
                "switch",
                "turn off",
                "menu",
                "groups",
                "remove sign-in",
                "refresh limits"
            ]
        );
        codex.switch = Some(("codex".into(), false));
        codex.removes.clear();
        assert_eq!(
            keys(&[codex.clone()], Some("block word codex")),
            ["switch", "turn on", "menu", "groups", "refresh limits"]
        );
    }

    /// A kind that is not in use says how far it is in one sentence, and its
    /// button says the step, with the kind named where a row has several.
    #[test]
    fn a_kind_not_in_use_says_how_far_it_is_and_its_step() {
        let none: [Need; 0] = [];
        let words = |kind: &ProviderKind| offer_words(&row_state(kind, &none, None, &[]));
        assert_eq!(words(&bringable(false, true, "")), NOT_INSTALLED);
        assert_eq!(
            words(&bringable(true, true, "")),
            "Installed, not signed in"
        );
        assert_eq!(
            words(&bringable(true, true, "ChatGPT")),
            "Signed in, no stage uses it yet"
        );
        // Its sign-in was lost: the row says no other than its cause.
        let codex = bringable(true, true, "ChatGPT");
        let lost = [Need::SignedOut {
            kind: &codex.kind,
            at: "",
            who: String::new(),
        }];
        assert_eq!(
            offer_words(&row_state(&codex, &lost, None, &[])),
            "Installed, not signed in"
        );
        assert_eq!(
            step_words(ProviderStep::Install, "Codex", true),
            "Install\u{2026}"
        );
        assert_eq!(
            step_words(ProviderStep::SignIn, "Codex", false),
            "Sign In\u{2026}"
        );
        assert_eq!(
            step_words(ProviderStep::SignInAgain, "Codex", false),
            "Sign In Again\u{2026}"
        );
        assert_eq!(
            step_words(ProviderStep::SignInAgain, "Codex", true),
            "Sign In to Codex Again\u{2026}"
        );
    }

    /// The columns stand while the pane holds them, the name taking what is
    /// over up to the width a table grows to, and a narrower pane or larger
    /// text stacks the row.
    #[test]
    fn a_row_is_on_one_line_where_the_pane_holds_its_columns() {
        let LedgerLayout::Line(name) = ledger_layout(996., 16.) else {
            panic!("996 holds a line");
        };
        assert!(name >= NAME_CELL);
        let LedgerLayout::Line(wide) = ledger_layout(1100., 16.) else {
            panic!("1100 holds a line");
        };
        assert!(wide > name);
        assert_eq!(ledger_layout(2000., 16.), ledger_layout(3000., 16.));
        assert_eq!(ledger_layout(916., 16.), LedgerLayout::Stacked);
        assert_eq!(ledger_layout(996., 20.), LedgerLayout::Stacked);
    }
}
