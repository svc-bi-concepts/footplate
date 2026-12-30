//! What the pages of Config draw their providers with, and the Providers page
//! of a yard that tells no accounts.
//!
//! **The bands by provider can go** once no yard followed runs yardr 0.28 or
//! older: the first release after it tells its `accounts`, and is drawn by
//! account ([`super::accounts`]). What goes with them is what only
//! [`providers_available`] and [`band_acts`] use: `Key`, `Block` and
//! [`blocks`], `block_limits`, `needs_by_block`, `Ledger`, `Extra`, `Offer`,
//! the cells of a band and "Not in use", with
//! [`Model::providers_needing`]'s other two causes.
//!
//! That page is the open yard's harness kinds as the yard's `Providers` call
//! answers them, and what its store says of its providers as `ProviderStatus`
//! does, with a row's steps asked of the yard: one band for each provider
//! that a group or crew member burns, on one line (its name and plan, its
//! usage windows, the kinds that reach it, its groups, its "…" and its
//! switch); then the kinds not in use as dashed bands of their own, and one
//! line for the kinds the yard cannot bring in. The rail's item, the list
//! column and the other pages are [`super::agents`]'s. The rows are plain
//! functions of the reads, tested with no screen; the model decides what
//! needs the person and when the yard is asked.

use std::fmt::Display;

use chrono::{DateTime, TimeZone, Utc};
use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, Rgba, SharedString, Stateful, div, prelude::*,
    px, relative, rems,
};
use gpui_kit::component::{
    Disableable as _, Sizable as _, button::Button, menu::PopupMenu, spinner::Spinner, tag::Tag,
    tooltip::Tooltip,
};

use super::Footplate;
use super::accounts::account_acts;
use super::agents::{
    BAND_GAP, MenuEntry, MenuMore, PanelSpots, Tone, band_shell, confirm_popover, dots_control,
    failed_edge, kit_hang, menu_frame, switch_control, why_panel,
};
use super::metrics::{LAMP_LINE_OFFSET, ROW_LAMP};
use super::ui::{kit_link, text_measured};
use super::yard::YardEntry;
use crate::api::{
    Account, LimitWindow, ProviderKind, ProviderLimits, ProviderStatus, ProviderUse, Providers,
};
use crate::model::{self, Model, ModelsSaid, Need, ProviderStep, StepCard};
use crate::select;
use crate::theme::{Palette, TYPE_CODE, TYPE_LABEL, TYPE_META, mix};

/// What a group's or a crew member's model says where it names none: the
/// harness's own default applies.
pub(crate) const DEFAULT_MODEL: &str = "harness default";

/// What stands for the provider of an account where nothing says who is paid.
pub(crate) const NO_PROVIDER: &str = "Provider not known";

/// The one quiet line while the yard is asked, over what was read or alone.
pub(crate) const ASKING: &str = "asking the yard";

/// What a provider's block says where the source could not read its usage:
/// the source's own words stand behind the pointer.
pub(crate) const USAGE_NOT_READ: &str = "usage not read";

/// What a provider's usage says where the yard has its answers and none
/// tells of a window: the source read it, and the provider knows of no limit.
const NO_LIMITS: &str = "no limits known";

/// What a row signed in and on that no stage uses says.
const UNSTAGED: &str = "no stage uses it yet";

/// What stands for a step whose card is open: a press opens it.
const IN_DECIDE: &str = "in Decide \u{2192}";

/// What a row's harness says where it is not on the yard's machine and the
/// yard has the file to install it from.
const INSTALLS_HERE: &str = "the yard can install it on this machine";

/// The divider over the rows of the kinds the yard can bring in.
const NOT_IN_USE: &str = "Not in use";

/// The height of a row's step button, in pixels: a ledger row's line and a
/// little, not a card's.
const STEP_BUTTON: f32 = 26.;

/// A provider band's name block, in rems: the lamp, the name with its plan,
/// and "as of" or the cause under them (the design's 200). Every band of the
/// page has it, so that the windows begin in one place down the page. A
/// pane with no room for it (`narrow`) lets it take what the line leaves.
pub(crate) const WHO_WIDTH: f32 = 12.5;

/// The gap between two lamps of a band under "Not in use", in pixels.
const WINDOW_GAP: f32 = 14.;

/// The least room of a band's right end, in rems: its groups' count, its ⋯
/// and its switch with their gaps (the frame's 1fr at 1200, about 150).
/// [`LEDGER_LEAST`](super::metrics::LEDGER_LEAST) adds it to the cells.
pub(crate) const END_LEAST: f32 = 150. / 16.;

/// The pane's head, in pixels: as high as the list column's head beside it.
pub(crate) const PANE_HEAD: f32 = 44.;

/// The gap between a row's lamp and its text, in pixels.
pub(crate) const LAMP_GAP: f32 = 9.;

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

/// An account in words, the same wherever one is named: who is paid, and what
/// the yard calls the sign-in (`Anthropic \u{b7} jo@example.com`).
pub(crate) fn account_words(account: &Account) -> String {
    let label = match account.label.is_empty() {
        true => NO_PROVIDER,
        false => &account.label,
    };
    format!("{label} \u{b7} {}", account.name)
}

/// The account a group's agents run on.
pub(crate) fn group_account<'a>(providers: &'a Providers, name: &str) -> Option<&'a Account> {
    (providers.accounts().iter()).find(|account| account.groups.iter().any(|on| on == name))
}

/// The accounts a crew member's sessions run on, its main session's first, as
/// the yard says it (`crew_main`). One from before it said is worked out: the
/// main session is on the operator's login, and a conversation with no login
/// of its own falls to the machine's, which is the operator's too, so another
/// of theirs comes before the machine's.
pub(crate) fn crew_accounts<'a>(
    providers: &'a Providers,
    name: &str,
    operator: &str,
) -> Vec<&'a Account> {
    let mut accounts: Vec<&Account> = (providers.accounts().iter())
        .filter(|account| account.crew.iter().any(|on| on == name))
        .collect();
    let main = |account: &Account| (account.crew_main.iter().flatten()).any(|on| on == name);
    accounts.sort_by_key(|account| {
        let guess = (account.user != operator, account.way == "program");
        (!main(account), guess)
    });
    accounts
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
        stands.push(match kind.maker.is_empty() {
            false => (Key::Maker(&kind.maker), &kind.maker),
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
        (true, true) => "subscription or key",
        (true, false) => "subscription",
        (false, true) => "key",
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
/// member that runs the kind does not hold either back: Turn off pauses the
/// groups and the crew goes on, which the band says ([`crew_goes_on`]), and
/// the yard refuses Remove sign-in in one line that says which member to
/// move, which the row shows.
pub(crate) fn menu_steps(kind: &ProviderKind, status: &ProviderStatus) -> Vec<ProviderStep> {
    let groups: Vec<String> = kind.groups.iter().map(|group| group.name.clone()).collect();
    menu_steps_for(kind, status, &groups)
}

/// The steps a band offers for the groups of `kind` that burn its provider.
/// Removing a sign-in still needs every group of the kind paused.
fn menu_steps_for(
    kind: &ProviderKind,
    status: &ProviderStatus,
    groups: &[String],
) -> Vec<ProviderStep> {
    let paused = |name: &str| {
        status
            .paused
            .iter()
            .any(|paused| paused.group == name && paused.kind == kind.kind)
    };
    let off = groups.iter().all(|group| paused(group));
    let kind_off = kind.groups.iter().all(|group| paused(&group.name));
    let mut steps = Vec::new();
    if !groups.is_empty() {
        steps.push(match off {
            true => ProviderStep::On,
            false => ProviderStep::Off,
        });
    }
    if kind_off && !kind.signed_in.is_empty() {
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
/// list, or one login of several has none, its own quiet line under it.
fn models_tip(kind: &ProviderKind, said: &ModelsSaid) -> (String, Option<String>) {
    let models = match (said.why.is_empty(), said.names.is_empty()) {
        _ if said.unread => "models not read yet".to_string(),
        (_, false) => said.names.join(" \u{b7} "),
        (false, true) => format!("not listed ({})", said.why),
        (true, true) => "none listed".to_string(),
    };
    let under = match (said.why.is_empty(), said.earlier.is_empty()) {
        (false, _) if !said.names.is_empty() => {
            Some(format!("not listed for every login: {}", said.why))
        }
        (_, false) => Some(format!("models from an earlier read: {}", said.earlier)),
        _ => None,
    };
    (format!("{}: {models}", label(kind)), under)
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
            Need::ModelsUnknown { kind, .. } => stands_in(providers, kind)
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
        Need::ModelsUnknown { kind, .. } => label(kind),
    }
}

/// How the usage column names a login the yard read a provider under: the
/// yard's `ambient` is the machine's own, an `env:` word a key a group was
/// given (the rest of the word is its hash, which says nothing to a person),
/// and any other word as it came.
pub(crate) fn login_words(login: &str) -> &str {
    match login {
        "ambient" => "this machine's login",
        login if login.starts_with("env:") => "a group's own login",
        login => login,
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
    format!("no source of this yard reads {}'s limits", label(kind))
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
pub(crate) fn ago<Tz: TimeZone>(at: &str, now: &DateTime<Tz>) -> String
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

/// The meta words at the right of a provider's head line: when the yard
/// last told of its windows. That is `at`, when the answer last changed, which for a provider
/// that stays quiet is long ago and is not when it was last read, so it says
/// "as of" and not "read".
pub(crate) fn as_of_line<Tz: TimeZone>(at: &str, now: &DateTime<Tz>) -> String
where
    Tz::Offset: Display,
{
    match ago(at, now).as_str() {
        "" => String::new(),
        told => format!("as of {told}"),
    }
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
        Need::ModelsUnknown { kind, why } => {
            format!("{} lists no models: {why}", label(kind))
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
        Need::ModelsUnknown { kind, .. } => kind.kind.clone(),
    }
}

/// A line of small words in the faint colour, as the quiet lines of the
/// pane and the words under a provider's name are.
pub(crate) fn meta_line(words: impl IntoElement, palette: Palette) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(words)
}

/// A quiet line, as the view says what it has no rows for: small and in the
/// faint colour, with no red.
pub(crate) fn quiet(selector: &'static str, words: String, palette: Palette) -> Div {
    meta_line(text_measured(selector, words), palette).debug_selector(move || selector.to_string())
}

/// A turning mark and what it waits for, in the type of where they stand.
pub(crate) fn turning(words: impl IntoElement) -> Div {
    turning_mark("turning mark", words)
}

fn turning_mark(mark: impl Into<String>, words: impl IntoElement) -> Div {
    let mark = mark.into();
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            // The kit's Spinner takes no selector of its own.
            div()
                .debug_selector(move || mark.clone())
                .flex_none()
                .child(Spinner::new().xsmall()),
        )
        .child(words)
}

/// A read under way: the turning mark and its words, small and in the faint
/// colour as a [`quiet`] line is. It stands only while the read is out, and
/// never beside what the read came to.
pub(crate) fn waiting(
    selector: impl Into<String>,
    words: impl Into<SharedString>,
    palette: Palette,
) -> Div {
    let selector = selector.into();
    let mark = format!("{selector} mark");
    turning_mark(mark, text_measured(&selector, words))
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .debug_selector(move || selector)
}

/// The edge of what is drawn in the accent's outline (the "need you" pill, a
/// chip of a kind that needs the person): the accent short of its full
/// strength over the raised ground, so that it is an edge and not a fill.
pub(crate) fn tint_edge(palette: Palette) -> Rgba {
    mix(palette.accent, 0.45, palette.raised)
}

/// A row's state lamp. The accent ring marks a next step or a warning.
pub(crate) fn lamp(state: Lamp, palette: Palette) -> Div {
    let dot = div().flex_none().size(px(ROW_LAMP)).rounded_full();
    match state {
        Lamp::Ok => dot.bg(palette.ok),
        Lamp::Failed => dot.bg(palette.warn),
        Lamp::Paused | Lamp::Off => dot.border_1().border_color(palette.disabled),
        Lamp::Next => dot.border_1().border_color(palette.accent),
    }
}

/// What a row's lamp says. A step's lamp is green where the step is done,
/// in the accent's outline where it is the row's next, and hollow otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lamp {
    Ok,
    /// The row's last act failed: red, as look.md has a failure at the row.
    Failed,
    Paused,
    Off,
    Next,
}

/// A pill of the pane's head: a count in a small outline `Tag`, quiet; with
/// the green lamp before it for what is in use, or in the accent for what
/// needs the person.
pub(crate) fn pill(
    selector: &'static str,
    words: String,
    green: bool,
    needs: bool,
    palette: Palette,
) -> Div {
    let fg = match needs {
        true => palette.text_accent,
        false => palette.faint,
    };
    let border = match needs {
        true => tint_edge(palette),
        false => palette.strong,
    };
    let tag = Tag::custom(palette.ground.into(), fg.into(), border.into())
        .outline()
        .rounded_full()
        .small()
        .gap_1p5()
        .whitespace_nowrap()
        .when(green, |el| {
            el.child(div().flex_none().size(px(7.)).rounded_full().bg(palette.ok))
        })
        .child(words);
    div()
        .debug_selector(move || selector.to_string())
        .flex_none()
        .child(tag)
}

/// A count of things as a pill says it: `1 group`, `2 groups`.
pub(crate) fn counted(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// A harness's chip: its label in a small outline `Tag`, in the accent's
/// outline where the row's need is about it.
fn chip(selector: String, words: String, needs: bool, palette: Palette) -> Div {
    let fg = match needs {
        true => palette.text_accent,
        false => palette.text,
    };
    let border = match needs {
        true => tint_edge(palette),
        false => palette.strong,
    };
    let tag = Tag::custom(palette.hover.into(), fg.into(), border.into())
        .outline()
        .rounded_full()
        .small()
        .whitespace_nowrap()
        .child(words);
    div()
        .debug_selector(move || selector.clone())
        .flex_none()
        .child(tag)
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

/// A band's name block: `WHO_WIDTH` wide where the pane has the room
/// (`narrow` false), so that what follows begins in one place down the page,
/// else as wide as the line leaves it.
fn who(narrow: bool) -> Div {
    let block = div().flex().items_start().gap(px(LAMP_GAP)).min_w_0();
    match narrow {
        false => block.flex_none().w(rems(WHO_WIDTH)),
        true => block.flex_1(),
    }
}

/// The words of a name block, beside its lamp: as wide as the block leaves
/// them where it has its width. A width of their own, and not a share of the
/// block's, is what a cause that wraps is measured at as well as drawn at:
/// as a share of a block on a line that wraps, gpui measured it narrower
/// than it drew it, and the band stood a line taller than its words.
fn who_words(narrow: bool) -> Div {
    let words = div().min_w_0().flex().flex_col();
    match narrow {
        false => words
            .flex_none()
            .w(rems(WHO_WIDTH - (ROW_LAMP + LAMP_GAP) / 16.)),
        true => words.flex_1(),
    }
}

/// A band's cause under its name, in the accent: a line for each of its
/// parts (the causes and what each says of itself, which `cause_line` joins
/// by a middle dot), none wrapped, and the whole under the pointer. Wrapped
/// in the name block, gpui measured a cause a line taller than it drew it
/// on the Mac, and the band stood that much taller than its words.
pub(crate) fn cause_parts(words: &str) -> Vec<String> {
    words
        .split(" \u{b7} ")
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn cause_lines(selector: String, words: String, palette: Palette) -> Stateful<Div> {
    let parts = cause_parts(&words);
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .min_w_0()
        .w_full()
        .flex()
        .flex_col()
        .text_size(rems(TYPE_META))
        .text_color(palette.text_accent)
        .tooltip(move |window, cx| Tooltip::new(words.clone()).build(window, cx))
        .children(
            parts
                .into_iter()
                .map(|part| div().min_w_0().truncate().overflow_hidden().child(part)),
        )
}

/// The frame's measures of a provider's band, in rems where text sets them
/// (the frame's pixels over 16): the lamp's cell, the name's, the windows'
/// (three windows of `WINDOW_CELL` and their gaps) and the harness's. A
/// window holds its bar, the gap after it and `used up` in the code face,
/// the widest amount it says: at the frame's 116 the words ran over the
/// next window on a Mac (footplate-4ffe).
const LAMP_CELL: f32 = 26. / 16.;
const NAME_CELL: f32 = 150. / 16.;
const WINDOWS_CELL: f32 = 432. / 16.;
const WINDOW_CELL: f32 = 132. / 16.;
const HARNESS_CELL: f32 = 116. / 16.;

/// The cells of a band's line together, with the gap after the name's, in
/// rems, for the least pane that holds it
/// ([`LEDGER_LEAST`](super::metrics::LEDGER_LEAST)).
pub(crate) const BAND_CELLS: f32 =
    LAMP_CELL + NAME_CELL + BAND_GAP / 16. + WINDOWS_CELL + HARNESS_CELL;

/// A band's face, in pixels: at least as high as the frame's band inside
/// its edge (52 with the edge), padded 12 at each side.
const BAND_FACE: f32 = 50.;

/// A caption over a value, and the value's line, in rems (the frame's 11
/// over 14, and 17).
const CAPTION: f32 = 11. / 16.;
const CAPTION_LINE: f32 = 14. / 16.;
pub(crate) const VALUE_LINE: f32 = 17. / 16.;

/// The usage bar, in pixels: the frame's 72 by 4, its pace tick 2 wide and
/// standing 4 over it at each end.
const BAR_WIDE: f32 = 72.;
const BAR_HIGH: f32 = 4.;
const TICK_WIDE: f32 = 2.;
const TICK_OVER: f32 = 4.;

/// What a band's name says after its plan where a window is used past
/// where the yard would have it by now.
pub(crate) const OVER_PACE: &str = "over pace";

/// What stands over a band's line where it has no window to draw.
pub(crate) const LIMITS: &str = "Limits";

/// One usage window, as it stands inline in its band (the frame's H2): its
/// label over a grey bar of how far it is used with a tick in the ink where
/// the yard would have it by now, and the percent after it; the reset is
/// under the pointer ([`window_tip`]). The bar is never coloured, used up or
/// over its pace: the band's lamp says so. `told`, when the yard was last told
/// of it, stands after the reset where the page says it there.
pub(crate) fn window_line(
    shown: &WindowRow,
    told: &str,
    selector: String,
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
                    .bg(palette.faint)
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
    let label = text_measured(&format!("{selector} label"), shown.label.clone());
    let tip = match told.is_empty() {
        true => window_tip(shown),
        false => format!("{} \u{b7} {told}", window_tip(shown)),
    };
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .w(rems(WINDOW_CELL))
        .flex()
        .flex_col()
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(caption(label, palette))
        .child(
            div().flex().items_center().gap_2().child(bar).child(
                div()
                    .debug_selector(move || percent_selector.clone())
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(rems(TYPE_CODE))
                    .line_height(rems(VALUE_LINE))
                    .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                    .child(shown.amount()),
            ),
        )
}

/// A field's small caption, over its value (the frame's `cap`).
pub(crate) fn caption(words: impl IntoElement, palette: Palette) -> Div {
    div()
        .min_w_0()
        .truncate()
        .overflow_hidden()
        .text_size(rems(CAPTION))
        .line_height(rems(CAPTION_LINE))
        .text_color(palette.faint)
        .child(words)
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
    /// The groups each kind's turn names, as counted by this provider band.
    pub step_groups: Vec<(String, Vec<String>)>,
    pub switch: Option<(String, bool)>,
    pub turns: Vec<(String, String, bool)>,
    pub sign_ins: Vec<(String, String)>,
    pub removes: Vec<(String, String)>,
}

impl BandActs {
    /// The group names a turn of `kind` sends to the yard.
    pub fn groups_for(&self, kind: &str) -> Option<&[String]> {
        self.step_groups
            .iter()
            .find(|(held, _)| held == kind)
            .map(|(_, groups)| groups.as_slice())
    }

    /// Whether a kind's groups in this band are all paused.
    fn off(&self, kind: &str) -> bool {
        self.switch
            .as_ref()
            .filter(|(held, _)| held == kind)
            .map(|(_, on)| !on)
            .or_else(|| {
                self.turns
                    .iter()
                    .find(|(held, _, _)| held == kind)
                    .map(|(_, _, on)| !on)
            })
            .unwrap_or(false)
    }

    /// Whether the band holds `kind`, for its switch, its turns or its
    /// removes.
    fn holds(&self, kind: &str) -> bool {
        self.switch.as_ref().is_some_and(|(held, _)| held == kind)
            || self.turns.iter().any(|(held, ..)| held == kind)
            || self.removes.iter().any(|(held, _)| held == kind)
    }
}

/// Whether a refused step belongs to this provider band. Off and on carry
/// the band's group names; kind-level steps belong on every band of the kind.
fn failed_here(
    failed: Option<(&str, ProviderStep, &[String], &str)>,
    kinds: &[&ProviderKind],
    band: Option<&BandActs>,
) -> bool {
    let Some((kind, step, groups, _)) = failed else {
        return false;
    };
    if !kinds.iter().any(|held| held.kind == kind) {
        return false;
    }
    if matches!(step, ProviderStep::Off | ProviderStep::On) && !groups.is_empty() {
        return band
            .and_then(|band| band.groups_for(kind))
            .is_some_and(|held| held == groups);
    }
    true
}

/// Of `uses`, a kind's groups or its crew, the names of those that burn the
/// provider of `block`, as [`band_uses`] counts them.
fn block_names<'a>(block: &Block<'_>, uses: &'a [ProviderUse]) -> Vec<&'a str> {
    uses.iter()
        .filter(|used| match block.key {
            Key::Word(word) => used.provider == word,
            Key::Maker(_) | Key::Kind(_) => used.provider.is_empty(),
        })
        .map(|used| used.name.as_str())
        .collect()
}

/// What a band says of a kind of it that is turned off while crew of the
/// band run it: `off \u{b7} yardmaster still runs on it`, since off pauses
/// groups and no crew member. None where no crew does.
pub(crate) fn crew_goes_on(block: &Block<'_>, kind: &ProviderKind) -> Option<String> {
    let crew = block_names(block, &kind.crew);
    (!crew.is_empty()).then(|| still_on(&crew))
}

/// `off \u{b7} yardmaster still runs on it`, of the crew that goes on.
pub(crate) fn still_on<S: AsRef<str>>(crew: &[S]) -> String {
    let run = match crew.len() {
        1 => "runs",
        _ => "run",
    };
    let names: Vec<&str> = crew.iter().map(AsRef::as_ref).collect();
    format!("off \u{b7} {} still {run} on it", names.join(", "))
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
    let menu = |kind: &ProviderKind, groups: &[String]| match (kind.installed, status) {
        (Some(_), Some(status)) => menu_steps_for(kind, status, groups),
        _ => Vec::new(),
    };
    let mut acts: Vec<BandActs> = shown
        .iter()
        .map(|block| {
            let mut band = BandActs {
                key: format!("block {}", block.id()),
                groups: Vec::new(),
                step_groups: Vec::new(),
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
                let groups: Vec<String> = block_names(block, &kind.groups)
                    .into_iter()
                    .map(str::to_string)
                    .collect();
                band.step_groups.push((kind.kind.clone(), groups.clone()));
                for name in &groups {
                    if !band.groups.iter().any(|held| held == name) {
                        band.groups.push(name.clone());
                    }
                }
                for step in menu(kind, &groups) {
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
            step_groups: Vec::new(),
            switch: None,
            turns: Vec::new(),
            sign_ins: Vec::new(),
            removes: menu(kind, &[])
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
pub(crate) fn remove_title(label: &str) -> String {
    format!("Remove {label}'s sign-in?")
}

/// What that popover says under its question.
pub(crate) fn remove_question(label: &str) -> String {
    format!(
        "This deletes your key and signs {label} out on the yard's machine. Accounts set by an env file stay."
    )
}

/// A band's menu item that asks for a kind's sign-in again, ending in "…"
/// since it files a card: the kind named where the band holds several.
pub(crate) fn sign_in_words(label: &str, several: bool) -> String {
    match several {
        true => format!("Sign in to {label} again\u{2026}"),
        false => "Sign in again\u{2026}".to_string(),
    }
}

/// The menu item that opens that popover, ending in "…" since it asks.
pub(crate) fn remove_words(label: &str) -> String {
    format!("Remove {label}'s sign-in\u{2026}")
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
            format!("Sign in to {}\u{2026}", label(kind))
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
        .flat_map(|kind| block_names(block, &kind.groups))
        .collect();
    let crew: usize = block
        .kinds
        .iter()
        .map(|kind| block_names(block, &kind.crew).len())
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
    /// The kind is signed in and no stage uses it: a line and a way to
    /// Build. `label` names it where the band has several kinds.
    Unstaged { kind: String, label: Option<String> },
    /// The kind is turned off and crew run it still ([`crew_goes_on`]).
    /// `label` as above.
    CrewOn {
        kind: String,
        label: Option<String>,
        words: String,
    },
}

impl<'a> Ledger<'a> {
    /// The plan beside the name: the first answer's that names one.
    fn plan(&self) -> Option<&'a str> {
        self.limits
            .iter()
            .map(|row| row.plan.as_str())
            .find(|plan| !plan.is_empty())
    }

    /// When the yard last told of the provider, for the name's tooltip, and
    /// nothing where it has no answer.
    fn told<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> String
    where
        Tz::Offset: Display,
    {
        self.limits
            .iter()
            .map(|row| as_of_line(&row.at, now))
            .find(|told| !told.is_empty())
            .unwrap_or_default()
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
pub(crate) fn band_lamp(needs: &[&Need], red: bool, off: bool) -> Lamp {
    if red
        || needs
            .iter()
            .any(|need| !matches!(need, Need::ModelsUnknown { .. }))
    {
        Lamp::Failed
    } else if !needs.is_empty() {
        Lamp::Next
    } else if off {
        Lamp::Off
    } else {
        Lamp::Ok
    }
}

pub(crate) fn cause_color(first: Option<&Need>, palette: Palette) -> Rgba {
    match first {
        Some(Need::ModelsUnknown { .. }) => palette.text_accent,
        _ => mix(palette.warn, 0.75, palette.text),
    }
}

/// How much faster than the words beside it a band's plan gives up its
/// room: gpui shares a line's shortfall by each item's width times this, so
/// at a thousand the cause keeps its words until the plan is all but gone.
const PLAN_SHRINK: f32 = 1000.;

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

/// A band's name cell: the provider's name in the code face, and under it
/// its plan, with `over pace` in red where a window is, or the first cause
/// where something needs the person (the whole of it under the pointer),
/// and the lines its kinds have to say.
#[allow(clippy::too_many_arguments)]
fn name_cell<Tz: TimeZone>(
    row: &Ledger<'_>,
    over: bool,
    narrow: bool,
    providers: &Providers,
    now: &DateTime<Tz>,
    lines: Vec<AnyElement>,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Stateful<Div>
where
    Tz::Offset: Display,
{
    let head = row.head.to_string();
    let named = |what: &str| format!("providers {what} {head}");
    let first = row.needs.first().copied();
    let warning = matches!(first, Some(Need::ModelsUnknown { .. }));
    let cause = (!row.needs.is_empty()).then(|| cause_line(&row.needs, providers, now));
    let mut under = div()
        .min_w_0()
        .flex()
        // A lister's reason can fill several lines. Beside it the plan
        // shrank to nothing and its separator stood alone.
        .map(|el| match warning {
            true => el.flex_col(),
            false => el.items_baseline().gap_1(),
        })
        .text_size(rems(CAPTION))
        .line_height(rems(CAPTION_LINE))
        .text_color(palette.faint)
        .whitespace_nowrap()
        .overflow_hidden();
    let plan = row.plan();
    if let Some(plan) = plan {
        let selector = named("plan");
        // Cut with an ellipsis where the cell is too narrow for it, and
        // first: the words beside it are what the person must read, so
        // the plan gives up its room long before they give up theirs.
        under = under.child(
            div()
                .debug_selector(move || selector.clone())
                .min_w_0()
                .flex_shrink(PLAN_SHRINK)
                .truncate()
                .overflow_hidden()
                .child(plan.to_string()),
        );
    }
    let shown = match (&cause, over) {
        (Some(cause), _) => Some((
            named("cause"),
            match first {
                Some(need @ Need::ModelsUnknown { .. }) => need_words(need, providers, now),
                _ => cause_parts(cause).into_iter().next().unwrap_or_default(),
            },
        )),
        (None, true) => Some((named("over"), OVER_PACE.to_string())),
        (None, false) => None,
    };
    if let Some((selector, words)) = shown {
        if plan.is_some() && !warning {
            under = under.child("\u{b7}");
        }
        let words = text_measured(&selector, words);
        under = under.child(
            div()
                .debug_selector(move || selector.clone())
                .min_w_0()
                .map(|el| match warning {
                    true => el.whitespace_normal().line_clamp(3).text_ellipsis(),
                    false => el.truncate().overflow_hidden(),
                })
                .text_color(cause_color(first, palette))
                .child(words),
        );
    }
    let told = row.told(now);
    let tip = name_tip(&head, plan, cause.as_deref(), &told);
    let selector = named("name");
    let cell = div();
    #[cfg(all(debug_assertions, unix))]
    let cell = crate::shot::model_tip(cell, &head, "agents-models-unknown");
    cell.id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .min_w_0()
        .flex()
        .flex_col()
        // Narrow, the name takes what the line leaves but no less than its
        // frame's cell: with no floor the line always seemed to fit, so a
        // right end too wide for it squeezed the name instead of wrapping.
        .map(|el| match narrow {
            false => el.flex_none().w(rems(NAME_CELL)),
            true => el.flex_1().min_w(rems(NAME_CELL)),
        })
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(
            div()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_size(rems(TYPE_LABEL))
                .line_height(rems(VALUE_LINE))
                .font_weight(FontWeight::MEDIUM)
                .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                .child(head.clone()),
        )
        .child(under)
        .children(lines)
}

/// The control of a step: its button, or, where its card is open, "in
/// Decide" as a link that opens the card. While a step is `out` every
/// button is inert, since the yard is asked one at a time. `key` is what its
/// selectors stand under: the kind, for the band's next step, and the kind
/// and the step's word for another. A Remove opens its popover and asks
/// nothing yet.
pub(crate) fn step_control(
    key: &str,
    kind: &str,
    next: &Next,
    words: String,
    out: bool,
    _palette: Palette,
    cx: &mut Context<Footplate>,
) -> AnyElement {
    if let Some((bead, ask)) = next.card.clone() {
        return kit_link(format!("providers in decide {key}"), IN_DECIDE)
            .on_click(cx.listener(move |this, _, _, cx| this.open_card(bead.clone(), ask, cx)))
            .into_any_element();
    }
    let step = next.step;
    let named = kind.to_string();
    let selector = format!("providers step {key}");
    Button::new(SharedString::from(selector.clone()))
        .outline()
        .label(words)
        .debug_selector(move || selector.clone())
        .flex_none()
        .min_h(px(STEP_BUTTON))
        .py_0()
        .text_size(rems(TYPE_META))
        .disabled(out)
        .on_click(cx.listener(move |this, _, _, cx| match step {
            ProviderStep::Remove => this.confirm_remove(&named, cx),
            _ => {
                this.next_provider_act();
                this.change(cx, |m| m.provider_step(&named, step, &[]));
            }
        }))
        .into_any_element()
}

/// The entries of a Providers band's ⋯ menu (for the kit's `PopupMenu`):
/// Show its groups and Ask its limits again, then, under a separator,
/// Turn off or Turn on each kind of a band of several, Sign in again… for
/// each kind the yard can sign in (`in Decide →` where its card is open
/// among `cards`, which opens it), and Remove <Label>'s sign-in… in red for
/// each kind that can.
pub(crate) fn provider_menu_entries(
    acts: &BandActs,
    out: bool,
    cards: &[StepCard],
) -> Vec<MenuEntry> {
    let key = acts.key.clone();
    let mut entries = Vec::new();
    // An account's has it with no group too: its crew stand on that page.
    if !acts.groups.is_empty() || key.starts_with("account ") {
        let key = key.clone();
        entries.push(MenuEntry {
            selector: format!("providers menu item {key} groups"),
            label: "Show its groups".to_string(),
            separated: false,
            danger: false,
            disabled: false,
            act: Box::new(move |this, _, cx| this.show_provider_groups(&key, cx)),
            more: MenuMore::default(),
        });
    }
    if key.starts_with("block ") {
        entries.push(MenuEntry {
            selector: format!("providers menu item {key} limits"),
            label: "Ask its limits again".to_string(),
            separated: false,
            danger: false,
            disabled: false,
            act: Box::new(|this, _, cx| this.ask_limits_again(cx)),
            more: MenuMore::default(),
        });
    }
    // An account's has two entries at the most: no group of its own for each.
    let mut need_sep = !entries.is_empty() && !key.starts_with("account ");
    for (kind, label, on) in &acts.turns {
        let (kind, on) = (kind.clone(), *on);
        let groups = acts.groups_for(&kind).unwrap_or_default().to_vec();
        let step = if on {
            ProviderStep::Off
        } else {
            ProviderStep::On
        };
        let words = format!("{} {label}", step.label());
        let separated = std::mem::take(&mut need_sep);
        entries.push(MenuEntry {
            selector: format!("providers menu item {kind} {}", step.word()),
            label: words,
            separated,
            danger: false,
            disabled: out,
            act: Box::new(move |this, _, cx| this.pull_provider(&kind, &groups, !on, cx)),
            more: MenuMore::default(),
        });
    }
    for (kind, label) in &acts.sign_ins {
        let separated = std::mem::take(&mut need_sep);
        let words = sign_in_words(label, acts.sign_ins.len() > 1);
        entries.push(sign_in_entry(kind, words, separated, out, cards));
    }
    for (kind, label) in &acts.removes {
        let separated = std::mem::take(&mut need_sep);
        entries.push(remove_entry(kind, remove_words(label), separated, out));
    }
    entries
}

/// The menu entry that asks for a kind's sign-in again, or, where its card
/// is open among `cards`, `in Decide →`, which opens it.
pub(crate) fn sign_in_entry(
    kind: &str,
    words: String,
    separated: bool,
    out: bool,
    cards: &[StepCard],
) -> MenuEntry {
    let card = next(kind, ProviderStep::SignIn, cards).card;
    let label = match card {
        Some(_) => IN_DECIDE.to_string(),
        None => words,
    };
    let disabled = out && card.is_none();
    let named = kind.to_string();
    MenuEntry {
        selector: format!("providers menu item {kind} sign_in"),
        label,
        separated,
        danger: false,
        disabled,
        act: Box::new(move |this, _, cx| match card.clone() {
            Some((bead, ask)) => this.open_card(bead, ask, cx),
            None => this.sign_in_kind_again(&named, cx),
        }),
        more: MenuMore::default(),
    }
}

/// The menu entry, in red, that opens the popover of Remove sign-in….
pub(crate) fn remove_entry(kind: &str, words: String, separated: bool, out: bool) -> MenuEntry {
    let named = kind.to_string();
    MenuEntry {
        selector: format!("providers menu item {kind} remove"),
        label: words,
        separated,
        danger: true,
        disabled: out,
        act: Box::new(move |this, _, cx| this.confirm_remove(&named, cx)),
        more: MenuMore::default(),
    }
}

/// The popover of a refused step of `kind`, in the yard's `words`, with the
/// step it needs first as its fix.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_why(
    kind: &ProviderKind,
    step: ProviderStep,
    words: &str,
    needing: &[Need],
    status: Option<&ProviderStatus>,
    cards: &[StepCard],
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    why_panel(
        format!("providers {}", kind.kind),
        stayed(label(kind), step),
        words,
        kind_fix(kind, needing, status, cards),
        palette,
        cx,
    )
}

/// The popover of Remove <Label>'s sign-in…, at the control that opened it:
/// the one question, with Cancel and Remove in red, which acts at once. A
/// press outside it shuts it, asking nothing.
pub(crate) fn confirm_panel(
    kind: &str,
    label: &str,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let removed = kind.to_string();
    confirm_popover(
        format!("providers {kind} confirm"),
        "remove",
        Some(remove_title(label)),
        remove_question(label),
        "Remove",
        palette,
        cx,
        |this, cx| {
            this.providers_confirm = None;
            cx.notify();
        },
        move |this, cx| this.remove_sign_in(&removed, cx),
    )
}

/// A quiet line of one kind of a band, plain words with nowhere to go:
/// `no stage uses it yet` for one signed in and on, or the crew that goes on
/// under one turned off; the kind's label before it where it is given.
fn kind_line(selector: String, label: Option<&str>, words: &str, palette: Palette) -> AnyElement {
    let words = match label {
        Some(label) => format!("{label}: {words}"),
        None => words.to_string(),
    };
    div()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(text_measured(&selector, words))
        .debug_selector(move || selector.clone())
        .into_any_element()
}

/// A band's extras as drawn: each step's control, for the band's right end,
/// and the lines, for under its name.
fn extras_drawn(
    extras: &[Extra],
    out: bool,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> (Vec<AnyElement>, Vec<AnyElement>) {
    let steps = extras
        .iter()
        .filter(|extra| matches!(extra, Extra::Step { .. }))
        .count();
    let (mut buttons, mut lines) = (Vec::new(), Vec::new());
    for extra in extras {
        match extra {
            Extra::Step { kind, label, next } => {
                let words = match steps {
                    1 => next.step.label().to_string(),
                    _ => format!("Sign in {label} again"),
                };
                buttons.push(
                    step_control(kind, kind, next, words, out, palette, cx).into_any_element(),
                );
            }
            Extra::Unstaged { kind, label } => {
                let selector = format!("providers unstaged {kind}");
                lines.push(kind_line(selector, label.as_deref(), UNSTAGED, palette))
            }
            Extra::CrewOn { kind, label, words } => {
                let selector = format!("providers crew on {kind}");
                lines.push(kind_line(selector, label.as_deref(), words, palette))
            }
        }
    }
    (buttons, lines)
}

/// A band of a kind the yard can bring in and does not run, under "Not in
/// use": its state, and what needs the person of it (a sign-in lost).
struct Offer<'a> {
    kind: &'a ProviderKind,
    state: RowState,
    needs: Vec<&'a Need<'a>>,
}

/// An offer's name block: a hollow lamp (red where its sign-in was lost or
/// its last step was refused), the maker quiet, and under it how the kind
/// signs in, or the cause in the accent.
fn offer_cell<Tz: TimeZone>(
    offer: &Offer<'_>,
    failed: bool,
    narrow: bool,
    providers: &Providers,
    now: &DateTime<Tz>,
    palette: Palette,
) -> Div
where
    Tz::Offset: Display,
{
    let kind = offer.kind;
    let name = match kind.maker.is_empty() {
        true => label(kind).to_string(),
        false => kind.maker.clone(),
    };
    let word = kind.kind.clone();
    let under = match offer.needs.is_empty() {
        true => {
            let ways = ways_words(&kind.ways);
            (!ways.is_empty()).then(|| {
                let word = word.clone();
                meta_line(ways.to_string(), palette)
                    .debug_selector(move || format!("providers ways {word}"))
                    .into_any_element()
            })
        }
        false => Some(
            cause_lines(
                format!("providers cause {word}"),
                cause_line(&offer.needs, providers, now),
                palette,
            )
            .into_any_element(),
        ),
    };
    let state = band_lamp(&offer.needs, failed, true);
    who(narrow)
        .child(
            lamp(state, palette)
                .mt(px(LAMP_LINE_OFFSET))
                .debug_selector({
                    let word = word.clone();
                    move || format!("providers dot {word}")
                }),
        )
        .child(
            who_words(narrow)
                .child(
                    div()
                        .debug_selector({
                            let word = word.clone();
                            move || format!("providers offer name {word}")
                        })
                        .text_size(rems(TYPE_LABEL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.faint)
                        .child(name),
                )
                .children(under),
        )
}

/// How far an agent is, as three lamps with their words: installed, signed
/// in and in use, each green where it is `lit`, in the accent's outline
/// where it is `next`, and hollow otherwise. The first run's rows have them
/// too.
pub(crate) fn step_lamps(
    selector: &str,
    lit: [bool; 3],
    next: Option<usize>,
    palette: Palette,
) -> impl Iterator<Item = Div> + use<> {
    step_lamps_with_failure(selector, lit, next, None, palette)
}

/// As [`step_lamps`], with the lamp for a refused step red while the yard's
/// last read of the other states remains in place.
pub(crate) fn step_lamps_with_failure(
    selector: &str,
    lit: [bool; 3],
    next: Option<usize>,
    failed: Option<usize>,
    palette: Palette,
) -> impl Iterator<Item = Div> + use<> {
    let selector = selector.to_string();
    ["installed", "signed in", "in use"]
        .into_iter()
        .zip(lit)
        .enumerate()
        .map(move |(n, (words, lit))| {
            let shown = step_lamp_state(lit, next == Some(n), failed == Some(n));
            let selector = format!("{selector} {words}");
            div()
                .debug_selector(move || selector.clone())
                .flex_none()
                .flex()
                .items_center()
                .gap_1p5()
                .child(lamp(shown, palette))
                .child(
                    div()
                        .text_size(rems(TYPE_META))
                        .text_color(match lit {
                            true => palette.text,
                            false => palette.faint,
                        })
                        .whitespace_nowrap()
                        .child(words),
                )
        })
}

fn step_lamp_state(lit: bool, next: bool, failed: bool) -> Lamp {
    match (failed, next, lit) {
        (true, _, _) => Lamp::Failed,
        (false, true, _) => Lamp::Next,
        (false, false, true) => Lamp::Ok,
        (false, false, false) => Lamp::Off,
    }
}

/// An offer's steps, where a band in use has its windows: the three lamps
/// with their words, installed, signed in and in use, each green where it is
/// so, the next step's in the accent's outline and the rest hollow; that
/// the yard can install it here, where it is not installed; and where the
/// kind is signed in and on and no stage uses it, that line.
fn offer_steps(offer: &Offer<'_>, palette: Palette) -> Div {
    let kind = &offer.kind.kind;
    let state = &offer.state;
    let next_lamp = state.next.as_ref().and_then(|next| match next.step {
        ProviderStep::Install => Some(0),
        ProviderStep::SignIn | ProviderStep::SignInAgain => Some(1),
        // The menu's steps are never the next one, and no lamp is theirs.
        ProviderStep::Off | ProviderStep::On | ProviderStep::Remove => None,
    });
    let lamps = step_lamps(
        &format!("providers lamp {kind}"),
        [state.installed, state.signed_in, state.in_use],
        next_lamp,
        palette,
    );
    let name = kind.clone();
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(WINDOW_GAP))
        .gap_y_1()
        .min_w_0()
        .children(lamps)
        .when(offer.kind.installed == Some(false), |el| {
            el.child(
                meta_line(INSTALLS_HERE.to_string(), palette)
                    .debug_selector(move || format!("providers installs {name}")),
            )
        })
        .when(state.next.is_none() && state.unstaged, |el| {
            el.child(kind_line(
                format!("providers unstaged {kind}"),
                None,
                UNSTAGED,
                palette,
            ))
        })
}

/// A band's usage, between the name and the harness (the frame's H2): each
/// window of each answer, a login's name before its windows' labels where
/// the band has several answers (in words, never the hash of a key); and
/// where it has no window to draw, "Limits" over the line that says why:
/// the source could not read it (its words behind the pointer), the
/// answers tell of no window, or no source reads it. Windows past the
/// cell's three wrap under them.
fn usage_cell<Tz: TimeZone>(
    row: &Ledger<'_>,
    narrow: bool,
    now: &DateTime<Tz>,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Div
where
    Tz::Offset: Display,
{
    let mut windows = div().flex().flex_wrap().gap_x_1().gap_y_1().min_w_0();
    let mut said: Vec<(String, String, Option<String>)> = Vec::new();
    let logins = row.limits.len() > 1;
    for (at, limits) in row.limits.iter().enumerate() {
        let word = limits.provider.clone();
        let named = |what: &str| format!("providers {what} {word} {at}");
        // A failed read: the person's words, and the source's whole behind
        // the pointer, as they came. They are not read for a cause.
        if !limits.unknown.is_empty() {
            said.push((
                named("unknown"),
                USAGE_NOT_READ.to_string(),
                Some(limits.unknown.clone()),
            ));
        }
        for (n, window) in limits.windows.iter().enumerate() {
            let mut shown = window_row(window, now);
            if shown.label.is_empty() && shown.percent.is_none() && shown.reset.is_empty() {
                continue;
            }
            if logins {
                shown.label = format!("{} {}", login_words(&limits.login), shown.label);
            }
            windows = windows.child(window_line(
                &shown,
                "",
                format!("{} {n}", named("window")),
                mono,
                palette,
            ));
        }
    }
    if no_limits_known(&row.limits, now) {
        said.push((
            format!("providers no limits {}", row.head),
            NO_LIMITS.to_string(),
            None,
        ));
    }
    if row.limits.is_empty() {
        for kind in &row.unread {
            said.push((
                format!("providers usage {}", kind.kind),
                no_usage_line(kind),
                None,
            ));
        }
    }
    // Narrow, the windows stack, and the cell keeps one window's width: a
    // cell let shrink to nothing, beside a right end that keeps its own,
    // drew its windows over the harness. Its margin keeps a gap before the
    // harness, which the wide cell's three windows leave room for: at one
    // window's width `used up` stood flush against "Harness" (footplate-4ffe).
    let cell = div().min_w_0().flex().flex_col().map(|el| match narrow {
        false => el.flex_none().w(rems(WINDOWS_CELL)),
        true => el.flex_1().min_w(rems(WINDOW_CELL)).mr_3(),
    });
    // The lines wrap between words inside the cell: one kept on a line ran
    // out of a narrow cell into the harness (footplate-4ffe).
    let lines = (!said.is_empty()).then(|| {
        div()
            .min_w_0()
            .w_full()
            .flex()
            .flex_col()
            .child(caption(LIMITS, palette))
            .children(said.into_iter().map(|(selector, words, tip)| {
                let words = text_measured(&format!("{selector} words"), words);
                let line = div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .text_size(rems(TYPE_CODE))
                    .line_height(rems(VALUE_LINE))
                    .text_color(palette.faint)
                    .child(words);
                match tip {
                    Some(tip) => {
                        line.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    }
                    None => line,
                }
            }))
    });
    cell.child(windows).children(lines)
}

/// A band's harness cell: "Harness" over the labels of the kinds that
/// reach the provider, in the code face; the models each lists, or why it
/// lists none, under the pointer.
fn harness_cell(
    row: &Ledger<'_>,
    model: &Model,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Option<Stateful<Div>> {
    let block = row.block?;
    let labels: Vec<&str> = block.kinds.iter().map(|kind| label(kind)).collect();
    let whole = labels.join(", ");
    let tip: Vec<_> = (block.kinds.iter())
        .map(|kind| models_tip(kind, &model.models_said(kind)))
        .collect();
    let selector = format!("providers harness {}", row.head);
    let cell = div();
    #[cfg(all(debug_assertions, unix))]
    let cell = crate::shot::model_tip(cell, row.head, "agents-models-earlier");
    Some(
        cell.id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .flex_none()
            .w(rems(HARNESS_CELL))
            .flex()
            .flex_col()
            .tooltip(move |window, cx| {
                let tip = tip.clone();
                Tooltip::element(move |_, _| {
                    div()
                        .flex()
                        .flex_col()
                        .children(tip.iter().map(|(models, earlier)| {
                            div()
                                .child(models.clone())
                                .when_some(earlier.clone(), |el, words| {
                                    el.child(div().text_color(palette.faint).child(words))
                                })
                        }))
                })
                .build(window, cx)
            })
            .child(caption("Harness", palette))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_CODE))
                    .line_height(rems(VALUE_LINE))
                    .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                    .child(whole),
            ),
    )
}

/// What stands inside a provider's band: one line of its cells in the
/// frame's padding, which wraps where the band has no room for it.
fn face() -> Div {
    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_y_1p5()
        .px_3()
        .py_1()
        .min_h(px(BAND_FACE))
}

/// The lamp's cell at a band's left (the frame's 26).
fn lamp_cell(state: Lamp, selector: String, palette: Palette) -> Div {
    div()
        .flex_none()
        .w(rems(LAMP_CELL))
        .flex()
        .items_center()
        .child(lamp(state, palette).debug_selector(move || selector.clone()))
}

/// What the page keeps of its acts, for the bands it draws: the band whose
/// menu stands open, the kind whose Remove asks, the kind and groups whose
/// last step failed with the step and the yard's words, the kind and groups
/// pulled and their way,
/// the band the keys walked to, and whether a step is out.
pub(crate) struct PageActs<'a> {
    pub open: Option<&'a str>,
    pub menu: Option<&'a Entity<PopupMenu>>,
    pub spots: &'a PanelSpots,
    pub confirm: Option<&'a str>,
    pub failed: Option<(&'a str, ProviderStep, &'a [String], &'a str)>,
    pub pulled: Option<&'a (String, Vec<String>, bool)>,
    pub focused: Option<&'a str>,
}

/// How many bands of the page stand green, red and hollow, for the head's
/// count pills (the frame's H1): they add up to the bands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LampCounts {
    pub green: usize,
    pub red: usize,
    pub hollow: usize,
}

impl LampCounts {
    pub(crate) fn count(&mut self, state: Lamp) {
        match state {
            Lamp::Ok => self.green += 1,
            Lamp::Failed => self.red += 1,
            Lamp::Paused | Lamp::Off | Lamp::Next => self.hollow += 1,
        }
    }
}

impl Footplate {
    /// Each act on the Providers page ends what the last one left: a
    /// refused step's popover, a confirm, an open menu.
    pub(crate) fn next_provider_act(&mut self) {
        self.agents_failed = None;
        self.agents_undo_failed = None;
        self.agents_editing = None;
        self.agents_route_editing = None;
        self.agents_route_confirm = None;
        self.agents_route_failed = None;
        self.providers_failed = None;
        self.providers_confirm = None;
        self.providers_menu = None;
        self.agents_group_scroll_to = None;
    }

    /// The menu of the band `key` stands open under its ⋯, or shuts again:
    /// one at a time, as the yard card's does.
    pub(crate) fn toggle_providers_menu(&mut self, key: &str, cx: &mut Context<Self>) {
        let open = self.providers_menu.as_deref() == Some(key);
        self.next_provider_act();
        if !open {
            self.providers_menu = Some(key.to_string());
        }
        cx.notify();
    }

    /// A pull of a band's switch, or a band of several kinds' Turn off or
    /// Turn on: the switch stands as pulled at once, and the yard is asked
    /// to turn the groups this band counts, with no card and no question.
    /// Nothing while a step is out, or where the model asks nothing.
    pub(crate) fn pull_provider(
        &mut self,
        kind: &str,
        groups: &[String],
        on: bool,
        cx: &mut Context<Self>,
    ) {
        self.next_provider_act();
        if self.providers_pulled.is_some() {
            cx.notify();
            return;
        }
        let step = match on {
            true => ProviderStep::On,
            false => ProviderStep::Off,
        };
        let effects =
            (self.model.as_mut()).map_or_else(Vec::new, |m| m.provider_step(kind, step, groups));
        if !effects.is_empty() {
            self.providers_pulled = Some((kind.to_string(), groups.to_vec(), on));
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
        groups: &[String],
        refused: bool,
        cx: &mut Context<Self>,
    ) {
        if session != self.session {
            return;
        }
        if self
            .providers_pulled
            .as_ref()
            .is_some_and(|(out, _, _)| out == kind)
        {
            self.providers_pulled = None;
        }
        if refused {
            self.providers_failed = Some((kind.to_string(), step, groups.to_vec()));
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
        self.change(cx, move |m| {
            m.provider_step(&kind, ProviderStep::SignIn, &[])
        });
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
        self.change(cx, move |m| {
            m.provider_step(&kind, ProviderStep::Remove, &[])
        });
        cx.notify();
    }

    /// The acts of the page's bands, as the yard was read.
    pub(crate) fn provider_band_acts(&self) -> Vec<BandActs> {
        let Some(model) = self.model.as_ref() else {
            return Vec::new();
        };
        let status = model.provider_status();
        match model.providers() {
            Some(providers) if providers.accounts.is_some() => {
                account_acts(providers, status, model.me())
            }
            Some(providers) => band_acts(providers, status),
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

/// A band's right end: its uses, then what it offers (its steps' buttons,
/// its ⋯ with the menu or the confirm floating under it, its switch with a
/// refused step's popover floating under it), each control holding what
/// floats from it.
#[allow(clippy::too_many_arguments)]
fn band_end(
    spot_key: String,
    uses: Option<(String, String)>,
    buttons: Vec<AnyElement>,
    acts: Option<&BandActs>,
    on: Option<bool>,
    page: &PageActs<'_>,
    why: Option<Div>,
    out: bool,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    // Grows to push to the line's right, but from the width of what it
    // holds: a zero basis (`flex_1`) always fit the line, so it never
    // wrapped and its content spilled left over the harness.
    let mut end = div()
        .flex_grow_1()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_end()
        .gap_2p5();
    if let Some((selector, words)) = uses {
        end = end.child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(caption("\u{a0}", palette))
                .child(
                    div()
                        .debug_selector(move || selector.clone())
                        .text_size(rems(TYPE_CODE))
                        .line_height(rems(VALUE_LINE))
                        .text_color(palette.faint)
                        .whitespace_nowrap()
                        .child(words),
                ),
        );
    }
    end = end.children(buttons);
    let mut why = why;
    if let Some(acts) = acts {
        let key = acts.key.clone();
        let open = page.open == Some(acts.key.as_str());
        let confirm = page.confirm.and_then(|kind| {
            acts.removes
                .iter()
                .find(|(held, _)| held == kind)
                .map(|(kind, label)| confirm_panel(kind, label, palette, cx))
        });
        let menu = open
            .then_some(page.menu.cloned())
            .flatten()
            .map(|popup| menu_frame(format!("providers menu list {}", acts.key), popup, cx));
        let dots = dots_control(
            format!("providers menu {key}"),
            open,
            cx.listener({
                let key = key.clone();
                move |this, _, _, cx| this.toggle_providers_menu(&key, cx)
            }),
        );
        let switch_why = on.is_some().then(|| why.take()).flatten();
        let dots_float = confirm.or(menu).or_else(|| why.take());
        end = end.child(kit_hang(
            dots,
            format!("providers menu {key}"),
            page.spots,
            dots_float,
        ));
        if let (Some(on), Some((kind, _))) = (on, acts.switch.as_ref()) {
            let kind_key = kind.clone();
            let kind = kind.clone();
            let groups = acts.groups_for(&kind).unwrap_or_default().to_vec();
            let tip = match on {
                true => "on: pull to turn it off".to_string(),
                false => "off: pull to turn it on".to_string(),
            };
            let selector = format!("providers switch {kind}");
            let click = (!out).then(|| {
                cx.listener(move |this, _: &bool, window, cx| {
                    // The kit's Switch focuses itself on click even with
                    // tab_stop(false); returning focus keeps Agents keys active
                    // when Tab leaves this entry.
                    window.focus(&this.focus, cx);
                    this.pull_provider(&kind, &groups, !on, cx);
                })
            });
            let switch = switch_control(selector, on, tip, click);
            end = end.child(kit_hang(
                div().relative().flex_none().child(switch),
                format!("providers switch {kind_key}"),
                page.spots,
                switch_why,
            ));
        }
    }
    kit_hang(end.relative(), spot_key, page.spots, why)
}

/// The "Providers" entry's bands: one for each provider that a kind in use
/// reaches, in one row of the frame's cells: its lamp, its name with its
/// plan, its usage windows, its harness, and at its right end its groups,
/// its ⋯ and its switch; then a band for each thing that needs the person
/// and stands in no provider's band; then, under "Not in use", a band for
/// each kind the yard can bring in, with its three lamps and its next step;
/// and the kinds it cannot on a quiet line under them. Before the read of
/// `Providers`, the page holds the bands of the needs alone, which the
/// status says. Where the pane is `narrow` the cells take what the line
/// leaves, and a band wraps. `page` is what the window keeps of the page's
/// acts. It answers the bands' lamps counted, for the head's pills.
#[allow(clippy::too_many_arguments)]
pub(crate) fn providers_available(
    body: Stateful<Div>,
    model: &Model,
    needing: &[Need<'_>],
    providers: Option<&Providers>,
    status: Option<&ProviderStatus>,
    narrow: bool,
    page: PageActs<'_>,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> (Stateful<Div>, LampCounts) {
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
    let mut counts = LampCounts::default();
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
    // A sign-in lost of a kind that has a band under "Not in use" stands in
    // that band, and not in one of its own as well.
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
        // What the band offers of its kinds: "Sign in again" for each whose
        // sign-in was lost, and the line of each signed in that no stage
        // uses, or turned off that crew run still.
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
            if band.off(&kind.kind)
                && let Some(words) = crew_goes_on(block, kind)
            {
                extras.push(Extra::CrewOn {
                    kind: kind.kind.clone(),
                    label: several.then(|| label(kind).to_string()),
                    words,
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
    // The popover of a refused step, for the band that holds its kind.
    let why_for = |kinds: &[&ProviderKind],
                   band: Option<&BandActs>,
                   cx: &mut Context<Footplate>|
     -> Option<Div> {
        let (kind, step, _, words) = page.failed?;
        if !failed_here(page.failed, kinds, band) {
            return None;
        }
        let held = kinds.iter().find(|held| held.kind == kind)?;
        Some(step_why(
            held, step, words, needing, status, &cards, palette, cx,
        ))
    };
    let mut body = body;
    if !rows.is_empty() {
        let mut bands = div().flex_none().flex().flex_col().gap_1p5();
        for (row, band) in &rows {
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
            let failed = failed_here(page.failed, &kinds, *band);
            let on = band.and_then(|band| {
                let (kind, read) = band.switch.as_ref()?;
                let groups = band.groups_for(kind)?;
                Some(match page.pulled {
                    Some((pulled, pulled_groups, on))
                        if pulled == kind && pulled_groups.as_slice() == groups =>
                    {
                        *on
                    }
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
            counts.count(state);
            let (buttons, lines) = extras_drawn(&row.extras, out, palette, cx);
            let why = why_for(&kinds, *band, cx);
            let focused = band.is_some_and(|band| page.focused == Some(band.key.as_str()));
            let head = row.head.to_string();
            let selector = match (row.block, row.needs.first()) {
                (None, Some(need)) => format!("providers need {}", need_key(need)),
                _ => format!("providers block {head}"),
            };
            let end_spot = format!("{selector} end");
            let shell = band_shell(
                selector,
                match off {
                    true => Tone::Quiet,
                    false => Tone::Plain,
                },
                palette,
            )
            .map(|shell| match (failed, focused) {
                (true, _) => shell.border_color(failed_edge(palette)),
                (false, true) => shell.border_color(palette.accent),
                (false, false) => shell,
            });
            let uses = row
                .block
                .map(|block| (format!("providers uses {head}"), band_uses(block, &paused)));
            let mut line = face()
                .child(lamp_cell(state, format!("providers dot {head}"), palette))
                .child(
                    name_cell(
                        row,
                        over,
                        narrow,
                        known,
                        &now,
                        lines,
                        mono.as_ref(),
                        palette,
                    )
                    // The line wraps, so its cells carry their gaps as margins:
                    // with none the red cause ran flush into the first window's
                    // label (footplate-rraf). `piece_band` gives its names the same.
                    .mr(px(BAND_GAP)),
                )
                .child(usage_cell(row, narrow, &now, mono.as_ref(), palette));
            if let Some(harness) = harness_cell(row, model, mono.as_ref(), palette) {
                line = line.child(harness);
            }
            line = line.child(band_end(
                end_spot, uses, buttons, *band, on, &page, why, out, palette, cx,
            ));
            bands = bands.child(
                shell
                    .when(off, |el| el.text_color(palette.faint))
                    .child(line),
            );
        }
        body = body.child(bands);
    }
    if !offers.is_empty() {
        // The heading: where the bands in use end and the kinds the yard can
        // bring in start, over bands of their own.
        body = body.child(
            div()
                .debug_selector(|| "providers not in use".to_string())
                .text_size(rems(TYPE_META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.faint)
                .child(NOT_IN_USE),
        );
        let mut bands = div().flex_none().flex().flex_col().gap_1p5();
        for offer in &offers {
            let word = offer.kind.kind.clone();
            let failed = failed_here(page.failed, &[offer.kind], None);
            let needs = !offer.needs.is_empty();
            counts.count(band_lamp(&offer.needs, failed, true));
            let focused = page.focused == Some(format!("offer {word}").as_str());
            let shell =
                band_shell(format!("providers offer {word}"), Tone::Spare, palette).map(|shell| {
                    match (failed || needs, focused) {
                        (true, _) => shell.border_color(failed_edge(palette)),
                        (false, true) => shell.border_color(palette.accent),
                        (false, false) => shell,
                    }
                });
            let mut end = vec![
                chip(
                    format!("providers chip {word}"),
                    label(offer.kind).to_string(),
                    false,
                    palette,
                )
                .into_any_element(),
            ];
            // Remove sign-in…, the one step of a kind no group runs, as a
            // button of its own, with its popover under it.
            let removes = acts
                .iter()
                .find(|band| band.key == format!("offer {word}"))
                .is_some_and(|band| band.holds(&word));
            if removes {
                let confirm = (page.confirm == Some(word.as_str()))
                    .then(|| confirm_panel(&word, label(offer.kind), palette, cx));
                let next = next(&word, ProviderStep::Remove, &cards);
                end.push(
                    kit_hang(
                        div().relative().flex_none().child(step_control(
                            &format!("{word} remove"),
                            &word,
                            &next,
                            "Remove sign-in\u{2026}".to_string(),
                            out,
                            palette,
                            cx,
                        )),
                        format!("providers offer {word} remove"),
                        page.spots,
                        confirm,
                    )
                    .into_any_element(),
                );
            }
            end.extend(offer.state.next.as_ref().map(|next| {
                step_control(
                    &word,
                    &word,
                    next,
                    next.step.label().to_string(),
                    out,
                    palette,
                    cx,
                )
                .into_any_element()
            }));
            let why = why_for(&[offer.kind], None, cx);
            bands = bands.child(
                shell.child(
                    face()
                        .gap_x_4()
                        .child(offer_cell(offer, failed, narrow, known, &now, palette))
                        .child(offer_steps(offer, palette).flex_1())
                        .child(kit_hang(
                            div()
                                .relative()
                                .flex_none()
                                .ml_auto()
                                .flex()
                                .items_center()
                                .gap_2()
                                .children(end),
                            format!("providers offer {word} end"),
                            page.spots,
                            why,
                        )),
                ),
            );
        }
        body = body.child(bands);
    }
    if let Some(providers) = providers {
        let idle = idle(providers);
        if !idle.is_empty() {
            body = body.child(quiet("providers idle", idle_line(&idle), palette));
        }
        if providers.kinds.is_empty() {
            body = body.child(quiet(
                "providers none",
                "The yard names no harness kinds".to_string(),
                palette,
            ));
        }
    }
    (body, counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{LimitsKind, PausedGroup, ProviderName};

    fn kind(kind: &str, label: &str, maker: &str, in_use: bool) -> ProviderKind {
        ProviderKind {
            kind: kind.into(),
            label: label.into(),
            maker: maker.into(),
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
            unlisted: Vec::new(),
        }
    }

    /// What the model says a kind of an older yard lists.
    fn said(kind: &ProviderKind) -> ModelsSaid {
        ModelsSaid {
            names: kind.models.clone(),
            why: kind.models_unknown.clone(),
            earlier: kind.models_earlier.clone(),
            ..ModelsSaid::default()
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
        assert_eq!(step_lamp_state(false, false, true), Lamp::Failed);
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
        // and it goes on when they are paused.
        let crewed = ProviderKind {
            crew: vec![used("porter", "", "codex")],
            ..run_by("key", &["a"])
        };
        assert_eq!(menu_of(&crewed, &[]), [Off]);
        assert_eq!(menu_of(&crewed, &["a"]), [On, Remove]);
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
            run.maker = String::new();
            run.in_use = true;
            run.groups = vec![used(name, "", word)];
            run
        };
        let opencode = burning("a", "opencode", "claude");
        let spare = bringable(true, true, "ChatGPT");
        let providers = Providers {
            accounts: None,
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
                "Show its groups",
                "Ask its limits again",
                "Turn off claude",
                "Turn off opencode",
                "Sign in to claude again\u{2026}",
                "Sign in to opencode again\u{2026}",
                "Remove claude's sign-in\u{2026}",
            ]
        );
        assert_eq!(
            items(&acts[1], false, &[]),
            [
                (
                    "providers menu item block word codex groups".to_string(),
                    "Show its groups".to_string(),
                    false,
                    false
                ),
                (
                    "providers menu item block word codex limits".to_string(),
                    "Ask its limits again".to_string(),
                    false,
                    false
                ),
                (
                    "providers menu item codex sign_in".to_string(),
                    "Sign in again\u{2026}".to_string(),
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
                "in Decide \u{2192}".to_string(),
                true,
                false
            )
        );
        // Another step's card does not stand for it.
        assert_eq!(
            items(&acts[1], false, &[card("codex", "install", 7)])[2].1,
            "Sign in again\u{2026}"
        );
        // The words.
        assert_eq!(stayed("Codex", ProviderStep::Off), "Codex stayed on");
        assert_eq!(stayed("Kimi", ProviderStep::On), "Kimi stayed off");
        assert_eq!(
            stayed("Kimi", ProviderStep::Remove),
            "Kimi stayed signed in"
        );
        assert_eq!(remove_words("Kimi"), "Remove Kimi's sign-in\u{2026}");
        assert_eq!(remove_title("Kimi"), "Remove Kimi's sign-in?");
        assert_eq!(
            remove_question("Kimi"),
            "This deletes your key and signs Kimi out on the yard's machine. Accounts set by an env file stay."
        );
        // A band's lamp: red over all, hollow where off, green otherwise.
        assert_eq!(band_lamp(&[], true, true), Lamp::Failed);
        assert_eq!(band_lamp(&[], false, true), Lamp::Off);
        assert_eq!(band_lamp(&[], false, false), Lamp::Ok);

        // One harness can reach several providers. Each provider band turns
        // only the groups it counts; a crew-only band has no switch.
        let split = ProviderKind {
            kind: "opencode".into(),
            label: "opencode".into(),
            installed: Some(true),
            in_use: true,
            signed_in: "key".into(),
            groups: vec![
                used("builders", "", "zai"),
                used("reviewers", "", "deepseek"),
            ],
            crew: vec![used("yardmaster", "", "crew")],
            ..Default::default()
        };
        let split_providers = Providers {
            kinds: vec![split],
            ..Default::default()
        };
        let split_status = ProviderStatus {
            paused: vec![PausedGroup {
                group: "builders".into(),
                kind: "opencode".into(),
            }],
            ..Default::default()
        };
        let split_acts = band_acts(&split_providers, Some(&split_status));
        assert_eq!(
            split_acts[0].groups_for("opencode"),
            Some(["builders".into()].as_slice())
        );
        assert_eq!(split_acts[0].switch, Some(("opencode".into(), false)));
        assert_eq!(
            split_acts[1].groups_for("opencode"),
            Some(["reviewers".into()].as_slice())
        );
        assert_eq!(split_acts[1].switch, Some(("opencode".into(), true)));
        assert!(split_acts[2].groups.is_empty() && split_acts[2].switch.is_none());
        let failed_groups = ["builders".to_string()];
        let failed = Some((
            "opencode",
            ProviderStep::Off,
            failed_groups.as_slice(),
            "group builders: not found",
        ));
        let split_kind = [&split_providers.kinds[0]];
        assert!(failed_here(failed, &split_kind, Some(&split_acts[0])));
        assert!(!failed_here(failed, &split_kind, Some(&split_acts[1])));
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
            "subscription or key"
        );
        assert_eq!(
            ways_words(&ways(&[
                "Claude subscription",
                "Anthropic Console (API usage billing)"
            ])),
            "subscription"
        );
        assert_eq!(ways_words(&ways(&["API key"])), "key");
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
            accounts: None,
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
            accounts: None,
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
            accounts: None,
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
            accounts: None,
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
        assert_eq!(models_tip(&claude, &said(&claude)), (listed.clone(), None));
        claude.models_earlier = "list timed out".into();
        assert_eq!(
            models_tip(&claude, &said(&claude)),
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
            models_tip(&claude, &said(&claude)),
            (
                "Claude Code: not listed (claude: not signed in)".to_string(),
                None
            )
        );
        // Listed, and none: said as that.
        claude.models_unknown.clear();
        assert_eq!(
            models_tip(&claude, &said(&claude)),
            ("Claude Code: none listed".to_string(), None)
        );
        // A yard that keeps lists names them, or says that none was read yet
        // or that one login's has none.
        let unread = ModelsSaid {
            unread: true,
            ..ModelsSaid::default()
        };
        assert_eq!(
            models_tip(&claude, &unread),
            ("Claude Code: models not read yet".to_string(), None)
        );
        let some = ModelsSaid {
            names: vec!["Opus".into()],
            why: "not signed in".into(),
            ..ModelsSaid::default()
        };
        assert_eq!(
            models_tip(&claude, &some),
            (
                "Claude Code: Opus".to_string(),
                Some("not listed for every login: not signed in".into())
            )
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
            accounts: None,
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
            "no source of this yard reads Codex's limits"
        );
        // A yard that sent no label is named by the kind.
        assert_eq!(
            no_usage_line(&kind("agy", "", "", true)),
            "no source of this yard reads agy's limits"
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

        // When the yard last told: how long ago, for a quiet provider as for
        // a busy one, and nothing for a time it cannot read.
        assert_eq!(as_of_line("2026-10-08T11:55:00Z", &now), "as of 5m ago");
        assert_eq!(as_of_line("2026-10-08T11:59:40Z", &now), "as of now");
        assert_eq!(as_of_line("2026-10-08T07:00:00Z", &now), "as of 5h ago");
        assert_eq!(as_of_line("2026-10-05T12:00:00Z", &now), "as of 3d ago");
        assert_eq!(as_of_line("", &now), "");
        assert_eq!(as_of_line("long ago", &now), "");
    }

    /// Each cause says its own words under the name of its row: a sign-in
    /// lost by the kind's label, how long ago and whose session it was, a
    /// window used up by its label and until when, and a kind that lists no
    /// models by its label.
    #[test]
    fn each_cause_of_needing_the_person_says_its_own_words() {
        let now = noon();
        let providers = Providers {
            accounts: None,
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
        let silent_need = || Need::ModelsUnknown {
            kind: &silent,
            why: "list timed out".into(),
        };
        assert_eq!(
            words(silent_need()),
            "opencode lists no models: list timed out"
        );

        // The rows are keyed by what they are about: the old rows by their
        // kind, as before.
        assert_eq!(need_key(&silent_need()), "opencode");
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
        assert_eq!(need_head(&silent_need(), &providers), "opencode");
        // Under the name a cause stands a line for each of its parts, none
        // wrapped; gpui's `truncate()` ends a long part where the block ends.
        assert_eq!(
            cause_parts("Claude Code sign-in lost 2h ago \u{b7} crew shaper"),
            ["Claude Code sign-in lost 2h ago", "crew shaper"]
        );
        assert_eq!(
            cause_parts("5h used up until 16:08"),
            ["5h used up until 16:08"]
        );
        let long = "a very long cause ".repeat(4);
        assert_eq!(cause_parts(&long), [long]);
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
            accounts: None,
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
            Need::ModelsUnknown {
                kind: silent,
                why: "no lister".into(),
            },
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
        assert_eq!(band_lamp(&[&needing[6]], false, false), Lamp::Next);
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
    /// and not all are. The crew of its kinds are told by the same rule.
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
            accounts: None,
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

        // Turned off, a kind's crew of the band go on, each named.
        let blocks = blocks(&providers);
        let goes_on =
            |block: usize, kind: usize| crew_goes_on(&blocks[block], &providers.kinds[kind]);
        assert_eq!(
            goes_on(1, 1).as_deref(),
            Some("off \u{b7} lampman still runs on it")
        );
        assert_eq!(
            goes_on(0, 0).as_deref(),
            Some("off \u{b7} c0, c1, c2 still run on it")
        );
        assert_eq!(goes_on(0, 1), None);
        assert_eq!(goes_on(0, 2), None);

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
        let read = Ledger {
            head: "Anthropic",
            block: None,
            needs: Vec::new(),
            limits: vec![&told],
            unread: Vec::new(),
            extras: Vec::new(),
        };
        assert_eq!(read.told(&now), as_of_line(&told.at, &now));
        assert!(!read.told(&now).is_empty());
    }

    /// A login is named in words: the machine's own, a group's own key
    /// (whatever its hash), and a word the yard has no other name for as it
    /// came. No hash is shown.
    #[test]
    fn a_login_is_named_in_words_and_never_by_its_hash() {
        assert_eq!(login_words("ambient"), "this machine's login");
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
    /// and the windows' cell holds three of them and their 18 pixel gaps.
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
        assert_eq!(WINDOWS_CELL, 3. * WINDOW_CELL + 2. * 18. / 16.);
    }
}
