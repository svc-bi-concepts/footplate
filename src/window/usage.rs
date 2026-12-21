//! The flow head's usage chip: how far the yard's LLM providers are used,
//! from the `ProviderStatus` the Yard view's Providers page reads, so it
//! stands for the operator's window alone and asks the yard nothing of its
//! own. The chip names the window used furthest (`usage_peak`); a press
//! floats a panel from it (look.md's float, by `agents::kit_hang`) with each
//! provider's plan and windows, drawn as the Providers page draws them
//! (`providers::window_line`), and a link to that page. The rows are plain
//! functions of the read, tested with no screen.

use std::fmt::Display;

use chrono::{DateTime, TimeZone};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, MouseDownEvent, ParentElement, Styled, Window,
    div, px, rems,
};
use gpui_kit::component::{
    Sizable as _, ThemeStyled as _,
    button::{Button, ButtonVariants as _},
};

use super::Footplate;
use super::agents::kit_hang;
use super::providers::{
    WindowRow, as_of_line, login_words, provider_label, window_line, window_row,
};
use super::ui::kit_link;
use super::yard::YardEntry;
use crate::api::{ProviderStatus, Providers};
use crate::model::Model;
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_META};

/// The panel's width.
const USAGE_WIDE: f32 = 340.;
const USAGE_SPOT: &str = "usage chip";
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
    /// The read failed: the panel says so in place of windows.
    pub unread: bool,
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
            let unread = !limits.unknown.is_empty();
            if windows.is_empty() && !unread {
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

/// What the chip says: the window used furthest, one used up before any
/// other, as `Claude 5h 62%`; `Usage` where no window says a percent.
pub(crate) fn usage_peak(rows: &[UsageOf]) -> String {
    rows.iter()
        .flat_map(|row| row.windows.iter().map(move |window| (row, window)))
        .filter(|(_, window)| window.used_up || window.percent.is_some())
        .max_by_key(|(_, window)| (window.used_up, window.percent))
        .map_or_else(
            || "Usage".to_string(),
            |(row, window)| format!("{} {} {}", row.label, window.label, window.amount()),
        )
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
        let button = Button::new(USAGE_SPOT)
            .debug_selector(|| USAGE_SPOT.to_string())
            .ghost()
            .small()
            .label(usage_peak(&rows))
            .tooltip("Provider usage")
            .tab_stop(false)
            .on_click(cx.listener(|this, _, _, cx| {
                this.usage_open = !this.usage_open;
                cx.notify();
            }));
        let panel = self
            .usage_open
            .then(|| self.usage_panel(&rows, palette, cx));
        Some(kit_hang(
            div().flex_none().child(button),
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
            let mut windows = div().flex().flex_wrap().gap_x_1().gap_y_1().min_w_0();
            for (n, window) in row.windows.iter().enumerate() {
                windows = windows.child(window_line(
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
                    .children(row.unread.then(|| faint(NOT_READ.to_string())))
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
        assert_eq!(usage_peak(&rows), "claude 5h 62%");

        // One used up stands before a higher percent, and a failed read has
        // a row that says so.
        status.limits[1].windows[0].used_percent = Some(100.);
        status.limits[1].windows[0].resets_at = (now + chrono::TimeDelta::minutes(30)).to_rfc3339();
        status.limits[2].unknown = "exit status 1".into();
        let rows = usage_rows(&status, None, &now);
        assert_eq!(usage_peak(&rows), "codex 5h used up");
        assert!(rows[2].unread && rows[2].windows.is_empty());

        // Two logins of one provider are told apart.
        status
            .limits
            .push(limits("claude", "env:abc", vec![window("5h", Some(5.))]));
        let rows = usage_rows(&status, None, &now);
        assert_ne!(rows[0].label, rows[3].label);
        assert!(rows[0].label.starts_with("claude "));

        assert_eq!(usage_peak(&[]), "Usage");
    }
}
