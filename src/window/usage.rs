//! How far the yard's LLM providers are used, at the rail's foot in every
//! view: from the `ProviderStatus` the Yard view's Providers page reads, so
//! it stands for the operator's window alone and asks the yard nothing of its
//! own. `rail_usage` is one group of rings, a ring for each of up to three
//! providers, filled by its window used furthest (`usage_meters`); under the
//! pointer it names each of them, and a press floats a panel at the rail's
//! right (`agents::kit_hang_beside`) with each provider's plan, when the yard
//! last told of it and its windows, each with its bar as the ring is drawn,
//! the pace's tick, the percent and what the provider says of its pace and
//! reset (`window_note`), and a link to that page. The rows, the rings' shares
//! and their arcs are plain functions, tested with no screen.

use std::fmt::Display;

use chrono::{DateTime, TimeZone};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px, relative, rems,
};

use super::Footplate;
use super::agents::{EDIT_TALL, kit_hang_beside, popped};
use super::metrics::{
    RADIUS_CONTROL, RAIL, RAIL_FILL_X, RAIL_FILL_Y, RAIL_RING, RAIL_RINGS, RAIL_RINGS_GAP,
};
use super::providers::{WindowRow, as_of_line, login_words, provider_label, window_row};
use super::ui::{button_bezel, in_row, tip_of, tip_words, tipped_row};
use super::yard::YardEntry;
use crate::api::{ProviderStatus, Providers};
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
/// How strong the rings of a yard that is away are drawn.
const RINGS_AWAY: f32 = 0.45;
/// What stands for a provider whose read failed.
const NOT_READ: &str = "usage not read";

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
    /// `Claude · 5h 62%, resets 14:30`, with `over pace` where it is.
    pub tip: String,
    /// When the yard last told of the provider, or empty.
    pub as_of: String,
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
                    tip: match row.unread.is_empty() {
                        false => format!("{} · {NOT_READ}", row.label),
                        true => row.label.clone(),
                    },
                    as_of: row.as_of.clone(),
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
                as_of: row.as_of.clone(),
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
/// its reset at the right ([`window_note`]), over a bar the panel's width with
/// the pace's tick and the percent after it. The fill is quiet over the
/// strong edge's colour, and in the warning's once the window is used up, as the
/// ring is.
fn usage_window(
    window: &WindowRow,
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
    let fill = used_ink(window.used_up, palette);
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
                        .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                        .child(window.amount()),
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

    /// The open yard's providers for the rings at the rail's foot: none in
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

    /// How far the providers are used, at the rail's foot in every view: a
    /// ring for each of up to three, one inside another ([`usage_meters`]),
    /// one control that floats the panel at the rail's right and says under
    /// the pointer whose each ring is. Where one provider is told of alone,
    /// its percent stands inside the ring. It is `tile_h` high, as each tile
    /// of the rail is in this window. While the yard is away, which `live`
    /// says it is not, the rings are what it last told, dimmed.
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
                    .text_color(if live { palette.text } else { palette.disabled })
                    .child(alone.number.clone()),
            );
        }
        let places = ring_places(meters.len());
        for (at, meter) in meters.into_iter().enumerate() {
            let drawn = gpui::Rgba {
                a: if live { 1. } else { RINGS_AWAY },
                ..used_ink(meter.used_up, palette)
            };
            rings = rings.child(ring(at, meter.filled, drawn, palette));
            let words = match live || meter.as_of.is_empty() {
                true => meter.tip,
                false => format!("{}, {}", meter.tip, meter.as_of),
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

    /// The panel: a block for each provider, its name, plan and when the yard
    /// last told of it over its windows, then the way to the page.
    fn usage_panel(&self, rows: &[UsageOf], palette: Palette, cx: &mut Context<Self>) -> Div {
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
                let own = this.panel_spots.spot(RAIL_SPOT);
                if own.is_some_and(|own| own.contains(&press.position)) {
                    return;
                }
                this.usage_open = false;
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
                        this.usage_open = false;
                        this.open_providers(window, cx);
                    }))),
            );
        let hang = self.panel_spots.hang_beside(RAIL_SPOT, EDIT_TALL);
        popped(panel, "usage panel", hang, palette, cx)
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
        assert_eq!((meters[0].row, meters[0].number.as_str()), (0, "62"));
        assert_eq!(
            (meters[0].filled, meters[0].tip.as_str()),
            (0.62, "claude · 5h 62%")
        );
        assert!(!meters[0].used_up && meters[1].filled == 0.12);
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
        // The rings say it under the pointer, where a fill says no pace.
        let mut fast = status.clone();
        fast.limits[0].windows[0] = paced.clone();
        let (meters, _) = usage_meters(&usage_rows(&fast, None, &now));
        assert_eq!(
            meters[0].tip,
            format!("claude · 5h 62%, over pace, {reset}")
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
        assert_eq!(meters[1].tip, format!("codex · 5h used up, {reset}"));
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
        let (meters, _) = usage_meters(&usage_rows(&status, None, &now));
        let of: Vec<usize> = meters.iter().map(|m| m.row).collect();
        assert_eq!(of, [0, 3, 2]);
        assert_eq!(usage_meters(&[]), (vec![], 0));
    }
}
