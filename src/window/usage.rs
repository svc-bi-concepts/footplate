//! The flow head's usage chip: how far the yard's LLM providers are used,
//! from the `ProviderStatus` the Yard view's Providers page reads, so it
//! stands for the operator's window alone and asks the yard nothing of its
//! own. The chip is a meter for each of up to three providers, a short
//! name and a thin bar of its window used furthest (`usage_meters`), with
//! `+N` for the rest; a press
//! floats a panel from it (look.md's float, by `agents::kit_hang`) with each
//! provider's plan, when the yard last told of it and its windows, each
//! with its bar, the pace's tick, the percent and what the provider says of
//! its pace and reset (`window_note`), and a link to that page. The rows are plain
//! functions of the read, tested with no screen.

use std::fmt::Display;

use chrono::{DateTime, TimeZone};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px, relative, rems,
};

use super::Footplate;
use super::agents::{EDIT_TALL, kit_hang, kit_hang_beside, popped};
use super::metrics::{
    CONTROL_H, PANE_HEAD, RADIUS_CONTROL, RAIL, RAIL_DIALS_GAP, RAIL_DIALS_PAD, RAIL_FILL_X,
    RAIL_FILL_Y, RAIL_LABEL_LINE, RAIL_PAD_FOOT, RAIL_PAD_TOP, RAIL_TILE_H,
};
use super::providers::{WindowRow, as_of_line, login_words, provider_label, window_row};
use super::ui::{button_bezel, in_row, tip_of, tip_words, tipped_row};
use super::yard::YardEntry;
use crate::api::{ProviderStatus, Providers};
use crate::model::{Model, Selected};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_META, veiled};

/// The panel's width at the usual text size, in pixels: it grows with the
/// words in it.
const USAGE_WIDE: f32 = 340.;
const USAGE_SPOT: &str = "usage chip";
const RAIL_SPOT: &str = "rail usage";
/// A dial's width in rems, so that it grows with the text in it and stands
/// inside a control's height, its ring's share of that width and its
/// number's size; and a window's bar in the panel.
const DIAL: f32 = 26. / 16.;
const DIAL_RING: f32 = 0.11;
const DIAL_NUMBER: f32 = 9.5 / 16.;
/// The room at the chip's two sides, between two of its meters and between
/// the parts of one, in pixels at the usual text size.
const CHIP_SIDE: f32 = 8.;
const METER_GAP: f32 = 12.;
const PART_GAP: f32 = 6.;
/// A provider's logo, in rems.
const LOGO: f32 = 14. / 16.;
/// A provider's logo at the rail's foot and the gap between it and its dial,
/// in pixels, as the rail's glyphs are: with a dial at the largest text they
/// are as wide as a tile's fill.
const RAIL_LOGO: f32 = 12.;
const RAIL_LOGO_GAP: f32 = 3.;
const METER_HIGH: f32 = 4.;
/// The room a window's percent has after its bar, so the bars end together.
const AMOUNT_WIDE: f32 = 3.5;
/// What stands for a provider whose read failed.
const NOT_READ: &str = "usage not read";

/// The two controls the usage panel floats from: the flow head's chip and the
/// dials at the rail's foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UsageFrom {
    Head,
    Rail,
}

impl UsageFrom {
    fn spot(self) -> &'static str {
        match self {
            UsageFrom::Head => USAGE_SPOT,
            UsageFrom::Rail => RAIL_SPOT,
        }
    }
}

/// One provider's usage under one login, as the panel says it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UsageOf {
    /// The provider by its maker's label, with the login where the yard
    /// told several of the provider.
    pub label: String,
    pub plan: String,
    /// `as of 5 min ago`, or empty.
    pub as_of: String,
    /// Why the read failed, in the yard's words; empty for an answer.
    pub unread: String,
    pub windows: Vec<WindowRow>,
    /// The chip's name for it: the provider's own word, capitalised and
    /// cut to [`SHORT`] letters (`Claude`, `Codex`).
    pub short: String,
    /// For each of `windows`, the one model it counts for; empty for a
    /// window every model draws from. A model's windows stand under its
    /// name in the panel, their labels without it.
    pub models: Vec<String>,
    /// The provider's word, which its logo is drawn by ([`provider_logo`]).
    pub word: String,
    /// The maker's label alone, and the login's words where the yard told
    /// several of the provider (else empty): the panel's head says the two
    /// apart, with the account between them.
    pub name: String,
    pub login: String,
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
/// is from. None for a provider with no mark here, whose short name stands
/// in its place.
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

/// How many letters a provider's short name keeps.
const SHORT: usize = 6;

/// A provider's word as the chip says it.
pub(crate) fn short_name(word: &str) -> String {
    let mut letters = word.trim().chars();
    let first = letters.next().map(|c| c.to_uppercase().collect::<String>());
    first
        .into_iter()
        .chain(letters.take(SHORT - 1).map(String::from))
        .collect()
}

/// The panel's rows, in the yard's order: each answer of the status that
/// has a window to show or that failed.
pub(crate) fn usage_rows<Tz: TimeZone>(
    status: &ProviderStatus,
    providers: Option<&Providers>,
    now: &DateTime<Tz>,
) -> Vec<UsageOf>
where
    Tz::Offset: Display,
{
    status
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
                    // Under its model's name, the label needs it no more.
                    if !model.is_empty() && !window.label.trim().is_empty() {
                        row.label = window.label.trim().to_string();
                    }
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
            let several = status
                .limits
                .iter()
                .filter(|other| other.provider == limits.provider)
                .count()
                > 1;
            Some(UsageOf {
                label: match several {
                    true => format!("{name} {}", login_words(&limits.login)),
                    false => name.to_string(),
                },
                plan: limits.plan.clone(),
                as_of: as_of_line(&limits.at, now),
                unread,
                windows,
                short: short_name(word),
                models,
                word: word.to_string(),
                name: name.to_string(),
                login: match several {
                    true => login_words(&limits.login).to_string(),
                    false => String::new(),
                },
                account: account_tag(&limits.plan),
            })
        })
        .collect()
}

/// How many providers the chip has a meter for.
pub(crate) const METERS: usize = 3;

/// One provider in the chip: its name, how full its bar is (its window used
/// furthest), whether that window is used up or past its pace, and the
/// words under the pointer, as `Claude · 5h 62%`.
#[derive(Debug, PartialEq)]
pub(crate) struct Meter {
    /// The provider's word, for its logo, and the short name that stands
    /// where it has none.
    pub word: String,
    /// The kind of account, after the dial; empty where the yard told none.
    pub account: String,
    pub label: String,
    /// What stands in the dial: the percent's digits, or nothing where the
    /// provider says none.
    pub number: String,
    pub filled: f32,
    pub used_up: bool,
    pub over: bool,
    pub tip: String,
    /// When that window resets, in [`window_note`]'s words, and when the yard
    /// last told of the provider; each empty where nobody said.
    pub reset: String,
    pub as_of: String,
}

/// The chip's meters and how many providers it has none for: up to
/// [`METERS`], the providers used furthest (one used up before any other),
/// standing in the yard's order so that a meter keeps its place.
pub(crate) fn usage_meters(rows: &[UsageOf]) -> (Vec<Meter>, usize) {
    meters_of(rows, METERS)
}

/// [`usage_meters`] for a place with room for `most` of them.
fn meters_of(rows: &[UsageOf], most: usize) -> (Vec<Meter>, usize) {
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
    ranked.truncate(most);
    ranked.sort();
    let meters = ranked
        .into_iter()
        .map(|at| {
            let row = &rows[at];
            match peak(row) {
                Some((window, model)) => Meter {
                    word: row.word.clone(),
                    account: row.account.clone(),
                    label: row.short.clone(),
                    number: match (window.used_up, window.percent) {
                        (true, _) => "100".to_string(),
                        (false, Some(percent)) => percent.to_string(),
                        (false, None) => String::new(),
                    },
                    filled: window.filled(),
                    used_up: window.used_up,
                    over: window.over(),
                    tip: format!(
                        "{} · {} {}",
                        row.label,
                        format!("{} {model}", window.label).trim(),
                        window.amount()
                    ),
                    reset: window_note(window).1,
                    as_of: row.as_of.clone(),
                },
                None => Meter {
                    word: row.word.clone(),
                    account: row.account.clone(),
                    label: row.short.clone(),
                    number: String::new(),
                    filled: 0.,
                    used_up: false,
                    over: false,
                    tip: match row.unread.is_empty() {
                        false => format!("{} · {NOT_READ}", row.label),
                        true => row.label.clone(),
                    },
                    reset: String::new(),
                    as_of: row.as_of.clone(),
                },
            }
        })
        .collect::<Vec<_>>();
    let more = rows.len() - meters.len();
    (meters, more)
}

/// How many of the `told` providers have a dial at the foot of a rail of
/// `tiles` tiles in a window `high` pixels high, at a text size of `rem`: as
/// many as stand there with every tile whole, up to [`METERS`], and one at
/// the least, for which the tiles over it scroll.
pub(crate) fn rail_dials(high: f32, tiles: usize, told: usize, rem: f32) -> usize {
    // No text a person can set makes a tile taller than its least height.
    let tiles = tiles as f32 * RAIL_TILE_H;
    let room = high - PANE_HEAD - RAIL_PAD_TOP - RAIL_PAD_FOOT - tiles;
    let group = |dials: usize| {
        let rest = match told > dials {
            true => RAIL_LABEL_LINE * rem / 16.,
            false => 0.,
        };
        let gaps = RAIL_DIALS_GAP * (dials - 1) as f32;
        dials as f32 * DIAL * rem + gaps + rest + 2. * (RAIL_DIALS_PAD + RAIL_FILL_Y)
    };
    let most = told.min(METERS);
    (1..=most)
        .rev()
        .find(|&dials| group(dials) <= room)
        .unwrap_or(most.min(1))
}

/// What a dial at the rail's foot says under the pointer, below its
/// [`Meter::tip`]: the account's kind and the reset, which have no room beside
/// it, and of a yard that is away also when it last told.
fn rail_help(meter: &Meter, live: bool) -> String {
    let as_of = match live {
        true => "",
        false => meter.as_of.as_str(),
    };
    let said: Vec<&str> = [meter.account.as_str(), meter.reset.as_str(), as_of]
        .into_iter()
        .filter(|words| !words.is_empty())
        .collect();
    said.join(", ")
}

/// How wide the chip stands, in pixels at the usual text size: its meters,
/// each a logo or a short name, a dial and the account's kind, and `+N` for
/// the `more` it has none for. What a flow's head is laid out by.
pub(crate) fn chip_wide(meters: &[Meter], more: usize) -> f32 {
    let words = |words: &str| words.chars().count() as f32 * META_ADVANCE;
    let mut parts: Vec<f32> = meters
        .iter()
        .map(|meter| {
            let whose = match provider_logo(&meter.word) {
                Some(_) => LOGO * 16.,
                None => words(&meter.label),
            };
            let account = match meter.account.is_empty() {
                true => 0.,
                false => PART_GAP + words(&meter.account),
            };
            whose + PART_GAP + DIAL * 16. + account
        })
        .collect();
    if more > 0 {
        parts.push(words(&format!("+{more}")));
    }
    let gaps = parts.len().saturating_sub(1) as f32 * METER_GAP;
    2. * CHIP_SIDE + parts.iter().sum::<f32>() + gaps
}

/// The advance of a character at the small size, in pixels at the usual text
/// size, as DejaVu Sans draws it.
const META_ADVANCE: f32 = 6.6;

/// What a window's row says beside its bar: of its pace (`pace 40%`,
/// `over pace`, `used up`), of its reset (`resets 14:30`, or `until 14:30`
/// while it is used up), and whether it is a warning. Each is empty where
/// the provider does not say.
pub(crate) fn window_note(window: &WindowRow) -> (String, String, bool) {
    if window.used_up {
        // `reset` already says `until 14:30` while it is used up.
        return ("used up".to_string(), window.reset.clone(), true);
    }
    let pace = match (window.over(), window.target) {
        (true, _) => "over pace".to_string(),
        (false, Some(target)) => format!("pace {target}%"),
        (false, None) => String::new(),
    };
    let reset = match window.reset.is_empty() {
        true => String::new(),
        false => format!("resets {}", window.reset),
    };
    (pace, reset, false)
}

/// One window in the panel: its label and what it says of its pace, with
/// its reset at the right ([`window_note`]), over a bar the panel's width with the pace's tick and
/// the percent after it. The fill is grey, the ink past its pace and the
/// warning's colour used up, as the chip's meter is.
fn usage_window(
    window: &WindowRow,
    selector: String,
    mono: Option<&gpui::SharedString>,
    palette: Palette,
) -> Div {
    let (pace, reset, warn) = window_note(window);
    let fill = match (window.used_up, window.over()) {
        (true, _) => palette.warn,
        (false, true) => palette.text,
        (false, false) => palette.faint,
    };
    let (bar_at, reset_at) = (format!("{selector} bar"), format!("{selector} reset"));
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
                        .text_color(if warn { palette.warn } else { palette.faint })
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
                        .bg(palette.open)
                        .child(
                            div()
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
                        .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                        .child(window.amount()),
                )
        }))
}

/// A provider's dial: a ring filled clockwise from the top by `filled`
/// (0 to 1) over its grey track, with `number` in the middle.
fn dial(filled: f32, number: String, fill: gpui::Rgba, palette: Palette) -> Div {
    let track = palette.open;
    div()
        .relative()
        .flex_none()
        .size(rems(DIAL))
        .child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let wide = f32::from(bounds.size.width);
                    let stroke = wide * DIAL_RING;
                    let r = (wide - stroke) / 2.;
                    let c = bounds.center();
                    let at = |turn: f32| {
                        let a = turn * std::f32::consts::TAU;
                        gpui::point(c.x + px(r * a.sin()), c.y - px(r * a.cos()))
                    };
                    let radii = gpui::point(px(r), px(r));
                    // Each ring is drawn as arcs of under half a turn, which
                    // have one way round.
                    let ring = |upto: f32, color: gpui::Rgba, window: &mut Window| {
                        let mut path = gpui::PathBuilder::stroke(px(stroke));
                        path.move_to(at(0.));
                        let steps = (upto * 3.).ceil().max(1.) as usize;
                        for step in 1..=steps {
                            path.arc_to(
                                radii,
                                px(0.),
                                false,
                                true,
                                at(upto * step as f32 / steps as f32),
                            );
                        }
                        if let Ok(path) = path.build() {
                            window.paint_path(path, color);
                        }
                    };
                    ring(1., track, window);
                    if filled > 0.005 {
                        ring(filled.min(1.), fill, window);
                    }
                },
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(rems(DIAL_NUMBER))
                .line_height(rems(DIAL_NUMBER))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .child(number),
        )
}

impl Footplate {
    /// The chip in the flow head, with its panel while that is open, and how
    /// wide it stands ([`chip_wide`]); none
    /// where the yard told no usage (a window not the operator's, a yard
    /// from before the status, or no provider read yet).
    pub(crate) fn usage_chip(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<(Div, f32)> {
        let now = chrono::Local::now();
        let rows = usage_rows(model.provider_status()?, model.providers(), &now);
        if rows.is_empty() {
            return None;
        }
        let (meters, more) = usage_meters(&rows);
        let wide = chip_wide(&meters, more);
        let open = self.usage_open == Some(UsageFrom::Head);
        // On the chip's open fill a ring's ground is a step darker, as at the
        // rail's foot.
        let drawn = match open {
            true => Palette {
                open: palette.strong,
                ..palette
            },
            false => palette,
        };
        let mut chip = div()
            .id(USAGE_SPOT)
            .debug_selector(|| USAGE_SPOT.to_string())
            .min_h(rems(CONTROL_H / 16.))
            .px(px(CHIP_SIDE))
            .rounded(px(RADIUS_CONTROL))
            .flex()
            .flex_row()
            // On the window's floor a pane is narrower than three dials:
            // they stand on two lines and none is cut.
            .flex_wrap()
            .items_center()
            .gap_x(rems(METER_GAP / 16.))
            .hover(move |el| el.bg(palette.under_pointer(open)))
            .active(|el| el.bg(palette.pressed))
            .when(open, |el| el.bg(palette.open))
            .on_click(cx.listener(|this, _, _, cx| this.press_usage(UsageFrom::Head, cx)));
        for (at, meter) in meters.into_iter().enumerate() {
            // The dial's ring says how far, with the percent in it: grey
            // as the Providers page's bars, the ink past its pace, and the
            // warning's colour used up.
            let fill = match (meter.used_up, meter.over) {
                (true, _) => palette.warn,
                (false, true) => palette.text,
                (false, false) => palette.faint,
            };
            let tip = meter.tip;
            chip = chip.child(
                div()
                    .id(("usage meter", at))
                    .debug_selector(move || format!("usage meter {at}"))
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(PART_GAP / 16.))
                    .tooltip(tip_words(tip).build())
                    // The provider's logo says whose the dial is, its short
                    // name where it has none; the account's kind after it
                    // tells two logins of one provider apart.
                    .map(|el| match logo(&meter.word, LOGO, palette.text) {
                        Some(logo) => el.child(logo),
                        None => el.child(
                            div()
                                .flex_none()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(meter.label),
                        ),
                    })
                    .child(dial(meter.filled, meter.number, fill, drawn))
                    .children((!meter.account.is_empty()).then(|| {
                        div()
                            .debug_selector(move || format!("usage meter {at} account"))
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(meter.account)
                    })),
            );
        }
        if more > 0 {
            chip = chip.child(
                div()
                    .debug_selector(|| "usage more".to_string())
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(format!("+{more}")),
            );
        }
        let panel = open.then(|| self.usage_panel(&rows, UsageFrom::Head, palette, cx));
        Some((
            kit_hang(
                div().max_w_full().child(chip),
                USAGE_SPOT.to_string(),
                &self.panel_spots,
                panel,
            ),
            wide,
        ))
    }

    /// Opens the usage panel from `from`, or shuts it where it stands there.
    fn press_usage(&mut self, from: UsageFrom, cx: &mut Context<Self>) {
        self.usage_open = (self.usage_open != Some(from)).then_some(from);
        cx.notify();
    }

    /// Whether the usage panel is in view, for Esc to shut and a page's web
    /// view to give way to: the control it is open from stands drawn.
    pub(crate) fn usage_shown(&self) -> bool {
        match self.usage_open {
            Some(UsageFrom::Rail) => self.rail_told().is_some(),
            // The chip is in the head of an open flow, which a sheet covers.
            Some(UsageFrom::Head) => {
                let selected = self.model.as_ref().and_then(|model| model.selected());
                !self.sheet_open() && matches!(selected, Some(Selected::Flow(..)))
            }
            None => false,
        }
    }

    /// The open yard's providers for the dials at the rail's foot: none in
    /// the first run, nor where no window of any of them has a percent.
    fn rail_told(&self) -> Option<Vec<UsageOf>> {
        let model = self.model.as_ref().filter(|_| self.first_run.is_none())?;
        let now = chrono::Local::now();
        let rows = usage_rows(model.provider_status()?, model.providers(), &now);
        let told = |row: &UsageOf| {
            (row.windows.iter()).any(|window| window.used_up || window.percent.is_some())
        };
        rows.iter().any(told).then_some(rows)
    }

    /// How far the providers are used, at the foot of a rail of `tiles`
    /// tiles, in every view: a logo and a dial for each of as many as the
    /// window has room for ([`rail_dials`]), one control that floats the
    /// flow head's panel at the rail's right. While the yard is away, which
    /// `live` says it is not, they are what it last told, dimmed.
    pub(crate) fn rail_usage(
        &self,
        tiles: usize,
        live: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let rows = self.rail_told()?;
        let high = f32::from(self.panel_spots.window().height);
        let rem = f32::from(self.settings.rem());
        let (meters, more) = meters_of(&rows, rail_dials(high, tiles, rows.len(), rem));
        let open = self.usage_open == Some(UsageFrom::Rail);
        let ink = |color: gpui::Rgba| match live {
            true => color,
            false => palette.disabled,
        };
        // A dial's own ground is the fill of the open control, which it is
        // told from there by the stronger line.
        let drawn = Palette {
            text: ink(palette.text),
            open: if open { palette.strong } else { palette.open },
            ..palette
        };
        let mut fill = div()
            .id("fill")
            .debug_selector(|| "rail usage fill".to_string())
            .w_full()
            .py(px(RAIL_DIALS_PAD))
            .rounded(px(RADIUS_CONTROL))
            .flex()
            .flex_col()
            .items_center()
            .when(open, |el| el.bg(palette.open))
            .group_hover(RAIL_SPOT, |el| el.bg(palette.under_pointer(open)))
            .group_active(RAIL_SPOT, |el| {
                // The open control keeps its fill under the press too.
                el.bg(match open {
                    true => veiled(palette.pressed, palette.open),
                    false => palette.pressed,
                })
            });
        for (at, meter) in meters.into_iter().enumerate() {
            let color = match (meter.used_up, meter.over) {
                (true, _) => palette.warn,
                (false, true) => palette.text,
                (false, false) => palette.faint,
            };
            let help = rail_help(&meter, live);
            let tip = tip_of(meter.tip, None);
            let tip = match help.is_empty() {
                true => tip,
                false => tip.help(help),
            };
            let letters: String = meter.label.chars().take(2).collect();
            let mark = match logo(&meter.word, RAIL_LOGO / rem, drawn.text) {
                Some(logo) => logo.into_any_element(),
                None => div()
                    .flex_none()
                    .text_color(ink(palette.faint))
                    .child(letters)
                    .into_any_element(),
            };
            let row = div()
                .id(("rail usage meter", at))
                .debug_selector(move || format!("rail usage meter {at}"))
                .when(at > 0, |el| el.mt(px(RAIL_DIALS_GAP)))
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(RAIL_LOGO_GAP))
                .child(
                    div()
                        .flex_none()
                        .w(px(RAIL_LOGO))
                        .flex()
                        .justify_end()
                        .child(mark),
                )
                .child(dial(meter.filled, meter.number, ink(color), drawn));
            fill = fill.child(tipped_row(row, &format!("rail usage meter {at}"), tip));
        }
        if more > 0 {
            fill = fill.child(
                div()
                    .debug_selector(|| "rail usage more".to_string())
                    .flex_none()
                    .text_color(ink(palette.faint))
                    .child(format!("+{more}")),
            );
        }
        let group = div()
            .id(RAIL_SPOT)
            .debug_selector(|| RAIL_SPOT.to_string())
            .group(RAIL_SPOT)
            .w(px(RAIL))
            .px(px(RAIL_FILL_X))
            .py(px(RAIL_FILL_Y))
            .on_click(cx.listener(|this, _, _, cx| this.press_usage(UsageFrom::Rail, cx)))
            .child(fill);
        let group = tipped_row(group, RAIL_SPOT, tip_of("Provider Usage", None));
        let panel = open.then(|| self.usage_panel(&rows, UsageFrom::Rail, palette, cx));
        Some(kit_hang_beside(
            div().flex_none().child(group),
            RAIL_SPOT.to_string(),
            &self.panel_spots,
            panel,
        ))
    }

    /// The panel, floating from `from`: a block for each provider, its name, plan and when the
    /// yard last told of it over its windows, then the way to the page.
    fn usage_panel(
        &self,
        rows: &[UsageOf],
        from: UsageFrom,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mono = select::mono(cx);
        let faint = |words: String| {
            div()
                .flex_none()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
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
                let own = this.panel_spots.spot(from.spot());
                if own.is_some_and(|own| own.contains(&press.position)) {
                    return;
                }
                this.usage_open = None;
                cx.notify();
            }));
        let mut blocks = div()
            .id("blocks")
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3();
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
                            .children((!row.login.is_empty()).then(|| {
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .overflow_hidden()
                                    .text_size(rems(TYPE_META))
                                    .text_color(palette.faint)
                                    .child(row.login.clone())
                            }))
                            .child(div().flex_1())
                            .children((!row.as_of.is_empty()).then(|| faint(row.as_of.clone()))),
                    )
                    .children((!row.unread.is_empty()).then(|| {
                        // The yard's own words of the failure, whole.
                        div()
                            .debug_selector(move || format!("usage unread {at}"))
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(format!("{NOT_READ}: {}", row.unread))
                    }))
                    .child(windows),
            );
        }
        let providers = in_row(button_bezel("usage providers", "Open Providers"));
        let panel = panel
            .child(blocks)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .justify_end()
                    .child(providers.on_click(cx.listener(|this, _, window, cx| {
                        this.usage_open = None;
                        this.open_providers(window, cx);
                    }))),
            );
        let hang = self.panel_spots.hang(from.spot(), EDIT_TALL);
        popped(panel, "usage panel", hang, palette, cx)
    }

    /// Opens the Yard view on its Providers page.
    fn open_providers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.agents_shown() {
            self.toggle_agents(window, cx);
        }
        self.agents_entry = YardEntry::Providers;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{LimitWindow, ProviderLimits};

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

    /// The rail's foot has as many dials as leave every tile whole, and one
    /// where none does.
    #[test]
    fn the_rail_has_the_dials_there_is_room_for() {
        // Six tiles, and seven with a view of Lines or Feedback.
        assert_eq!(rail_dials(418., 6, 3, 16.), 1);
        assert_eq!(rail_dials(418., 7, 3, 16.), 1);
        assert_eq!(rail_dials(460., 6, 3, 16.), 2);
        for high in [640., 860.] {
            for rem in [16., 18. * 16. / 14.] {
                assert_eq!(rail_dials(high, 7, 3, rem), 3, "{high} {rem}");
                assert_eq!(rail_dials(high, 7, 5, rem), 3, "{high} {rem}");
            }
        }
        // A larger text has room for fewer.
        assert_eq!(rail_dials(478., 6, 3, 16.), 3);
        assert_eq!(rail_dials(478., 6, 3, 18. * 16. / 14.), 2);
        // No more than are told of.
        assert_eq!(rail_dials(860., 6, 1, 16.), 1);
        assert_eq!(rail_dials(860., 6, 0, 16.), 0);
    }

    /// A dial in the rail has no words beside it: they are in its tip.
    #[test]
    fn a_dial_in_the_rail_says_the_rest_under_the_pointer() {
        let meter = Meter {
            word: "claude".into(),
            account: "Max 20x".into(),
            label: "Claude".into(),
            number: "62".into(),
            filled: 0.62,
            used_up: false,
            over: false,
            tip: "Anthropic · 5h 62%".into(),
            reset: "resets 14:30".into(),
            as_of: "as of 5 min ago".into(),
        };
        assert_eq!(rail_help(&meter, true), "Max 20x, resets 14:30");
        assert_eq!(
            rail_help(&meter, false),
            "Max 20x, resets 14:30, as of 5 min ago"
        );
        let bare = Meter {
            account: String::new(),
            reset: String::new(),
            ..meter
        };
        assert_eq!(rail_help(&bare, true), "");
    }

    #[test]
    fn the_chip_has_a_dial_for_the_providers_used_furthest() {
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
        let rows = usage_rows(&status, None, &now);
        // A provider with nothing to show has no row.
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].label.as_str(), rows[0].plan.as_str()),
            ("claude", "Max")
        );
        assert_eq!(rows[0].windows.len(), 2);
        let (meters, more) = usage_meters(&rows);
        assert_eq!(more, 0);
        assert_eq!(
            (meters[0].label.as_str(), meters[0].number.as_str()),
            ("Claude", "62")
        );
        assert_eq!(
            (meters[0].filled, meters[0].tip.as_str()),
            (0.62, "claude · 5h 62%")
        );
        assert!(!meters[0].used_up && meters[1].filled == 0.12);
        assert_eq!(short_name("anthropic"), "Anthro");
        assert_eq!(
            (meters[0].word.as_str(), meters[0].account.as_str()),
            ("claude", "Max")
        );
        assert_eq!(
            (rows[0].name.as_str(), rows[0].login.as_str()),
            ("claude", "")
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
            !warn && pace == "over pace" && reset.starts_with("resets "),
            "{reset}"
        );
        paced.target_percent = Some(80.);
        paced.resets_at.clear();
        assert_eq!(window_note(&window_row(&paced, &now)).0, "pace 80%");

        // A window that counts for one model stands under the model, its
        // label without it, and can be the provider's furthest.
        let mut fable = window("Weekly", Some(88.));
        fable.model = "Fable".into();
        let mut with_model = status.clone();
        with_model.limits[0].windows.push(fable);
        let rows = usage_rows(&with_model, None, &now);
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
        let rows = usage_rows(&status, None, &now);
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
        assert_eq!(meters[1].tip, "codex · 5h used up");
        assert_eq!(meters[2].tip, "grok · usage not read");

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
        let rows = usage_rows(&with_machine, None, &now);
        assert!(rows.iter().all(|row| row.word != "machine"));
        assert_eq!(rows.len(), 3);

        // Two logins of one provider are told apart in the panel.
        status
            .limits
            .push(limits("claude", "env:abc", vec![window("5h", Some(5.))]));
        let rows = usage_rows(&status, None, &now);
        assert_ne!(rows[0].label, rows[3].label);
        assert_eq!(rows[0].name, rows[3].name);
        assert_ne!(rows[0].login, rows[3].login);
        assert!(rows[0].label.starts_with("claude "));

        // Past three, the ones used furthest keep a dial, in the yard's
        // order, and the rest are counted.
        let (meters, more) = usage_meters(&rows);
        assert_eq!(more, 1);
        let tips: Vec<&str> = meters.iter().map(|m| m.tip.as_str()).collect();
        assert_eq!(tips[1], "codex · 5h used up");
        assert!(tips[0].ends_with("5h 62%") && tips[2].ends_with("5h 5%"));
        assert_eq!(usage_meters(&[]), (vec![], 0));
    }
}
