//! The Providers page of the Agents view, by account: a band for each
//! provider, and in it a line for each sign-in the yard has there, with its
//! lamp, its name, its usage windows, its harness, who runs on it, and a ⋯
//! and a switch of its own. A provider with one account is one line, the
//! account's name under the provider's.
//!
//! A yard from before it told its accounts is drawn by provider, as
//! [`super::providers`] has it, whose pieces (a usage window, a lamp, a step's
//! button, the menu's entries, a pull) this page uses. The rows and their
//! words are plain functions of the reads, tested with no screen.

use std::fmt::Display;

use chrono::{DateTime, Local, TimeZone};
use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rems,
};
use gpui_kit::component::tooltip::Tooltip;

use super::Footplate;
use super::agents::{
    CAPTION, CAPTION_LINE, Tone, band_shell, dots_control, failed_edge, kit_hang, menu_frame,
    switch_control, why_panel,
};
use super::providers::{
    BandActs, LIMITS, Lamp, LampCounts, NO_PROVIDER, OVER_PACE, PageActs, USAGE_NOT_READ,
    VALUE_LINE, ago, as_of_line, band_lamp, can_sign_in, caption, cause_color, counted, kind_fix,
    label, lamp, need_words, next, quiet, stayed, step_control, still_on, window_line, window_row,
};
use super::ui::text_measured;
use crate::api::{Account, ProviderKind, ProviderLimits, ProviderStatus, Providers};
use crate::model::{Model, Need, ProviderStep, account_limits};
use crate::select;
use crate::theme::{Palette, TYPE_CODE, TYPE_LABEL, TYPE_META};

/// What the page says of a yard with no account at all.
const NO_ACCOUNT: &str = "No account yet. Sign in to an agent under Harnesses.";

/// What stands under the name of an account that nothing runs on.
const IDLE: &str = "nothing runs on it yet";

/// What settles whose an account is whose provider nothing says.
const SETTLES: &str = "choose a model, or set provider";

/// The states of an account with no windows, but for [`USAGE_NOT_READ`]; and
/// what stands under the pointer on the first.
const BY_USE: &str = "billed by use";
const NOT_KNOWN: &str = "limits not known";
const KEY_COSTS: &str = "A key: it costs money as it runs, and nothing here will stop it.";

/// The frame's measures of an account's line, in rems where text sets them
/// (its pixels over 16): the lamp's cell, the least of the name's, the
/// harness's, who runs on it, and the right end's. The windows' cell holds
/// as many windows as the page's fullest line has, three at the most, so that
/// what follows begins in one place down the page.
const LAMP_CELL: f32 = 22. / 16.;
const NAME_LEAST: f32 = 150. / 16.;
const HARNESS_CELL: f32 = 112. / 16.;
const USES_CELL: f32 = 126. / 16.;
const END_CELL: f32 = 84. / 16.;
const MOST_WINDOWS: usize = 3;

/// A window at the least, and at the least in a narrow line, in rems; the
/// gaps between two, and between a limits line and its button, in pixels.
const WINDOW_LEAST: f32 = 116. / 16.;
const WINDOWS_GAP: f32 = 16.;
const WINDOWS_GAP_NARROW: f32 = 12.;
const WINDOW_NARROW: f32 = 110. / 16.;
const LOST_GAP: f32 = 10.;

/// A line's least height and the room over and under it, in pixels.
const LINE_HIGH: f32 = 50.;
const LINE_PAD: f32 = 6.;

/// The windows' cell for lines of up to `windows` of them, in rems: two at
/// the least, which also holds the words of a lost sign-in.
fn windows_cell(windows: usize) -> f32 {
    let windows = windows.clamp(2, MOST_WINDOWS) as f32;
    windows * WINDOW_LEAST + (windows - 1.) * WINDOWS_GAP / 16. + 1.25
}

/// The least pane the lines stand on one line in, in rems, by the most
/// windows of a line: the pane's sides (24 pixels each), the band's padding
/// (12 each), its edge and the cells.
pub(crate) fn accounts_least(windows: usize) -> f32 {
    3. + 1.5
        + 2. / 16.
        + LAMP_CELL
        + NAME_LEAST
        + windows_cell(windows)
        + HARNESS_CELL
        + USES_CELL
        + END_CELL
}

/// The most windows an account of the yard's has, from one source or more.
pub(crate) fn most_windows(providers: &Providers, status: Option<&ProviderStatus>) -> usize {
    let windows = |account| -> usize {
        (status.iter())
            .flat_map(|status| account_limits(account, status))
            .map(|limits| limits.windows.len())
            .sum()
    };
    (providers.accounts().iter())
        .map(windows)
        .max()
        .unwrap_or_default()
}

/// The list's count: how many accounts, and how many need the person.
pub(crate) fn accounts_count(accounts: usize, needing: usize) -> String {
    let have = match accounts {
        0 => return "no account yet".to_string(),
        n => counted(n, "account", "accounts"),
    };
    match needing {
        0 => have,
        1 => format!("{have} \u{b7} 1 needs you"),
        n => format!("{have} \u{b7} {n} need you"),
    }
}

/// What an account's line is known by, to its menu, its switch and the keys:
/// the three things that make it one account.
pub(crate) fn account_key(account: &Account) -> String {
    format!(
        "account {} {} {}",
        account.provider, account.kind, account.login
    )
}

/// Whether the yard can lead this sign-in: the machine's own of a harness
/// that has a way to sign in, or the operator's key file. The step by harness
/// acts on that one and no other.
fn led(account: &Account, kind: Option<&ProviderKind>, operator: &str) -> bool {
    kind.is_some_and(can_sign_in)
        && match account.way.as_str() {
            "program" => true,
            "key" => account.user == operator,
            _ => false,
        }
}

/// What the acts of each account's line reach, in the page's order. Its
/// switch stands on until every group of it is paused, and there is none
/// where no group runs on it.
pub(crate) fn account_acts(
    providers: &Providers,
    status: Option<&ProviderStatus>,
    operator: &str,
) -> Vec<BandActs> {
    let paused = |group: &String| {
        status.is_some_and(|status| status.paused.iter().any(|paused| paused.group == *group))
    };
    (providers.accounts().iter())
        .map(|account| {
            let kind = kind_of(providers, account);
            BandActs {
                key: account_key(account),
                groups: account.groups.clone(),
                step_groups: vec![(account.kind.clone(), account.groups.clone())],
                switch: (!account.groups.is_empty())
                    .then(|| (account.kind.clone(), !account.groups.iter().all(paused))),
                turns: Vec::new(),
                sign_ins: (kind.filter(|kind| led(account, Some(kind), operator)))
                    .map(|kind| (kind.kind.clone(), label(kind).to_string()))
                    .into_iter()
                    .collect(),
                removes: Vec::new(),
            }
        })
        .collect()
}

fn kind_of<'a>(providers: &'a Providers, account: &Account) -> Option<&'a ProviderKind> {
    (providers.kinds.iter()).find(|kind| kind.kind == account.kind)
}

/// Who runs on an account: `4 groups`, `1 group · 1 crew`, `1 crew`, with
/// how many of its groups are paused where some are and not all; nothing
/// where nobody does.
fn uses(account: &Account, paused: &[&str]) -> String {
    let groups = account.groups.len();
    let held = (account.groups.iter())
        .filter(|name| paused.contains(&name.as_str()))
        .count();
    [
        (groups > 0).then(|| counted(groups, "group", "groups")),
        (held > 0 && held < groups).then(|| format!("{held} paused")),
        (!account.crew.is_empty()).then(|| format!("{} crew", account.crew.len())),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

/// The one quiet line under an account's name that needs saying: that it is
/// off, with the crew that goes on, since off pauses groups and no crew
/// member; why its login cannot be told; what settles whose it is; or that
/// nothing runs on it.
fn line_under(account: &Account, off: bool) -> Option<String> {
    let idle = account.groups.is_empty() && account.crew.is_empty();
    match off {
        true => Some(match account.crew.is_empty() {
            true => "off".to_string(),
            false => still_on(&account.crew),
        }),
        false if !account.unknown.is_empty() => Some(account.unknown.clone()),
        false if account.provider.is_empty() => Some(SETTLES.to_string()),
        false => idle.then(|| IDLE.to_string()),
    }
}

/// Where a lost sign-in the yard cannot lead was set, and so where to sign in
/// again: another user's key by its name, else the env file of who runs on
/// it.
fn set_by(account: &Account) -> String {
    let whose = match account.way.as_str() {
        "key" => account.name.clone(),
        _ => {
            let who: Vec<&str> = (account.groups.iter().chain(&account.crew))
                .map(String::as_str)
                .collect();
            format!("the env file of {}", who.join(", "))
        }
    };
    format!("Set by {whose}: sign in again on the yard's machine")
}

/// What stands under `Limits` where an account has no windows, or beside the
/// ones it has: its words, whether they are of a lost sign-in, and why, for
/// under the pointer.
#[derive(Debug, PartialEq, Eq)]
struct Said {
    words: String,
    lost: bool,
    tip: Option<String>,
}

/// The words of an account's Limits cell. A lost sign-in is all it says, and
/// where the yard cannot lead it, whose it is and what to do. A key is billed
/// by use. Then each source that failed, in its own words with its name
/// before them; and where no source has a window to draw, that the limits are
/// not known, since a source answered with none or no source reads them. An
/// account whose source has told nothing yet says nothing.
fn limits_said<Tz: TimeZone>(
    account: &Account,
    limits: &[&ProviderLimits],
    led: bool,
    now: &DateTime<Tz>,
) -> Vec<Said>
where
    Tz::Offset: Display,
{
    let quiet = |words: &str, tip: String| Said {
        words: words.to_string(),
        lost: false,
        tip: Some(tip),
    };
    if account.signed_in == "lost" {
        let lost = match ago(&account.lost_at, now).as_str() {
            "" => "sign-in lost".to_string(),
            ago => format!("sign-in lost {ago}"),
        };
        return vec![Said {
            words: match led {
                true => lost,
                false => format!("{lost}. {}", set_by(account)),
            },
            lost: true,
            tip: None,
        }];
    }
    if account.by == "key" && account.sources.is_empty() {
        return vec![quiet(BY_USE, KEY_COSTS.to_string())];
    }
    let provider = &account.label;
    if account.sources.is_empty() {
        return vec![quiet(
            NOT_KNOWN,
            match provider.is_empty() {
                true => SETTLES.to_string(),
                false => format!("No source of this yard reads {provider}'s limits."),
            },
        )];
    }
    let mut said: Vec<Said> = (limits.iter())
        .filter(|limits| !limits.unknown.is_empty())
        .map(|limits| {
            // The yard's own failures name the source already.
            let named = format!("source {}: ", limits.source);
            let why = limits.unknown.strip_prefix(&named);
            let why = why.unwrap_or(&limits.unknown);
            quiet(USAGE_NOT_READ, format!("{}: {why}", limits.source))
        })
        .collect();
    let drawn = limits
        .iter()
        .any(|limits| !windows_of(limits, now).is_empty());
    if said.is_empty()
        && !drawn
        && let Some(answered) = limits.first()
    {
        let source = &answered.source;
        said.push(quiet(
            NOT_KNOWN,
            format!("{source} answered with no limits for {provider}."),
        ));
    }
    said
}

/// The windows of one answer that have something to draw.
fn windows_of<Tz: TimeZone>(
    limits: &ProviderLimits,
    now: &DateTime<Tz>,
) -> Vec<super::providers::WindowRow>
where
    Tz::Offset: Display,
{
    (limits.windows.iter())
        .map(|window| window_row(window, now))
        .filter(|shown| {
            !(shown.label.is_empty() && shown.percent.is_none() && shown.reset.is_empty())
        })
        .collect()
}

/// One account's line as it stands: what the reads say of it and what its
/// acts can reach.
struct Line<'a> {
    account: &'a Account,
    kind: Option<&'a ProviderKind>,
    needs: Vec<Need<'a>>,
    limits: Vec<&'a ProviderLimits>,
    acts: BandActs,
    /// Its switch as it stands, a pull before its answer too.
    on: Option<bool>,
    failed: bool,
    lamp: Lamp,
}

impl Line<'_> {
    fn off(&self) -> bool {
        self.on == Some(false)
    }

    /// The plan after the name: the first answer's that names one.
    fn plan(&self) -> Option<&str> {
        (self.limits.iter())
            .map(|row| row.plan.as_str())
            .find(|plan| !plan.is_empty())
    }
}

/// Whether a refused step is this account's: off and on by the groups they
/// named, and a sign-in by the harness whose login it is.
fn failed_here(failed: Option<(&str, ProviderStep, &[String], &str)>, acts: &BandActs) -> bool {
    failed.is_some_and(|(kind, step, groups, _)| match step {
        ProviderStep::Off | ProviderStep::On => {
            !groups.is_empty() && acts.groups_for(kind) == Some(groups)
        }
        _ => acts.sign_ins.iter().any(|(held, _)| held == kind),
    })
}

/// The page: a band for each provider, in the yard's order, its accounts on
/// lines of their own where it has several, and their lamps counted for the
/// head's pills. Where the pane is `narrow` a line wraps to three: the name
/// with the ⋯ and the switch, the windows, and the harness with who runs on
/// it.
pub(crate) fn accounts_page(
    body: Stateful<Div>,
    model: &Model,
    providers: &Providers,
    narrow: bool,
    page: PageActs<'_>,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> (Stateful<Div>, LampCounts) {
    let now = Local::now();
    let status = model.provider_status();
    let paused: Vec<&str> = (status.iter())
        .flat_map(|status| &status.paused)
        .map(|paused| paused.group.as_str())
        .collect();
    let needing = model
        .accounts_needing(&now.with_timezone(&chrono::Utc))
        .unwrap_or_default();
    if needing.is_empty() {
        let words = NO_ACCOUNT.to_string();
        return (
            body.child(quiet("providers no account", words, palette)),
            LampCounts::default(),
        );
    }
    let mut counts = LampCounts::default();
    let mut lines: Vec<Line> = Vec::new();
    for ((account, needs), acts) in
        (needing.into_iter()).zip(account_acts(providers, status, model.me()))
    {
        let limits = (status.map(|status| account_limits(account, status))).unwrap_or_default();
        let on = acts.switch.as_ref().map(|(kind, read)| match page.pulled {
            Some((pulled, groups, on)) if pulled == kind && *groups == account.groups => *on,
            _ => *read,
        });
        let failed = failed_here(page.failed, &acts);
        // Nothing burns an account that is off or that nobody runs on, so its
        // pace needs nobody.
        let hollow = on == Some(false) || (account.groups.is_empty() && account.crew.is_empty());
        let over = !hollow && over_pace(&limits, &now);
        let held: Vec<&Need> = needs.iter().collect();
        let lamp = band_lamp(&held, failed || over, hollow);
        counts.count(lamp);
        lines.push(Line {
            kind: kind_of(providers, account),
            account,
            needs,
            limits,
            acts,
            on,
            failed,
            lamp,
        });
    }
    let windows = most_windows(providers, status);
    let mut bands = div().flex_none().flex().flex_col().gap_1p5();
    for lines in lines.chunk_by(|a, b| a.account.label == b.account.label) {
        let head = match lines[0].account.label.as_str() {
            "" => NO_PROVIDER,
            label => label,
        };
        let several = lines.len() > 1;
        let selector = format!("providers block {head}");
        let red = lines.iter().any(|line| line.lamp == Lamp::Failed);
        let focused = !several && page.focused == Some(lines[0].acts.key.as_str());
        let mut band =
            band_shell(selector.clone(), Tone::Plain, palette).map(|shell| match (red, focused) {
                (true, _) => shell.border_color(failed_edge(palette)),
                (false, true) => shell.border_color(palette.accent),
                (false, false) => shell,
            });
        if several {
            band = band.child(
                provider_name(head, cx)
                    .pt_2()
                    .pr_3()
                    .pl(rems(LAMP_CELL + if narrow { 0.625 } else { 0.75 })),
            );
        }
        for (at, line) in lines.iter().enumerate() {
            let solo = (!several).then_some(head);
            let row = account_line(
                line, solo, windows, narrow, model, &paused, &page, &now, palette, cx,
            );
            // The walked line of a band of several has the accent round it,
            // over the line, so that nothing in it moves.
            let walked = several && page.focused == Some(line.acts.key.as_str());
            band = band.child(
                row.relative()
                    .when(at > 0, |el| el.border_t_1().border_color(palette.line))
                    .when(walked, |el| {
                        let selector = format!("providers walked {}", line.acts.key);
                        el.child(
                            div()
                                .debug_selector(move || selector.clone())
                                .absolute()
                                .inset_0()
                                .border_1()
                                .border_color(palette.accent),
                        )
                    }),
            );
        }
        bands = bands.child(band);
    }
    (body.child(bands), counts)
}

fn over_pace<Tz: TimeZone>(limits: &[&ProviderLimits], now: &DateTime<Tz>) -> bool
where
    Tz::Offset: Display,
{
    (limits.iter().flat_map(|limits| &limits.windows)).any(|window| window_row(window, now).over())
}

/// A provider's name, in the code face.
fn provider_name(head: &str, cx: &Context<Footplate>) -> Div {
    div()
        .min_w_0()
        .truncate()
        .overflow_hidden()
        .text_size(rems(TYPE_LABEL))
        .line_height(rems(VALUE_LINE))
        .font_weight(FontWeight::MEDIUM)
        .when_some(select::mono(cx), |el, mono| el.font_family(mono))
        .child(text_measured(
            &format!("providers head {head}"),
            head.to_string(),
        ))
}

/// One account's line. `solo` is the provider's name where this account is
/// its only one, which then stands over the account's.
#[allow(clippy::too_many_arguments)]
fn account_line(
    line: &Line<'_>,
    solo: Option<&str>,
    windows: usize,
    narrow: bool,
    model: &Model,
    paused: &[&str],
    page: &PageActs<'_>,
    now: &DateTime<Local>,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let key = line.acts.key.clone();
    let mono = select::mono(cx);
    let light = {
        let selector = format!("providers {key} lamp {:?}", line.lamp);
        div()
            .flex_none()
            .w(rems(LAMP_CELL))
            .flex()
            .items_center()
            .child(lamp(line.lamp, palette).debug_selector(move || selector.clone()))
    };
    let name = name_cell(line, solo, model, now, palette, cx);
    let limits = limits_cell(line, narrow, model, now, mono.as_ref(), palette, cx);
    let harness = line.kind.map_or(line.account.kind.as_str(), label);
    let uses = uses(line.account, paused);
    let harness = text_measured(&format!("providers {key} harness"), harness.to_string());
    let harness = div()
        .min_w_0()
        .truncate()
        .overflow_hidden()
        .text_size(rems(TYPE_CODE))
        .line_height(rems(VALUE_LINE))
        .when(line.off(), |el| el.text_color(palette.faint))
        .when_some(mono.clone(), |el, mono| el.font_family(mono))
        .child(harness);
    let who = |words: String| {
        div()
            .min_w_0()
            .text_size(rems(TYPE_CODE))
            .line_height(rems(VALUE_LINE))
            .text_color(palette.faint)
            .child(text_measured(&format!("providers {key} uses"), words))
    };
    let end = line_end(line, narrow, model, page, palette, cx);
    let selector = format!("providers {key}");
    let row = div()
        .debug_selector(move || selector.clone())
        .w_full()
        .min_h(px(LINE_HIGH))
        .flex();
    match narrow {
        true => row
            .flex_col()
            .gap_1p5()
            .px_2p5()
            .py_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(light)
                    .child(name)
                    .child(end),
            )
            .child(div().pl(rems(LAMP_CELL)).child(limits))
            .child(
                div()
                    .pl(rems(LAMP_CELL))
                    .flex()
                    .gap_2()
                    .child(harness.flex_none())
                    .when(!uses.is_empty(), |el| {
                        el.child(who(format!("\u{b7} {uses}")))
                    }),
            ),
        false => row
            .items_center()
            .px_3()
            .py(px(LINE_PAD))
            .child(light)
            .child(name)
            .child(limits.flex_none().w(rems(windows_cell(windows))))
            .child(
                div()
                    .flex_none()
                    .w(rems(HARNESS_CELL))
                    .pr_2()
                    .child(caption("Harness", palette))
                    .child(harness),
            )
            .child(
                div()
                    .flex_none()
                    .w(rems(USES_CELL))
                    .pr_2()
                    .child(caption("\u{a0}", palette))
                    .child(who(uses)),
            )
            .child(end),
    }
}

/// An account's name with its plan after it, which gives up its room first,
/// and under it the one line that needs saying, or what turned the lamp red
/// where the Limits cell does not say it.
fn name_cell(
    line: &Line<'_>,
    solo: Option<&str>,
    model: &Model,
    now: &DateTime<Local>,
    palette: Palette,
    cx: &Context<Footplate>,
) -> Stateful<Div> {
    let key = &line.acts.key;
    let account = line.account;
    let first = line.needs.first();
    let none = Providers::default();
    let cause = match first {
        Some(Need::SignedOut { .. }) => None,
        Some(need) => Some(need_words(need, model.providers().unwrap_or(&none), now)),
        None => (!line.failed && line.lamp == Lamp::Failed).then(|| OVER_PACE.to_string()),
    };
    let under = match line_under(account, line.off()) {
        Some(words) => Some((words, palette.faint)),
        None => cause.map(|words| (words, cause_color(first, palette))),
    };
    // The line may be cut where the cell is too narrow for it.
    let mut tip = account.name.clone();
    if let Some(plan) = line.plan() {
        tip = format!("{tip} \u{b7} plan {plan}");
    }
    if let Some((words, _)) = &under {
        tip = format!("{tip}: {words}");
    }
    let selector = format!("providers {key} name cell");
    let mono = select::mono(cx);
    let plan = line.plan().map(|plan| {
        div()
            .min_w_0()
            .flex_1()
            .truncate()
            .overflow_hidden()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(text_measured(
                &format!("providers {key} plan"),
                plan.to_string(),
            ))
    });
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_1()
        .min_w_0()
        .pr_3()
        .flex()
        .flex_col()
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .children(solo.map(|head| {
            provider_name(head, cx).when(line.off(), |el| el.text_color(palette.faint))
        }))
        .child(
            div()
                .min_w_0()
                .flex()
                .items_baseline()
                .gap_2()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(
                    div()
                        .debug_selector({
                            let selector = format!("providers {key} name");
                            move || selector.clone()
                        })
                        .flex_none()
                        .max_w_full()
                        .truncate()
                        .overflow_hidden()
                        .line_height(rems(VALUE_LINE))
                        .map(|el| match solo {
                            Some(_) => el.text_size(rems(TYPE_META)).text_color(palette.faint),
                            None => el
                                .text_size(rems(TYPE_LABEL))
                                .font_weight(FontWeight::MEDIUM)
                                .when(line.off(), |el| el.text_color(palette.faint)),
                        })
                        .when_some(mono, |el, mono| el.font_family(mono))
                        .child(text_measured(
                            &format!("providers {key} name words"),
                            account.name.clone(),
                        )),
                )
                .children(plan),
        )
        .children(under.map(|(words, color)| {
            div()
                .min_w_0()
                .truncate()
                .overflow_hidden()
                .text_size(rems(CAPTION))
                .line_height(rems(CAPTION_LINE))
                .text_color(color)
                .child(text_measured(&format!("providers {key} under"), words))
        }))
}

/// An account's limits: each window of each of its sources, the source's name
/// before its windows' labels where several answer, and `Limits` over what
/// stands for the ones there are not ([`limits_said`]), with Sign in again
/// beside a lost sign-in the yard can lead.
fn limits_cell(
    line: &Line<'_>,
    narrow: bool,
    model: &Model,
    now: &DateTime<Local>,
    mono: Option<&SharedString>,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let key = &line.acts.key;
    let account = line.account;
    let led = line.acts.sign_ins.first();
    let said = limits_said(account, &line.limits, led.is_some(), now);
    let lost = said.iter().any(|said| said.lost);
    let mut windows = div()
        .min_w_0()
        .flex()
        .flex_wrap()
        .gap_y_1()
        .gap_x(px(match narrow {
            true => WINDOWS_GAP_NARROW,
            false => WINDOWS_GAP,
        }));
    let several = line.limits.len() > 1;
    for limits in line.limits.iter().filter(|_| !lost) {
        for (at, mut shown) in windows_of(limits, now).into_iter().enumerate() {
            if several {
                shown.label = format!("{} {}", limits.source, shown.label);
            }
            let selector = format!("providers {key} window {} {at}", limits.source);
            let told = as_of_line(&limits.at, now);
            let window = window_line(&shown, &told, selector, mono, palette);
            windows = windows.child(window.w_auto().min_w(rems(match narrow {
                true => WINDOW_NARROW,
                false => WINDOW_LEAST,
            })));
        }
    }
    let lines = said.into_iter().enumerate().map(|(at, said)| {
        let selector = format!("providers {key} limits {at}");
        div()
            .id(SharedString::from(selector.clone()))
            .min_w_0()
            .text_size(rems(TYPE_CODE))
            .line_height(rems(VALUE_LINE))
            .text_color(match said.lost {
                true => cause_color(None, palette),
                false => palette.faint,
            })
            .child(text_measured(&selector, said.words))
            .when_some(said.tip, |el, tip| {
                el.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
            .debug_selector(move || selector.clone())
            .into_any_element()
    });
    let lines: Vec<AnyElement> = lines.collect();
    let button = led.filter(|_| lost).map(|(kind, _)| {
        let step = next(kind, ProviderStep::SignInAgain, &model.step_cards());
        let words = ProviderStep::SignInAgain.label().to_string();
        let out = model.provider_step_out().is_some();
        step_control(key, kind, &step, words, out, palette, cx)
    });
    div()
        .min_w_0()
        .pr_2()
        .flex()
        .flex_col()
        .gap_y_1()
        .child(windows)
        .when(!lines.is_empty(), |el| {
            el.child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(LOST_GAP))
                    .child(
                        div()
                            .min_w_0()
                            .child(caption(LIMITS, palette))
                            .children(lines),
                    )
                    .children(button),
            )
        })
}

/// A line's right end: its ⋯ and its switch, each with what floats from it.
/// A line with no switch keeps its room, so that every ⋯ stands under the
/// other.
fn line_end(
    line: &Line<'_>,
    narrow: bool,
    model: &Model,
    page: &PageActs<'_>,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let key = line.acts.key.clone();
    let out = model.provider_step_out().is_some();
    let mut why = page.failed.filter(|_| line.failed).map(|failed| {
        let (_, step, _, words) = failed;
        let heading = match (step, line.kind) {
            (ProviderStep::Off | ProviderStep::On, _) | (_, None) => {
                stayed(&line.account.name, step)
            }
            (_, Some(kind)) => stayed(label(kind), step),
        };
        // A sign-in fixes only the login the yard can lead.
        let fix = (line.kind)
            .and_then(|kind| {
                kind_fix(
                    kind,
                    &line.needs,
                    model.provider_status(),
                    &model.step_cards(),
                )
            })
            .filter(|(_, next, _)| {
                next.step == ProviderStep::Install || !line.acts.sign_ins.is_empty()
            });
        why_panel(format!("providers {key}"), heading, words, fix, palette, cx)
    });
    let open = page.open == Some(key.as_str());
    let menu = (open.then_some(page.menu.cloned()).flatten())
        .map(|popup| menu_frame(format!("providers menu list {key}"), popup, cx));
    let dots = dots_control(
        format!("providers menu {key}"),
        open,
        cx.listener({
            let key = key.clone();
            move |this, _, _, cx| this.toggle_providers_menu(&key, cx)
        }),
    );
    let switch_why = line.on.and_then(|_| why.take());
    let end = div()
        .flex_none()
        .when(!narrow, |el| el.w(rems(END_CELL)))
        .flex()
        .items_center()
        .justify_end()
        .gap_2p5()
        .child(kit_hang(
            dots,
            format!("providers menu {key}"),
            page.spots,
            menu.or(why),
        ));
    let Some(on) = line.on else {
        return end.child(div().flex_none().w(px(SWITCH_WIDE)));
    };
    let tip = match on {
        true => "on: pull to turn it off",
        false => "off: pull to turn it on",
    };
    let (kind, groups) = (line.account.kind.clone(), line.account.groups.clone());
    let click = (!out).then(|| {
        cx.listener(move |this, _: &bool, window, cx| {
            // As the bands by provider: a press leaves the window's keys be.
            window.focus(&this.focus, cx);
            this.pull_provider(&kind, &groups, !on, cx);
        })
    });
    let selector = format!("providers switch {key}");
    let switch = switch_control(selector.clone(), on, tip.to_string(), click);
    end.child(kit_hang(
        div().relative().flex_none().child(switch),
        selector,
        page.spots,
        switch_why,
    ))
}

/// The kit's small switch, in pixels: what its place keeps in a line that has
/// none.
const SWITCH_WIDE: f32 = 28.;

/// The page's key hint bar: what the keys do on its lines, of which `acts`
/// are the acts. No line has a switch where only crew run on the accounts.
pub(crate) fn bar_keys(acts: &[BandActs]) -> Vec<(&'static str, &'static str)> {
    if acts.is_empty() {
        return vec![("tab", "next entry")];
    }
    let mut keys = match acts.iter().any(|acts| acts.switch.is_some()) {
        true => vec![("tab", "switch"), ("space", "pull")],
        false => vec![("tab", "account")],
    };
    keys.extend([(".", "menu"), ("G", "its groups")]);
    keys
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn account(way: &str, by: &str, sources: &[&str]) -> Account {
        Account {
            provider: "zai".into(),
            label: "zai".into(),
            kind: "opencode".into(),
            login: "ambient".into(),
            name: "ada's key".into(),
            way: way.into(),
            by: by.into(),
            user: "ada".into(),
            sources: sources.iter().map(|source| source.to_string()).collect(),
            groups: vec!["drafts".into(), "scouts".into()],
            ..Account::default()
        }
    }

    fn answered(source: &str, unknown: &str) -> ProviderLimits {
        ProviderLimits {
            source: source.into(),
            unknown: unknown.into(),
            ..ProviderLimits::default()
        }
    }

    /// Why an account has no windows is under the pointer in the design's
    /// words, with the real source and provider in them.
    #[test]
    fn an_account_with_no_windows_says_why_under_the_pointer() {
        let now = Utc::now();
        let said = |account: &Account, limits: &[&ProviderLimits]| -> Vec<(String, String)> {
            (limits_said(account, limits, false, &now).into_iter())
                .map(|said| (said.words, said.tip.unwrap_or_default()))
                .collect()
        };
        let one = |words: &str, tip: &str| vec![(words.to_string(), tip.to_string())];
        assert_eq!(
            said(&account("key", "key", &[]), &[]),
            one(
                "billed by use",
                "A key: it costs money as it runs, and nothing here will stop it."
            )
        );
        let unread = account("program", "login", &[]);
        assert_eq!(
            said(&unread, &[]),
            one(
                "limits not known",
                "No source of this yard reads zai's limits."
            )
        );
        let read = account("program", "login", &["codexbar"]);
        assert_eq!(
            said(&read, &[&answered("codexbar", "")]),
            one(
                "limits not known",
                "codexbar answered with no limits for zai."
            )
        );
        // The yard's own failures begin with the source, which stands once.
        for why in ["source codexbar: 401, not signed in", "401, not signed in"] {
            assert_eq!(
                said(&read, &[&answered("codexbar", why)]),
                one("usage not read", "codexbar: 401, not signed in")
            );
        }
        // A source that has told nothing yet says nothing.
        assert!(said(&read, &[]).is_empty());
    }

    /// A lost sign-in the yard can lead says when; any other says whose it is
    /// and where to sign in, and takes the place of everything else.
    #[test]
    fn a_lost_sign_in_says_where_to_sign_in_where_the_yard_cannot() {
        let now = Utc::now();
        let words = |account: &Account, led: bool| {
            let said = limits_said(account, &[&answered("codexbar", "401")], led, &now);
            assert!(said.len() == 1 && said[0].lost);
            said[0].words.clone()
        };
        let mut lost = account("env_file", "login", &["codexbar"]);
        lost.signed_in = "lost".into();
        lost.lost_at = (now - chrono::TimeDelta::minutes(125)).to_rfc3339();
        assert_eq!(words(&lost, true), "sign-in lost 2h ago");
        assert_eq!(
            words(&lost, false),
            "sign-in lost 2h ago. Set by the env file of drafts, scouts: \
             sign in again on the yard's machine"
        );
        lost.way = "key".into();
        lost.lost_at.clear();
        assert_eq!(
            words(&lost, false),
            "sign-in lost. Set by ada's key: sign in again on the yard's machine"
        );
    }

    /// The yard leads the machine's own sign-in and the operator's key, of a
    /// harness it can sign in to, and no other's.
    #[test]
    fn the_yard_leads_the_machines_sign_in_and_the_operators_key_alone() {
        let kind = |ways: &[&str]| ProviderKind {
            kind: "claude".into(),
            installed: Some(true),
            ways: ways.iter().map(|way| way.to_string()).collect(),
            ..ProviderKind::default()
        };
        let can = kind(&["login"]);
        for (way, operator, held) in [
            ("program", "jo", true),
            ("key", "ada", true),
            ("key", "jo", false),
            ("env_file", "ada", false),
            ("env_command", "ada", false),
            ("", "ada", false),
        ] {
            let account = account(way, "login", &[]);
            assert_eq!(
                led(&account, Some(&can), operator),
                held,
                "{way} {operator}"
            );
        }
        let machine = account("program", "login", &[]);
        assert!(!led(&machine, None, "ada"));
    }

    #[test]
    fn who_runs_on_an_account_is_counted_with_the_paused() {
        let mut held = account("program", "login", &[]);
        assert_eq!(uses(&held, &[]), "2 groups");
        assert_eq!(uses(&held, &["drafts"]), "2 groups \u{b7} 1 paused");
        assert_eq!(uses(&held, &["drafts", "scouts"]), "2 groups");
        held.crew = vec!["shaper".into(), "yardmaster".into()];
        assert_eq!(uses(&held, &["other"]), "2 groups \u{b7} 2 crew");
        assert_eq!(
            line_under(&held, true).as_deref(),
            Some("off \u{b7} shaper, yardmaster still run on it")
        );
        assert_eq!(line_under(&held, false), None);
        held.unknown = "the env file line 1: want KEY=VALUE".into();
        assert_eq!(line_under(&held, false), Some(held.unknown.clone()));
        held.groups.clear();
        held.crew.clear();
        held.unknown.clear();
        assert_eq!(uses(&held, &[]), "");
        assert_eq!(line_under(&held, false).as_deref(), Some(IDLE));
    }

    #[test]
    fn the_list_counts_accounts_and_the_ones_that_need_the_person() {
        for (accounts, needing, words) in [
            (0, 0, "no account yet"),
            (1, 0, "1 account"),
            (1, 1, "1 account \u{b7} 1 needs you"),
            (6, 2, "6 accounts \u{b7} 2 need you"),
        ] {
            assert_eq!(accounts_count(accounts, needing), words);
        }
    }

    /// Two windows stand on one line at 1200 pixels, and three from 1280.
    #[test]
    fn a_line_fits_its_windows_in_the_frames_pane() {
        assert!(accounts_least(2) * 16. <= 916.);
        assert!(accounts_least(3) * 16. <= 996.);
        assert!(accounts_least(0) * 16. > 676.);
        assert_eq!(accounts_least(3), accounts_least(9));
    }
}
