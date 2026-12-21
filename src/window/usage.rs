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
use gpui_kit::component::{ThemeStyled as _, tooltip::Tooltip};

use super::Footplate;
use super::agents::kit_hang;
use super::providers::{WindowRow, as_of_line, login_words, provider_label, window_row};
use super::ui::kit_link;
use super::yard::YardEntry;
use crate::api::{ProviderStatus, Providers};
use crate::model::Model;
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_META};

/// The panel's width.
const USAGE_WIDE: f32 = 340.;
const USAGE_SPOT: &str = "usage chip";
/// The chip's height, a small button's, and a meter's bar and the room its
/// name has before it is cut.
const CHIP_HIGH: f32 = 24.;
const METER_WIDE: f32 = 32.;
const METER_HIGH: f32 = 4.;
const METER_NAME: f32 = 4.5;
/// The room a window's percent has after its bar, so the bars end together.
const AMOUNT_WIDE: f32 = 3.5;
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
        .filter_map(|limits| {
            let windows: Vec<WindowRow> = limits
                .windows
                .iter()
                .map(|window| window_row(window, now))
                .filter(|row| {
                    !(row.label.is_empty() && row.percent.is_none() && row.reset.is_empty())
                })
                .collect();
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
    pub label: String,
    pub filled: f32,
    pub used_up: bool,
    pub over: bool,
    pub tip: String,
}

/// The chip's meters and how many providers it has none for: up to
/// [`METERS`], the providers used furthest (one used up before any other),
/// standing in the yard's order so that a meter keeps its place.
pub(crate) fn usage_meters(rows: &[UsageOf]) -> (Vec<Meter>, usize) {
    fn peak(row: &UsageOf) -> Option<&WindowRow> {
        row.windows
            .iter()
            .filter(|window| window.used_up || window.percent.is_some())
            .max_by_key(|window| (window.used_up, window.percent))
    }
    let mut ranked: Vec<usize> = (0..rows.len()).collect();
    ranked.sort_by_key(|&at| {
        std::cmp::Reverse(peak(&rows[at]).map(|window| (window.used_up, window.percent)))
    });
    ranked.truncate(METERS);
    ranked.sort();
    let meters = ranked
        .into_iter()
        .map(|at| {
            let row = &rows[at];
            match peak(row) {
                Some(window) => Meter {
                    label: row.label.clone(),
                    filled: window.filled(),
                    used_up: window.used_up,
                    over: window.over(),
                    tip: format!("{} · {} {}", row.label, window.label, window.amount()),
                },
                None => Meter {
                    label: row.label.clone(),
                    filled: 0.,
                    used_up: false,
                    over: false,
                    tip: match row.unread.is_empty() {
                        false => format!("{} · {NOT_READ}", row.label),
                        true => row.label.clone(),
                    },
                },
            }
        })
        .collect::<Vec<_>>();
    let more = rows.len() - meters.len();
    (meters, more)
}

/// What stands beside a window's label in the panel, and whether it is a
/// warning: `used up until 14:30`, or `over pace` and `resets 14:30`, each
/// where it applies; empty where the provider says neither.
pub(crate) fn window_note(window: &WindowRow) -> (String, bool) {
    if window.used_up {
        // `reset` already says `until 14:30` while it is used up.
        return (format!("used up {}", window.reset).trim().to_string(), true);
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
    let note = [pace, reset]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    (note, false)
}

/// One window in the panel: its label with its note at the right
/// ([`window_note`]), over a bar the panel's width with the pace's tick and
/// the percent after it. The fill is grey, the ink past its pace and the
/// warning's colour used up, as the chip's meter is.
fn usage_window(
    window: &WindowRow,
    selector: String,
    mono: Option<&gpui::SharedString>,
    palette: Palette,
) -> Div {
    let (note, warn) = window_note(window);
    let fill = match (window.used_up, window.over()) {
        (true, _) => palette.warn,
        (false, true) => palette.text,
        (false, false) => palette.faint,
    };
    let (bar_at, note_at) = (format!("{selector} bar"), format!("{selector} note"));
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
                .child(div().flex_1())
                .children((!note.is_empty()).then(|| {
                    div()
                        .debug_selector(move || note_at.clone())
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(if warn { palette.warn } else { palette.faint })
                        .child(note)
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

impl Footplate {
    /// The chip in the flow head, with its panel while that is open; none
    /// where the yard told no usage (a window not the operator's, a yard
    /// from before the status, or no provider read yet).
    pub(crate) fn usage_chip(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let now = chrono::Local::now();
        let rows = usage_rows(model.provider_status()?, model.providers(), &now);
        if rows.is_empty() {
            return None;
        }
        let (meters, more) = usage_meters(&rows);
        let mut chip = div()
            .id(USAGE_SPOT)
            .debug_selector(|| USAGE_SPOT.to_string())
            .h(px(CHIP_HIGH))
            .px_2()
            .rounded_md()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .hover(|el| el.bg(palette.hover))
            .active(|el| el.mt(px(1.)))
            .when(self.usage_open, |el| el.bg(palette.hover))
            .on_click(cx.listener(|this, _, _, cx| {
                this.usage_open = !this.usage_open;
                cx.notify();
            }));
        for (at, meter) in meters.into_iter().enumerate() {
            // The bar alone says how far: grey as the Providers page's,
            // the ink past its pace, and the warning's colour used up.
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
                    .gap_1p5()
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .child(
                        div()
                            .max_w(rems(METER_NAME))
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(meter.label),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(METER_WIDE))
                            .h(px(METER_HIGH))
                            .rounded(px(METER_HIGH / 2.))
                            .bg(palette.open)
                            .child(
                                div()
                                    .h_full()
                                    .rounded(px(METER_HIGH / 2.))
                                    .bg(fill)
                                    .w(relative(meter.filled)),
                            ),
                    ),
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
        let panel = self
            .usage_open
            .then(|| self.usage_panel(&rows, palette, cx));
        Some(kit_hang(
            div().flex_none().child(chip),
            USAGE_SPOT.to_string(),
            &self.panel_spots,
            panel,
        ))
    }

    /// The panel: a block for each provider, its name, plan and when the
    /// yard last told of it over its windows, then the way to the page.
    fn usage_panel(&self, rows: &[UsageOf], palette: Palette, cx: &mut Context<Self>) -> Div {
        let mono = select::mono(cx);
        let faint = |words: String| {
            div()
                .flex_none()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        let mut panel = div()
            .debug_selector(|| "usage panel".to_string())
            .occlude()
            .popover_style(cx)
            .w(px(USAGE_WIDE))
            .px_3()
            .py_2p5()
            .flex()
            .flex_col()
            .gap_3()
            .text_size(rems(TYPE_BODY))
            .text_color(palette.text)
            .font_weight(FontWeight::NORMAL)
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                this.usage_open = false;
                cx.notify();
            }));
        for (at, row) in rows.iter().enumerate() {
            let mut windows = div().flex().flex_col().gap_2().min_w_0();
            for (n, window) in row.windows.iter().enumerate() {
                windows = windows.child(usage_window(
                    window,
                    format!("usage window {at} {n}"),
                    mono.as_ref(),
                    palette,
                ));
            }
            panel = panel.child(
                div()
                    .debug_selector(move || format!("usage provider {at}"))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_baseline()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .overflow_hidden()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(row.label.clone()),
                            )
                            .children((!row.plan.is_empty()).then(|| faint(row.plan.clone())))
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
        panel.child(div().flex().justify_end().child(
            kit_link("usage providers".to_string(), "Providers →").on_click(cx.listener(
                |this, _, window, cx| {
                    this.usage_open = false;
                    this.open_providers(window, cx);
                },
            )),
        ))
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
    fn the_chip_names_the_window_used_furthest() {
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
            (
                meters[0].label.as_str(),
                meters[0].filled,
                meters[0].tip.as_str()
            ),
            ("claude", 0.62, "claude · 5h 62%")
        );
        assert!(!meters[0].used_up && meters[1].filled == 0.12);
        // What the provider does not say is left out of a window's note.
        assert_eq!(window_note(&rows[0].windows[0]), (String::new(), false));
        let mut paced = window("5h", Some(62.));
        paced.target_percent = Some(50.);
        paced.resets_at = (now + chrono::TimeDelta::days(40)).to_rfc3339();
        let (note, warn) = window_note(&window_row(&paced, &now));
        assert!(!warn && note.starts_with("over pace · resets "), "{note}");
        paced.target_percent = Some(80.);
        paced.resets_at.clear();
        assert_eq!(window_note(&window_row(&paced, &now)).0, "pace 80%");

        // One used up stands before a higher percent, and a failed read has
        // a row that says so.
        status.limits[1].windows[0].used_percent = Some(100.);
        status.limits[1].windows[0].resets_at = (now + chrono::TimeDelta::minutes(30)).to_rfc3339();
        status.limits[2].unknown = "exit status 1".into();
        let rows = usage_rows(&status, None, &now);
        assert!(rows[2].unread == "exit status 1" && rows[2].windows.is_empty());
        let (note, warn) = window_note(&rows[1].windows[0]);
        assert!(warn && note.starts_with("used up until "), "{note}");
        let (meters, more) = usage_meters(&rows);
        assert_eq!((meters.len(), more), (3, 0));
        assert!(meters[1].used_up && meters[1].filled == 1.);
        assert_eq!(meters[1].tip, "codex · 5h used up");
        assert_eq!(meters[2].tip, "grok · usage not read");

        // Two logins of one provider are told apart.
        status
            .limits
            .push(limits("claude", "env:abc", vec![window("5h", Some(5.))]));
        let rows = usage_rows(&status, None, &now);
        assert_ne!(rows[0].label, rows[3].label);
        assert!(rows[0].label.starts_with("claude "));

        // Past three, the ones used furthest keep a meter, in the yard's
        // order, and the rest are counted.
        let (meters, more) = usage_meters(&rows);
        assert_eq!(more, 1);
        let names: Vec<&str> = meters.iter().map(|m| m.tip.as_str()).collect();
        assert_eq!(names[1], "codex · 5h used up");
        assert!(names[0].ends_with("5h 62%") && names[2].ends_with("5h 5%"));
        assert_eq!(usage_meters(&[]), (vec![], 0));
    }
}
