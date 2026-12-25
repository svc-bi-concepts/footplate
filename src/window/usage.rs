//! How far the yard's LLM providers are used, at the rail's foot in every
//! view: from the `ProviderStatus` the Yard view's Providers page reads, so
//! it stands for the operator's window alone, and from the providers
//! themselves, which `sync_usage` has the yard ask (`Limits`), since what the
//! yard's store holds can be a day old. `rail_usage` is one group of rings, a
//! ring for each of up to three providers, filled by its window used furthest
//! (`usage_meters`); under the pointer it names each of them, and a press
//! floats a panel at the rail's right (`agents::kit_hang_beside`). Every
//! provider in it says the same things in the same places: its plan and how
//! new its numbers are, whose login it is and who works on it, and its
//! windows, each with its bar as the ring is drawn, the pace's tick, the
//! percent and what the provider says of its pace and reset (`window_note`).
//! A login that a newer read failed of keeps its numbers, drawn fainter and
//! with why, and its ring too. Each login has a card, also where two say the
//! same: the yard tells of no account behind them. The yard's own login is
//! signed in to from its card (`sign_in_from_usage`), which has the yard file
//! its card in Decide and types nothing here. The rows, the rings' shares and
//! their arcs are plain functions, tested with no screen.

use std::fmt::Display;
use std::time::Duration;

use chrono::{DateTime, TimeZone};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px, relative, rems,
};

use gpui_kit::component::Disableable as _;

use super::Footplate;
use super::agents::{EDIT_TALL, kit_hang_beside, popped};
use super::metrics::{
    CONTROL_ROW_H, RADIUS_CONTROL, RAIL, RAIL_FILL_X, RAIL_FILL_Y, RAIL_RING, RAIL_RINGS,
    RAIL_RINGS_GAP,
};
use super::providers::{
    NEWER_FAILED, OPEN_IN_DECIDE, WindowRow, age_line, can_sign_in, is_old, kept_ink, login_named,
    login_words, next, provider_label, window_row,
};
use super::ui::{button_bezel, button_plain, in_row, text_measured, tip_of, tip_words, tipped_row};
use super::words::capital;
use super::yard::YardEntry;
use crate::api::{ProviderKind, ProviderLimits, ProviderStatus, Providers};
use crate::model::{AMBIENT, Model, ProviderStep, StepCard, why_failed};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_META};

/// The panel's width at the usual text size, in pixels: it grows with the
/// words in it.
const USAGE_WIDE: f32 = 340.;
const RAIL_SPOT: &str = "rail usage";
/// A provider's logo, in rems.
const LOGO: f32 = 14. / 16.;
/// A window's bar in the panel, in pixels.
const METER_HIGH: f32 = 4.;
/// The room a window's percent has after its bar, so the bars end together.
const AMOUNT_WIDE: f32 = 3.5;
/// What stands for a provider whose read failed.
const NOT_READ: &str = "usage not read";
/// The same as a line of its own begins, before why.
const NOT_READ_WHY: &str = "Usage not read";
/// How old the providers' own numbers get before the yard asks them again:
/// while the panel is open, and while only the rings show. The yard asks a
/// provider at most once a minute.
const FRESH_OPEN: Duration = Duration::from_secs(60);
const FRESH_RINGS: Duration = Duration::from_secs(10 * 60);
/// How many who work on a login its card names.
const NAMED: usize = 3;

/// How a provider's card signs the yard in to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SignIn {
    /// The harness kind the yard signs in.
    pub kind: String,
    /// `SignInAgain` where it is signed in, or was until the sign-in was lost.
    pub step: ProviderStep,
    /// Why the provider needs it, or empty where it works as it is.
    pub needed: &'static str,
    /// The card of it that waits in Decide.
    pub card: Option<(String, u64)>,
}

/// One provider's usage under one login, as the panel says it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UsageOf {
    /// The provider by its maker's label, with the login where the yard
    /// told several of the provider.
    pub label: String,
    pub plan: String,
    /// How old its numbers are ([`age_line`]), or empty.
    pub age: String,
    /// Whether they are to say so wherever they stand ([`is_old`]), and
    /// whether they were kept since a newer read failed.
    pub old: bool,
    pub kept: bool,
    /// Why the read failed, in the yard's words; empty for an answer.
    pub unread: String,
    pub windows: Vec<WindowRow>,
    /// For each of `windows`, the one model it counts for; empty for a
    /// window every model draws from. A model's windows stand under its
    /// name in the panel, their labels without it.
    pub models: Vec<String>,
    /// The provider's word, which its logo is drawn by ([`provider_logo`]).
    pub word: String,
    /// The maker's label alone.
    pub name: String,
    /// Whose login it is, and the groups and crew that work on it, where
    /// they are known.
    pub login: String,
    pub users: Vec<String>,
    /// How the yard signs in to it; none for a group's own login, which is
    /// in the group's env file.
    pub sign_in: Option<SignIn>,
    /// The kind of account the plan is, as a tag: `Max 20x`, `Team`,
    /// `Personal` ([`account_tag`]); empty where the yard told no plan.
    pub account: String,
}

/// A plan as the kind of account it is, in a word or two: the tier the plan
/// names (`max/default_claude_max_20x` is `Max 20x`, `Individual` is
/// `Personal`), so that two logins of one provider are told apart by what
/// they are. A plan that names no tier known here stands as it came.
pub(crate) fn account_tag(plan: &str) -> String {
    let lower = plan.trim().to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '+'))
        .filter(|word| !word.is_empty())
        .collect();
    let has = |word: &str| words.contains(&word);
    // A multiple of the plain tier, as `20x`.
    let times = words.iter().find(|word| {
        word.len() > 1 && word.ends_with('x') && word[..word.len() - 1].parse::<u32>().is_ok()
    });
    let tier = [
        ("enterprise", "Enterprise"),
        ("team", "Team"),
        ("teams", "Team"),
        ("business", "Business"),
        ("edu", "Edu"),
        ("max", "Max"),
        ("ultra", "Ultra"),
        ("pro+", "Pro+"),
        ("prolite", "Pro Lite"),
        ("pro", "Pro"),
        ("plus", "Plus"),
        ("individual", "Personal"),
        ("personal", "Personal"),
        ("free", "Free"),
    ]
    .into_iter()
    .find(|(word, _)| has(word))
    .map(|(_, tier)| tier);
    match (tier, times) {
        (Some(tier), Some(times)) => format!("{tier} {times}"),
        (Some(tier), None) => tier.to_string(),
        (None, _) => plan.trim().to_string(),
    }
}

/// A provider's logo by its word, or its maker's: the mark's SVG, one path
/// drawn in the text's colour. `assets/providers/README.md` says where each
/// is from. None for a provider with no mark here.
pub(crate) fn provider_logo(word: &str) -> Option<&'static [u8]> {
    let logo: &'static [u8] = match word.trim().to_lowercase().as_str() {
        "claude" | "anthropic" => include_bytes!("../../assets/providers/claude.svg"),
        "codex" | "openai" | "chatgpt" => include_bytes!("../../assets/providers/codex.svg"),
        "kimi" | "moonshot" => include_bytes!("../../assets/providers/kimi.svg"),
        "agy" | "google" | "antigravity" => include_bytes!("../../assets/providers/agy.svg"),
        "gemini" => include_bytes!("../../assets/providers/gemini.svg"),
        "copilot" | "github" => include_bytes!("../../assets/providers/copilot.svg"),
        "muse" | "meta" => include_bytes!("../../assets/providers/muse.svg"),
        "grok" | "xai" => include_bytes!("../../assets/providers/grok.svg"),
        _ => return None,
    };
    Some(logo)
}

/// A provider's logo at `size` rems in `color`, where it has one.
fn logo(word: &str, size: f32, color: gpui::Rgba) -> Option<gpui::Svg> {
    provider_logo(word).map(|bytes| {
        gpui::svg()
            .data(bytes)
            .flex_none()
            .size(rems(size))
            .text_color(color)
    })
}

/// A window's label under its model's name, which it needs no more: `Weekly`
/// for `Weekly Fable`. A label that is the model's name alone stands.
fn without_model(label: &str, model: &str) -> String {
    let left: Vec<&str> = (label.split_whitespace())
        .filter(|word| !(model.split_whitespace()).any(|named| named.eq_ignore_ascii_case(word)))
        .collect();
    match left.is_empty() {
        true => label.trim().to_string(),
        false => left.join(" "),
    }
}

/// The provider word `kind` is read by: the one its source names, or the
/// first its groups and crew burn, or the kind itself.
fn word_of<'a>(kind: &'a ProviderKind, status: &'a ProviderStatus) -> &'a str {
    let read = (status.kinds.iter())
        .find(|read| read.kind == kind.kind)
        .map(|read| read.provider.as_str());
    let burnt = (kind.groups.iter().chain(&kind.crew)).map(|used| used.provider.as_str());
    (read.into_iter().chain(burnt))
        .find(|word| !word.is_empty())
        .unwrap_or(&kind.kind)
}

/// The groups and the crew that work on `word` under the yard's own login:
/// each but the groups of `own`, which have theirs.
fn users_of(
    word: &str,
    own: &[&String],
    status: &ProviderStatus,
    providers: &Providers,
) -> Vec<String> {
    let mut named: Vec<String> = Vec::new();
    for kind in providers.kinds.iter().filter(|kind| kind.in_use) {
        for used in kind.groups.iter().chain(&kind.crew) {
            let burns = match used.provider.as_str() {
                "" => word_of(kind, status),
                burns => burns,
            };
            if burns == word && !own.contains(&&used.name) && !named.contains(&used.name) {
                named.push(used.name.clone());
            }
        }
    }
    named
}

/// How the yard signs in to `word`: by the kind that needs it, else by the
/// first it can sign in.
fn sign_in_of(
    word: &str,
    status: &ProviderStatus,
    providers: &Providers,
    cards: &[StepCard],
) -> Option<SignIn> {
    let kinds = (providers.kinds.iter())
        .filter(|kind| kind.in_use && can_sign_in(kind) && word_of(kind, status) == word);
    let mut ways: Vec<SignIn> = kinds
        .map(|kind| {
            let lost = status.signed_out.iter().any(|out| out.kind == kind.kind);
            let (step, needed) = match (lost, kind.signed_in.is_empty()) {
                (true, _) => (ProviderStep::SignInAgain, "Sign-in lost"),
                (false, true) => (ProviderStep::SignIn, "Not signed in"),
                (false, false) => (ProviderStep::SignInAgain, ""),
            };
            SignIn {
                kind: kind.kind.clone(),
                step,
                needed,
                card: next(&kind.kind, step, cards).card,
            }
        })
        .collect();
    let at = (ways.iter().position(|way| !way.needed.is_empty())).unwrap_or(0);
    (at < ways.len()).then(|| ways.swap_remove(at))
}

/// The panel's rows, in the yard's order: each answer of the status that
/// has a window to show or that failed, and then each provider in use that
/// told of nothing since it is not signed in.
pub(crate) fn usage_rows<Tz: TimeZone>(
    status: &ProviderStatus,
    providers: Option<&Providers>,
    cards: &[StepCard],
    now: &DateTime<Tz>,
) -> Vec<UsageOf>
where
    Tz::Offset: Display,
{
    let own = |word: &str| -> Vec<&String> {
        (status.limits.iter())
            .filter(|limits| limits.provider == word)
            .flat_map(|limits| &limits.groups)
            .collect()
    };
    let users = |word: &str| {
        providers.map_or_else(Vec::new, |known| users_of(word, &own(word), status, known))
    };
    let all: Vec<&ProviderLimits> = status.limits.iter().collect();
    let ambient = |limits: &ProviderLimits| matches!(limits.login.as_str(), "" | AMBIENT);
    let sign_in = |word: &str| providers.and_then(|known| sign_in_of(word, status, known, cards));
    let mut rows: Vec<UsageOf> = status
        .limits
        .iter()
        // A source may tell of what is no LLM provider (the machine's own
        // load and disk): only what a harness kind burns has a row, where
        // the yard names the kinds at all.
        .filter(|limits| {
            status.kinds.is_empty()
                || status
                    .kinds
                    .iter()
                    .any(|kind| kind.provider == limits.provider)
        })
        .filter_map(|limits| {
            let (windows, models): (Vec<WindowRow>, Vec<String>) = limits
                .windows
                .iter()
                .map(|window| {
                    let model = window.model.trim().to_string();
                    let mut row = window_row(window, now);
                    if !model.is_empty() && !window.label.trim().is_empty() {
                        row.label = without_model(&window.label, &model);
                    }
                    row.label = capital(&row.label);
                    (row, model)
                })
                .filter(|(row, _)| {
                    !(row.label.is_empty() && row.percent.is_none() && row.reset.is_empty())
                })
                .unzip();
            let unread = limits.unknown.trim().to_string();
            if windows.is_empty() && unread.is_empty() {
                return None;
            }
            let word = limits.provider.as_str();
            let name = providers.map_or(word, |known| provider_label(known, word));
            Some(UsageOf {
                label: name.to_string(),
                plan: limits.plan.clone(),
                age: age_line(limits, now),
                old: is_old(limits, now),
                kept: limits.is_kept(),
                unread,
                windows,
                models,
                word: word.to_string(),
                name: name.to_string(),
                // Its groups are named beside it, as who works on it.
                login: match limits.groups.is_empty() {
                    true => login_named(limits, &all),
                    false => login_words(&limits.login).to_string(),
                },
                users: match ambient(limits) {
                    true => users(word),
                    false => limits.groups.clone(),
                },
                sign_in: ambient(limits).then(|| sign_in(word)).flatten(),
                account: account_tag(&limits.plan),
            })
        })
        .collect();
    // Two logins that say the same are two: nothing the yard tells says that
    // one account is behind both.
    for at in 0..rows.len() {
        if (rows.iter())
            .filter(|row| row.word == rows[at].word)
            .count()
            > 1
        {
            let row = &rows[at];
            let whose = match row.sign_in.is_none() && !row.users.is_empty() {
                true => format!("({})", row.users.join(", ")),
                false => row.login.clone(),
            };
            rows[at].label = format!("{} {whose}", rows[at].name);
        }
    }
    // What is used and not signed in tells of no usage at all.
    let Some(known) = providers else {
        return rows;
    };
    for kind in known.kinds.iter().filter(|kind| kind.in_use) {
        let word = word_of(kind, status);
        let told = (rows.iter()).any(|row| row.word == word && row.sign_in.is_some());
        let Some(way) = sign_in(word).filter(|way| !told && !way.needed.is_empty()) else {
            continue;
        };
        // Every group has a login of its own: the yard's is missed by none.
        let users = users(word);
        if users.is_empty() {
            continue;
        }
        let name = match provider_label(known, word) {
            same if same == word && !kind.provider.is_empty() => kind.provider.as_str(),
            label => label,
        };
        rows.push(UsageOf {
            label: name.to_string(),
            plan: String::new(),
            age: String::new(),
            old: false,
            kept: false,
            unread: String::new(),
            windows: Vec::new(),
            models: Vec::new(),
            word: word.to_string(),
            name: name.to_string(),
            login: login_words(AMBIENT).to_string(),
            users,
            sign_in: Some(way),
            account: String::new(),
        });
    }
    rows
}

/// How many providers have a ring at the most.
pub(crate) const METERS: usize = 3;

/// One provider's ring at the rail's foot: whose it is, how full it is (by
/// the window used furthest), whether that window is used up, and what it
/// says under the pointer.
#[derive(Debug, PartialEq)]
pub(crate) struct Meter {
    /// Which of the panel's rows it is of.
    pub row: usize,
    /// The percent's digits, which stand inside the ring where it is alone;
    /// empty where the provider says none.
    pub number: String,
    pub filled: f32,
    pub used_up: bool,
    /// `Claude · 5h 62%, resets 14:30`, with `over pace` where it is, and
    /// how old it is once it is old.
    pub tip: String,
    /// How old the numbers are where `tip` does not say it, or empty.
    pub age: String,
    /// The numbers were kept since a newer read failed.
    pub kept: bool,
}

/// The rings from the outermost in, and how many providers have none: the
/// [`METERS`] used furthest at the most (one used up before any other). The
/// rings are told apart by their place alone, so the first three of the yard's
/// order keep theirs, and one that comes in from after them takes the place of
/// the one it left out: no provider that stays has another ring for it.
pub(crate) fn usage_meters(rows: &[UsageOf]) -> (Vec<Meter>, usize) {
    fn peak(row: &UsageOf) -> Option<(&WindowRow, &String)> {
        row.windows
            .iter()
            .zip(&row.models)
            .filter(|(window, _)| window.used_up || window.percent.is_some())
            .max_by_key(|(window, _)| (window.used_up, window.percent))
    }
    let mut ranked: Vec<usize> = (0..rows.len()).collect();
    ranked.sort_by_key(|&at| {
        std::cmp::Reverse(peak(&rows[at]).map(|(window, _)| (window.used_up, window.percent)))
    });
    ranked.truncate(METERS);
    ranked.sort();
    let mut late = ranked.iter().copied().filter(|&at| at >= METERS);
    let meters: Vec<Meter> = (0..ranked.len())
        .filter_map(|place| match ranked.contains(&place) {
            true => Some(place),
            false => late.next(),
        })
        .map(|at| {
            let row = &rows[at];
            let Some((window, model)) = peak(row) else {
                return Meter {
                    row: at,
                    number: String::new(),
                    filled: 0.,
                    used_up: false,
                    tip: match (&row.sign_in, row.unread.is_empty()) {
                        (Some(way), _) if !way.needed.is_empty() => {
                            format!("{} · {}", row.label, way.needed.to_lowercase())
                        }
                        (_, false) => format!("{} · {NOT_READ}", row.label),
                        (_, true) => row.label.clone(),
                    },
                    age: row.age.clone(),
                    kept: row.kept,
                };
            };
            let label = format!("{} {model}", window.label);
            let mut tip = format!("{} · {} {}", row.label, label.trim(), window.amount());
            if window.over() && !window.used_up {
                tip.push_str(", over pace");
            }
            let reset = window_note(window).1;
            if !reset.is_empty() {
                tip = format!("{tip}, {reset}");
            }
            if row.kept {
                tip.push_str(", kept");
            }
            if row.old && !row.age.is_empty() {
                tip = format!("{tip}, {}", row.age);
            }
            Meter {
                row: at,
                number: match (window.used_up, window.percent) {
                    (true, _) => "100".to_string(),
                    (false, Some(percent)) => percent.to_string(),
                    (false, None) => String::new(),
                },
                filled: window.filled(),
                used_up: window.used_up,
                tip,
                age: match row.old {
                    true => String::new(),
                    false => row.age.clone(),
                },
                kept: row.kept,
            }
        })
        .collect();
    let more = rows.len() - meters.len();
    (meters, more)
}

/// What the tip calls each of `count` rings, from the outermost in: they are
/// drawn alike, so the words say which is whose. One alone needs no name.
fn ring_places(count: usize) -> &'static [&'static str] {
    match count {
        0 | 1 => &[],
        2 => &["Outer", "Inner"],
        _ => &["Outer", "Middle", "Inner"],
    }
}

/// Where the middle of ring `at`'s stroke runs, from the rings' centre, in
/// pixels: the outermost is 0.
fn ring_radius(at: usize) -> f32 {
    RAIL_RINGS / 2. - RAIL_RING / 2. - at as f32 * (RAIL_RING + RAIL_RINGS_GAP)
}

/// The arc a ring of `radius` is filled by, as shares of a turn from the top
/// clockwise, less the round ends the stroke puts on it, so that what is seen
/// is `filled` and no more. The least there is to see is a dot. None where
/// nothing is used, and the whole turn, which has no ends, where all is.
fn ring_arc(filled: f32, radius: f32) -> Option<(f32, f32)> {
    if filled <= 0. {
        return None;
    }
    if filled >= 1. {
        return Some((0., 1.));
    }
    let end = RAIL_RING / 2. / (radius * std::f32::consts::TAU);
    Some((end, (filled - end).max(end + 0.001)))
}

/// What a window's row says beside its bar: of its pace (`pace 40%`,
/// `over pace of 40%`, `used up`), of its reset (`resets 14:30`, or `until 14:30`
/// while it is used up), and whether it is a warning. Each is empty where
/// the provider does not say.
pub(crate) fn window_note(window: &WindowRow) -> (String, String, bool) {
    if window.used_up {
        // `reset` already says `until 14:30` while it is used up.
        return ("used up".to_string(), window.reset.clone(), true);
    }
    let pace = match (window.over(), window.target) {
        (true, Some(target)) => format!("over pace of {target}%"),
        (_, Some(target)) => format!("pace {target}%"),
        (_, None) => String::new(),
    };
    let reset = match window.reset.is_empty() {
        true => String::new(),
        false => format!("resets {}", window.reset),
    };
    (pace, reset, false)
}

/// One window in the panel: its label and what it says of its pace, with
/// its reset at the right ([`window_note`]), over a bar the panel's width with
/// the pace's tick and the percent after it. The fill is quiet over the
/// strong edge's colour, and in the warning's once the window is used up, as the
/// ring is, and fainter where the numbers were `kept`, as is the percent.
fn usage_window(
    window: &WindowRow,
    kept: bool,
    selector: String,
    mono: Option<&gpui::SharedString>,
    palette: Palette,
) -> Div {
    let (pace, reset, warn) = window_note(window);
    let said = match (window.used_up, window.over()) {
        (true, _) => palette.warn,
        (false, true) => palette.text,
        (false, false) => palette.faint,
    };
    let fill = kept_ink(used_ink(window.used_up, palette), kept);
    let (bar_at, reset_at) = (format!("{selector} bar"), format!("{selector} reset"));
    let fill_at = format!("{selector} filled");
    let has_bar = window.used_up || window.percent.is_some();
    div()
        .debug_selector(move || selector.clone())
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap_2()
                .text_size(rems(TYPE_META))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .overflow_hidden()
                        .child(window.label.clone()),
                )
                .children((!pace.is_empty()).then(|| {
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(said)
                        .child(pace)
                }))
                .child(div().flex_1())
                // The reset stands in the ink: when the window comes back
                // is what the person plans by.
                .children((!reset.is_empty()).then(|| {
                    div()
                        .debug_selector(move || reset_at.clone())
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(if warn { palette.warn } else { palette.text })
                        .child(reset)
                })),
        )
        .children(has_bar.then(|| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .debug_selector(move || bar_at.clone())
                        .relative()
                        .flex_1()
                        .h(px(METER_HIGH))
                        .rounded(px(METER_HIGH / 2.))
                        .bg(palette.strong)
                        .child(
                            div()
                                .debug_selector(move || fill_at.clone())
                                .h_full()
                                .rounded(px(METER_HIGH / 2.))
                                .bg(fill)
                                .w(relative(window.filled())),
                        )
                        .children(window.target.map(|target| {
                            div()
                                .absolute()
                                .top(px(-2.))
                                .h(px(METER_HIGH + 4.))
                                .w(px(2.))
                                .rounded(px(1.))
                                .left(relative(target as f32 / 100.))
                                .ml(px(-1.))
                                .bg(palette.text)
                        })),
                )
                .child(
                    div()
                        .flex_none()
                        .w(rems(AMOUNT_WIDE))
                        .flex()
                        .justify_end()
                        .whitespace_nowrap()
                        .text_size(rems(TYPE_META))
                        .when(kept, |el| el.text_color(palette.faint))
                        .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                        .child(match window.percent {
                            Some(percent) => format!("{percent}%"),
                            // That it is used up the note over it says.
                            None => String::new(),
                        }),
                )
        }))
}

/// What says how far a window is used, a ring and a bar alike: quiet, and in
/// the warning's colour once it is used up. Whose it is its place says.
fn used_ink(used_up: bool, palette: Palette) -> gpui::Rgba {
    match used_up {
        true => palette.warn,
        false => palette.faint,
    }
}

/// Ring `at` of the rings at the rail's foot: `filled` of the way round (0 to
/// 1), clockwise from the top, in `color` over a track in the strong edge's,
/// which shows on the tile's fill too and is as faint as `color` is.
fn ring(at: usize, filled: f32, color: gpui::Rgba, palette: Palette) -> Div {
    let radius = ring_radius(at);
    let track = gpui::Rgba {
        a: color.a,
        ..palette.strong
    };
    div()
        .debug_selector(move || format!("rail usage ring {at}"))
        .absolute()
        .inset(px(RAIL_RINGS / 2. - RAIL_RING / 2. - radius))
        .child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let c = bounds.center();
                    let point = |turn: f32| {
                        let a = turn * std::f32::consts::TAU;
                        gpui::point(c.x + px(radius * a.sin()), c.y - px(radius * a.cos()))
                    };
                    let radii = gpui::point(px(radius), px(radius));
                    // Drawn as arcs of under half a turn, which have one way
                    // round.
                    let arc = |(from, to): (f32, f32), color: gpui::Rgba, window: &mut Window| {
                        let mut path = gpui::PathBuilder::stroke(px(RAIL_RING));
                        path.style = gpui::PathStyle::Stroke(gpui::StrokeOptions {
                            line_width: RAIL_RING,
                            line_cap: match to - from < 1. {
                                true => gpui::LineCap::Round,
                                false => gpui::LineCap::Butt,
                            },
                            ..Default::default()
                        });
                        path.move_to(point(from));
                        let steps = ((to - from) * 3.).ceil().max(1.) as usize;
                        for step in 1..=steps {
                            let turn = from + (to - from) * step as f32 / steps as f32;
                            path.arc_to(radii, px(0.), false, true, point(turn));
                        }
                        if let Ok(path) = path.build() {
                            window.paint_path(path, color);
                        }
                    };
                    arc((0., 1.), track, window);
                    if let Some(span) = ring_arc(filled, radius) {
                        arc(span, color, window);
                    }
                },
            )
            .size_full(),
        )
}

impl Footplate {
    /// Whether the usage panel is in view, for Esc to shut and a page's web
    /// view to give way to: the rings it floats from stand drawn.
    pub(crate) fn usage_shown(&self) -> bool {
        self.usage_open && self.rail_told().is_some()
    }

    /// Has the yard ask the providers how far they are used, where what they
    /// last said has aged: the store the rings are drawn from is written as a
    /// share moves and not as it is read. Not for a window behind another.
    pub(crate) fn sync_usage(&mut self, cx: &mut Context<Self>) {
        let told = self.model.as_ref().is_some_and(Model::limits_told);
        if !self.front || self.down.is_some() || self.first_run.is_some() || !told {
            self.usage_again = None;
            return;
        }
        let age = match self.usage_shown() {
            true => FRESH_OPEN,
            false => FRESH_RINGS,
        };
        // The shot of kept numbers has its read that fails follow at once.
        #[cfg(debug_assertions)]
        let age = match std::env::var("FOOTPLATE_SHOT") {
            Ok(shot)
                if shot.ends_with("usage-kept")
                    && (self.model.as_ref().and_then(Model::provider_status))
                        .is_some_and(|s| !s.limits.iter().any(ProviderLimits::is_kept)) =>
            {
                Duration::from_secs(1)
            }
            _ => age,
        };
        if (self.model.as_ref()).is_some_and(|m| m.limits_older_than(age)) {
            self.change(cx, Model::ask_limits);
        }
        // A window that nothing else draws again comes back here by itself,
        // as what was said last is that old.
        if self.usage_again.as_ref().is_none_or(|(of, _)| *of != age) {
            let due = (self.model.as_ref()).map_or(age, |m| m.limits_due_in(age));
            let again = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(due).await;
                this.update(cx, |this, cx| {
                    this.usage_again = None;
                    cx.notify();
                })
                .ok();
            });
            self.usage_again = Some((age, again));
        }
    }

    /// The panel's Sign In: the yard files its card of `step`, which opens in
    /// Decide and leads the login from there.
    pub(super) fn sign_in_from_usage(
        &mut self,
        kind: &str,
        step: ProviderStep,
        cx: &mut Context<Self>,
    ) {
        if (self.model.as_ref()).is_none_or(|m| m.provider_step_out().is_some()) {
            return;
        }
        self.next_provider_act();
        self.usage_asked = Some(kind.to_string());
        self.change(cx, |m| m.provider_step(kind, step));
        cx.notify();
    }

    /// The open yard's providers for the rings at the rail's foot: none in
    /// the first run, nor where no window of any of them has a percent and
    /// none is to be signed in to.
    fn rail_told(&self) -> Option<Vec<UsageOf>> {
        let model = self.model.as_ref().filter(|_| self.first_run.is_none())?;
        let now = chrono::Local::now();
        let (status, cards) = (model.provider_status()?, model.step_cards());
        let rows = usage_rows(status, model.providers(), &cards, &now);
        let told = |row: &UsageOf| {
            (row.windows.iter()).any(|window| window.used_up || window.percent.is_some())
                || (row.sign_in.iter()).any(|way| !way.needed.is_empty())
        };
        rows.iter().any(told).then_some(rows)
    }

    /// How far the providers are used, at the rail's foot in every view: a
    /// ring for each of up to three, one inside another ([`usage_meters`]),
    /// one control that floats the panel at the rail's right and says under
    /// the pointer whose each ring is. Where one provider is told of alone,
    /// its percent stands inside the ring. It is `tile_h` high, as each tile
    /// of the rail is in this window. While the yard is away, which `live`
    /// says it is not, the rings are what it last told, dimmed, and so is one
    /// whose numbers were kept since a newer read failed.
    pub(crate) fn rail_usage(
        &self,
        tile_h: f32,
        live: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let rows = self.rail_told()?;
        let (meters, more) = usage_meters(&rows);
        let open = self.usage_open;
        let mut said = Vec::new();
        let mut rings = div()
            .debug_selector(|| "rail usage rings".to_string())
            .relative()
            .flex_none()
            .size(px(RAIL_RINGS));
        if let [alone] = meters.as_slice() {
            rings = rings.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(match live && !alone.kept {
                        true => palette.text,
                        false => palette.disabled,
                    })
                    .child(alone.number.clone()),
            );
        }
        let places = ring_places(meters.len());
        for (at, meter) in meters.into_iter().enumerate() {
            let drawn = kept_ink(used_ink(meter.used_up, palette), !live || meter.kept);
            rings = rings.child(ring(at, meter.filled, drawn, palette));
            let words = match live || meter.age.is_empty() {
                true => meter.tip,
                false => format!("{}, {}", meter.tip, meter.age),
            };
            said.push(match places.get(at) {
                Some(place) => format!("{place}: {words}").into(),
                None => words.into(),
            });
        }
        let fill = div()
            .id("fill")
            .debug_selector(|| "rail usage fill".to_string())
            .w_full()
            .h(px(tile_h - 2. * RAIL_FILL_Y))
            .rounded(px(RADIUS_CONTROL))
            .flex()
            .items_center()
            .justify_center()
            .when(open, |el| el.bg(palette.open))
            .group_hover(RAIL_SPOT, |el| el.bg(palette.under_pointer(open)))
            .group_active(RAIL_SPOT, |el| el.bg(palette.open))
            .child(rings);
        let tip = tip_of("Provider Usage", None).rows(said);
        let tip = match more {
            0 => tip,
            more => tip.help(format!("And {more} more")),
        };
        let group = div()
            .id(RAIL_SPOT)
            .debug_selector(|| RAIL_SPOT.to_string())
            .group(RAIL_SPOT)
            .w(px(RAIL))
            .px(px(RAIL_FILL_X))
            .py(px(RAIL_FILL_Y))
            .on_click(cx.listener(|this, _, _, cx| {
                this.usage_open = !this.usage_open;
                this.usage_asked = None;
                cx.notify();
            }))
            .child(fill);
        let group = tipped_row(group, RAIL_SPOT, tip);
        let panel = open.then(|| self.usage_panel(&rows, palette, cx));
        Some(kit_hang_beside(
            div().flex_none().child(group),
            RAIL_SPOT.to_string(),
            &self.panel_spots,
            panel,
        ))
    }

    /// The panel: a block for each provider under each login, its name, plan
    /// and how old its numbers are over its windows, then the way to the page.
    fn usage_panel(&self, rows: &[UsageOf], palette: Palette, cx: &mut Context<Self>) -> Div {
        let mono = select::mono(cx);
        let panel = div()
            .debug_selector(|| "usage panel".to_string())
            .occlude()
            .w(rems(USAGE_WIDE / 16.))
            .px_3()
            .py_2p5()
            .flex()
            .flex_col()
            .gap_3()
            // The rail's labels stand closer than the panel's words.
            .line_height(relative(select::LEADING))
            .text_size(rems(TYPE_BODY))
            .text_color(palette.text)
            .font_weight(FontWeight::NORMAL)
            .on_mouse_down_out(cx.listener(move |this, press: &MouseDownEvent, _, cx| {
                // The control it floats from shuts it by its own press.
                let own = this.panel_spots.spot(RAIL_SPOT);
                if own.is_some_and(|own| own.contains(&press.position)) {
                    return;
                }
                this.usage_open = false;
                cx.notify();
            }));
        // Wider than the words by what a plain button stands out of them, so
        // that its ground under the pointer is whole.
        let mut blocks = div()
            .id("blocks")
            .min_h_0()
            .mx_neg_2()
            .px_2()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4();
        for (at, row) in rows.iter().enumerate() {
            let mut windows = div().flex().flex_col().gap_2().min_w_0();
            // The windows every model draws from, then each model's own
            // under its name.
            let mut groups: Vec<&str> = vec![""];
            for model in &row.models {
                if !groups.contains(&model.as_str()) {
                    groups.push(model);
                }
            }
            for group in groups {
                if !group.is_empty() {
                    let named = group.to_string();
                    windows = windows.child(
                        div()
                            .debug_selector(move || format!("usage model {at} {named}"))
                            .mt_1()
                            .text_size(rems(TYPE_META))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(group.to_string()),
                    );
                }
                for (n, window) in row.windows.iter().enumerate() {
                    if row.models[n] != group {
                        continue;
                    }
                    windows = windows.child(usage_window(
                        window,
                        row.kept,
                        format!("usage window {at} {n}"),
                        mono.as_ref(),
                        palette,
                    ));
                }
            }
            blocks = blocks.child(
                div()
                    .debug_selector(move || format!("usage provider {at}"))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .children(logo(&row.word, LOGO, palette.text))
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(row.name.clone()),
                            )
                            .children((!row.account.is_empty()).then(|| {
                                // The plan whole, as the yard told it, is
                                // under the pointer.
                                let plan = format!("plan {}", row.plan.trim());
                                div()
                                    .id(("usage account", at))
                                    .debug_selector(move || format!("usage account {at}"))
                                    .flex_none()
                                    .text_size(rems(TYPE_META))
                                    .text_color(palette.faint)
                                    .whitespace_nowrap()
                                    .child(row.account.clone())
                                    .tooltip(tip_words(plan).build())
                            }))
                            .child(div().flex_1())
                            .children((!row.age.is_empty()).then(|| {
                                div()
                                    .debug_selector(move || format!("usage age {at}"))
                                    .flex_none()
                                    .text_size(rems(TYPE_META))
                                    .text_color(match row.old {
                                        true => palette.text,
                                        false => palette.faint,
                                    })
                                    .child(row.age.clone())
                            })),
                    )
                    .child(self.usage_login(at, row, palette, cx))
                    .children(self.usage_refused(row).map(|why| {
                        div()
                            .debug_selector(move || format!("usage refused {at}"))
                            .text_size(rems(TYPE_META))
                            .text_color(palette.warn)
                            .child(why)
                    }))
                    .children((row.kept || !row.unread.is_empty()).then(|| {
                        // Why, and the yard's own words of the failure whole
                        // under the pointer; of a read that failed for all
                        // the foot has them once.
                        let what = match row.kept {
                            true => format!("Kept, {NEWER_FAILED}"),
                            false => NOT_READ_WHY.to_string(),
                        };
                        let words = match row.unread.is_empty() {
                            true => what,
                            false => format!("{what}: {}", why_failed(&row.unread)),
                        };
                        let line = div()
                            .id(("usage unread", at))
                            .debug_selector(move || format!("usage unread {at}"))
                            .mb_1()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(text_measured(&format!("usage unread {at} words"), words));
                        match row.unread.is_empty() {
                            true => line,
                            false => tipped_row(
                                line,
                                &format!("usage unread {at}"),
                                tip_words(row.unread.clone()),
                            ),
                        }
                    }))
                    .child(windows),
            );
        }
        let providers = in_row(button_bezel("usage providers", "Open Providers"));
        let read = self.model.as_ref().and_then(|m| match m.limits_asking() {
            true => Some("Updating\u{2026}".to_string()),
            false => (m.limits_failed()).map(|why| format!("Usage could not be read: {why}")),
        });
        let panel = panel.child(blocks).child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .debug_selector(|| "usage read".to_string())
                        .flex_1()
                        .min_w_0()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .children(read),
                )
                .child(providers.on_click(cx.listener(|this, _, window, cx| {
                    this.usage_open = false;
                    this.open_providers(window, cx);
                }))),
        );
        let hang = self.panel_spots.hang_beside(RAIL_SPOT, EDIT_TALL);
        popped(panel, "usage panel", hang, palette, cx)
    }

    /// Why the yard refused the sign-in asked for from `row`'s card.
    fn usage_refused(&self, row: &UsageOf) -> Option<String> {
        let way = row.sign_in.as_ref()?;
        (self.usage_asked.as_ref()).filter(|asked| **asked == way.kind)?;
        let why = self.model.as_ref()?.provider_step_refused(&way.kind)?;
        Some(capital(why))
    }

    /// A card's second line: whose login it is and who works on it, or that
    /// it is to be signed in to, and at its end the way to sign in, quiet
    /// while the login works. Where the yard's card of it waits already, that
    /// opens.
    fn usage_login(
        &self,
        at: usize,
        row: &UsageOf,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let needed = row.sign_in.as_ref().map_or("", |way| way.needed);
        let mut said = match needed {
            "" => capital(&row.login),
            needed => needed.to_string(),
        };
        if !row.users.is_empty() {
            let more = row.users.len().saturating_sub(NAMED);
            let named = row.users[..row.users.len() - more].join(", ");
            said = format!("{said} · {named}");
            if more > 0 {
                said = format!("{said} and {more} more");
            }
        }
        let words = div()
            .id(("usage login", at))
            .debug_selector(move || format!("usage login {at}"))
            .flex_1()
            .min_w_0()
            .text_size(rems(TYPE_META))
            .text_color(match needed {
                "" => palette.faint,
                _ => palette.text,
            })
            .child(said)
            .when(row.users.len() > NAMED, |el| {
                el.tooltip(tip_words(row.users.join(", ")).build())
            });
        let act = row.sign_in.clone().map(|way| {
            let selector = format!("usage sign in {at}");
            if let Some((bead, ask)) = way.card {
                return in_row(button_bezel(selector, OPEN_IN_DECIDE)).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.usage_open = false;
                        this.open_card(bead.clone(), ask, cx);
                    },
                ));
            }
            let words = match way.step {
                ProviderStep::SignIn => "Sign In\u{2026}",
                _ => "Sign In Again\u{2026}",
            };
            // A plain one's words end where the numbers under it do.
            let quiet = way.needed.is_empty() && row.unread.is_empty();
            let button = match quiet {
                true => button_plain(selector, words).mr_neg_2(),
                false => button_bezel(selector, words),
            };
            let out = (self.model.as_ref()).is_none_or(|m| m.provider_step_out().is_some());
            in_row(button)
                .disabled(out || self.down.is_some())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sign_in_from_usage(&way.kind, way.step, cx)
                }))
        });
        // As high with a button as without, so that every card is spaced alike.
        div()
            .min_h(rems(CONTROL_ROW_H / 16.))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(words)
            .children(act)
    }

    /// Opens the Yard view on its Providers page.
    fn open_providers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.agents_shown() {
            self.toggle_agents(window, cx);
        }
        self.agents_entry = YardEntry::Providers;
        self.agents_row_to = true;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{LimitWindow, ProviderUse};

    #[test]
    fn a_plan_is_tagged_by_the_kind_of_account_it_is() {
        for (plan, tag) in [
            ("max/default_claude_max_20x", "Max 20x"),
            ("Max", "Max"),
            ("Max 5x", "Max 5x"),
            ("default_claude_team", "Team"),
            ("Enterprise", "Enterprise"),
            ("Pro", "Pro"),
            ("Pro+", "Pro+"),
            ("prolite", "Pro Lite"),
            ("Plus", "Plus"),
            ("Individual", "Personal"),
            ("personal", "Personal"),
            ("free", "Free"),
            // No tier known here: as it came. `provider` holds no `pro`.
            ("provider credits", "provider credits"),
            ("", ""),
        ] {
            assert_eq!(account_tag(plan), tag, "{plan}");
        }
    }

    /// Every logo is one SVG of paths alone, so that it draws in the text's
    /// colour and carries nothing that runs or loads.
    #[test]
    fn a_provider_s_logo_is_plain_paths() {
        for word in [
            "claude", "codex", "kimi", "agy", "gemini", "copilot", "muse", "grok",
        ] {
            let logo = std::str::from_utf8(provider_logo(word).expect(word)).unwrap();
            assert!(
                logo.starts_with("<svg ") && logo.contains("<path "),
                "{word}"
            );
            for no in [
                "<script",
                "href",
                "<image",
                "<use",
                "<style",
                "<foreignObject",
            ] {
                assert!(!logo.contains(no), "{word} has {no}");
            }
        }
        assert_eq!(provider_logo("Anthropic"), provider_logo("claude"));
        assert!(provider_logo("unheard").is_none());
    }

    /// A ring is seen filled as far as its window is used, its round ends
    /// counted in, and one used up is closed. The rings do not touch, and the
    /// innermost still has its middle free.
    #[test]
    fn a_ring_is_filled_as_far_as_its_window_is_used() {
        for at in 0..METERS {
            let radius = ring_radius(at);
            assert_eq!(ring_arc(0., radius), None);
            assert_eq!(ring_arc(1., radius), Some((0., 1.)));
            let end = RAIL_RING / 2. / (radius * std::f32::consts::TAU);
            for filled in [0.25, 0.5, 0.97] {
                let (from, to) = ring_arc(filled, radius).unwrap();
                assert!((from - end).abs() < 1e-6 && (to + end - filled).abs() < 1e-6);
            }
            // The least there is to see is a dot, never an arc turned round.
            let (from, to) = ring_arc(0.01, radius).unwrap();
            assert!(from < to && to - from < 0.01, "{at}");
        }
        let gap = ring_radius(0) - ring_radius(1) - RAIL_RING;
        assert!((gap - RAIL_RINGS_GAP).abs() < 1e-4);
        assert!(ring_radius(METERS - 1) > RAIL_RING / 2.);
    }

    /// Every card says whose login it is and who works on it, and two that say
    /// the same are still two. The yard's own login alone is signed in to from here,
    /// and a provider that is not signed in has a card with no window.
    #[test]
    fn every_card_says_the_same_things() {
        let now = chrono::Utc::now();
        let limits = |provider: &str, login: &str, used: f64, groups: &[&str]| ProviderLimits {
            provider: provider.into(),
            login: login.into(),
            plan: "Max".into(),
            groups: groups.iter().map(|g| g.to_string()).collect(),
            windows: vec![
                LimitWindow {
                    label: "weekly".into(),
                    used_percent: Some(used),
                    target_percent: Some(44.),
                    ..Default::default()
                },
                LimitWindow {
                    label: "Weekly Fable".into(),
                    model: "Fable".into(),
                    used_percent: Some(3.),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let used = |name: &str, provider: &str| ProviderUse {
            name: name.into(),
            provider: provider.into(),
            ..Default::default()
        };
        let kind = |kind: &str, signed_in: &str, groups: &[&str]| ProviderKind {
            kind: kind.into(),
            provider: format!("{kind}'s maker"),
            in_use: true,
            installed: Some(true),
            ways: vec!["Subscription".into()],
            signed_in: signed_in.into(),
            groups: groups.iter().map(|name| used(name, kind)).collect(),
            ..Default::default()
        };
        let mut providers = Providers {
            kinds: vec![
                kind("claude", "Subscription", &["builders", "reviewers"]),
                kind("kimi", "", &["testers"]),
            ],
            ..Default::default()
        };
        providers.kinds[0].crew = vec![used("yardmaster", "claude")];
        let mut status = ProviderStatus {
            limits: vec![
                limits("claude", "ambient", 61., &[]),
                limits("claude", "env:4f1c", 18., &["reviewers"]),
            ],
            ..Default::default()
        };
        let rows = usage_rows(&status, Some(&providers), &[], &now);
        let said: Vec<_> = (rows.iter())
            .map(|row| {
                (
                    row.label.as_str(),
                    row.login.as_str(),
                    row.users.join(", "),
                    row.sign_in.as_ref().map(|way| (way.step, way.needed)),
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                (
                    "claude the yard's login",
                    "the yard's login",
                    "builders, yardmaster".to_string(),
                    Some((ProviderStep::SignInAgain, ""))
                ),
                (
                    "claude (reviewers)",
                    "a group's own login",
                    "reviewers".to_string(),
                    None
                ),
                (
                    "kimi's maker",
                    "the yard's login",
                    "testers".to_string(),
                    Some((ProviderStep::SignIn, "Not signed in"))
                ),
            ]
        );
        assert_eq!(rows[0].windows[0].label, "Weekly");
        assert_eq!(
            (
                rows[0].models[1].as_str(),
                rows[0].windows[1].label.as_str()
            ),
            ("Fable", "Weekly")
        );

        // Two that say the same: nothing says that one account is behind both.
        status.limits[1] = limits("claude", "env:4f1c", 61., &["reviewers"]);
        let rows = usage_rows(&status, Some(&providers), &[], &now);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].windows, rows[1].windows);
        assert_eq!(rows[0].users, ["builders", "yardmaster"]);
        assert_eq!(rows[1].users, ["reviewers"]);
        assert_eq!(rows[1].label, "claude (reviewers)");

        // A sign-in that was lost says so at its card.
        status.signed_out = vec![crate::api::SignedOutKind {
            kind: "claude".into(),
            ..Default::default()
        }];
        let rows = usage_rows(&status, Some(&providers), &[], &now);
        assert_eq!(rows[0].sign_in.as_ref().unwrap().needed, "Sign-in lost");
    }

    #[test]
    fn the_providers_used_furthest_have_a_ring() {
        let now = chrono::Utc::now();
        let window = |label: &str, used: Option<f64>| LimitWindow {
            label: label.into(),
            used_percent: used,
            ..Default::default()
        };
        let limits = |provider: &str, login: &str, windows: Vec<LimitWindow>| ProviderLimits {
            provider: provider.into(),
            login: login.into(),
            plan: "Max".into(),
            windows,
            ..Default::default()
        };
        let mut status = ProviderStatus {
            limits: vec![
                limits(
                    "claude",
                    "ambient",
                    vec![window("5h", Some(62.)), window("Weekly", Some(40.))],
                ),
                limits("codex", "ambient", vec![window("5h", Some(12.))]),
                limits("grok", "ambient", vec![]),
            ],
            ..Default::default()
        };
        let rows = usage_rows(&status, None, &[], &now);
        // A provider with nothing to show has no row.
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].label.as_str(), rows[0].plan.as_str()),
            ("claude", "Max")
        );
        assert_eq!(rows[0].windows.len(), 2);
        let (meters, more) = usage_meters(&rows);
        assert_eq!(more, 0);
        assert_eq!((meters[0].row, meters[0].number.as_str()), (0, "62"));
        assert_eq!(
            (meters[0].filled, meters[0].tip.as_str()),
            (0.62, "claude · 5h 62%")
        );
        assert!(!meters[0].used_up && meters[1].filled == 0.12);
        // Whose login it is stands on every card, one of a provider or two.
        assert_eq!(
            (rows[0].name.as_str(), rows[0].login.as_str()),
            ("claude", "the yard's login")
        );

        // What the provider does not say is left out of a window's note.
        assert_eq!(
            window_note(&rows[0].windows[0]),
            (String::new(), String::new(), false)
        );
        let mut paced = window("5h", Some(62.));
        paced.target_percent = Some(50.);
        paced.resets_at = (now + chrono::TimeDelta::days(40)).to_rfc3339();
        let (pace, reset, warn) = window_note(&window_row(&paced, &now));
        assert!(
            !warn && pace == "over pace of 50%" && reset.starts_with("resets "),
            "{reset}"
        );
        // The rings say it under the pointer, where a fill says no pace.
        let mut fast = status.clone();
        fast.limits[0].windows[0] = paced.clone();
        let (meters, _) = usage_meters(&usage_rows(&fast, None, &[], &now));
        assert_eq!(
            meters[0].tip,
            format!("claude · 5h 62%, over pace, {reset}")
        );
        paced.target_percent = Some(80.);
        paced.resets_at.clear();
        assert_eq!(window_note(&window_row(&paced, &now)).0, "pace 80%");

        // A window that counts for one model stands under the model, its
        // label without it, and can be the provider's furthest.
        let mut fable = window("weekly Fable", Some(88.));
        fable.model = "Fable".into();
        let mut with_model = status.clone();
        with_model.limits[0].windows.push(fable);
        let rows = usage_rows(&with_model, None, &[], &now);
        assert_eq!(rows[0].models, ["", "", "Fable"]);
        assert_eq!(rows[0].windows[2].label, "Weekly");
        let (meters, _) = usage_meters(&rows);
        assert_eq!(
            (meters[0].number.as_str(), meters[0].tip.as_str()),
            ("88", "claude · Weekly Fable 88%")
        );

        // One used up stands before a higher percent, and a failed read has
        // a row that says so.
        status.limits[1].windows[0].used_percent = Some(100.);
        status.limits[1].windows[0].resets_at = (now + chrono::TimeDelta::minutes(30)).to_rfc3339();
        status.limits[2].unknown = "exit status 1".into();
        let rows = usage_rows(&status, None, &[], &now);
        assert!(rows[2].unread == "exit status 1" && rows[2].windows.is_empty());
        let (pace, reset, warn) = window_note(&rows[1].windows[0]);
        assert!(
            warn && pace == "used up" && reset.starts_with("until "),
            "{reset}"
        );
        let (meters, more) = usage_meters(&rows);
        assert_eq!((meters.len(), more), (3, 0));
        assert!(meters[1].used_up && meters[1].filled == 1.);
        assert_eq!(meters[1].number, "100");
        assert_eq!(meters[1].tip, format!("codex · 5h used up, {reset}"));
        assert_eq!(meters[2].tip, "grok · usage not read");

        // Numbers that were kept say so, and as of when, and those of another
        // login do not.
        let mut kept = status.clone();
        kept.limits[0].at = (now - chrono::TimeDelta::hours(3)).to_rfc3339();
        kept.limits[0].asked = true;
        kept.limits[0].unknown = "timed out".into();
        kept.limits[0].failed_at = now.to_rfc3339();
        let rows = usage_rows(&kept, None, &[], &now);
        assert_eq!(
            (rows[0].kept, rows[0].old, rows[0].age.as_str()),
            (true, true, "as of 3h ago")
        );
        assert_eq!(rows[0].windows[0].percent, Some(62));
        assert!(!rows[1].kept && !rows[1].old);
        let (meters, _) = usage_meters(&rows);
        assert_eq!(meters[0].tip, "claude · 5h 62%, kept, as of 3h ago");
        assert!(meters[0].kept && !meters[1].kept);

        // What no harness kind burns (the machine's own load) has no row.
        let mut with_machine = status.clone();
        with_machine.kinds = ["claude", "codex", "grok"]
            .into_iter()
            .map(|word| crate::api::LimitsKind {
                kind: word.into(),
                provider: word.into(),
                ..Default::default()
            })
            .collect();
        with_machine
            .limits
            .push(limits("machine", "", vec![window("disk", Some(96.))]));
        let rows = usage_rows(&with_machine, None, &[], &now);
        assert!(rows.iter().all(|row| row.word != "machine"));
        assert_eq!(rows.len(), 3);

        // Two logins of one provider are told apart in the panel.
        status
            .limits
            .push(limits("claude", "env:abc", vec![window("5h", Some(5.))]));
        let rows = usage_rows(&status, None, &[], &now);
        assert_ne!(rows[0].label, rows[3].label);
        assert_eq!(rows[0].name, rows[3].name);
        assert_ne!(rows[0].login, rows[3].login);
        assert!(rows[0].label.starts_with("claude "));

        // Past three, the ones used furthest have a ring. The first of the
        // yard's keep their place, which is all that tells them, and the fourth
        // takes the place of the one it left out.
        let (meters, more) = usage_meters(&rows);
        assert_eq!(more, 1);
        let of: Vec<usize> = meters.iter().map(|m| m.row).collect();
        assert_eq!(of, [0, 1, 3]);
        assert!(meters[1].tip.starts_with("codex · 5h used up"));
        assert!(meters[0].tip.ends_with("5h 62%") && meters[2].tip.ends_with("5h 5%"));
        status.limits[1].windows[0].used_percent = Some(2.);
        status.limits[2] = limits("grok", "ambient", vec![window("5h", Some(30.))]);
        let (meters, _) = usage_meters(&usage_rows(&status, None, &[], &now));
        let of: Vec<usize> = meters.iter().map(|m| m.row).collect();
        assert_eq!(of, [0, 3, 2]);
        assert_eq!(usage_meters(&[]), (vec![], 0));
    }
}
