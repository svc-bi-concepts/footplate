//! The Harnesses page of the Agents view: each harness kind the yard names,
//! as a band under one of the first run's two headings, on the yard's
//! machine or not. A band has the harness's name with its maker, how far it
//! is as the first run's three lamps, how many models it lists, and at its
//! right end its ⋯, or in its place the one step it needs first, Install or
//! Sign in. Nothing is spent here, so no band has a switch. A band's models
//! open in place under it, one band's at a time, a part for each account
//! where the lists differ. The kinds the yard cannot install are one line
//! under the bands.
//!
//! The steps are [`super::providers`]'s, with its cards, its popovers and
//! its refusals. The rows are plain functions of the reads, tested with no
//! screen.

use std::fmt::Display;

use chrono::{DateTime, TimeZone, Utc};
use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rems,
};
use gpui_kit::component::tooltip::Tooltip;

use super::Footplate;
use super::agents::{
    CAPTION, CAPTION_LINE, MenuEntry, MenuMore, NAME_LINE, Tone, band_shell, dots_control,
    failed_edge, kit_hang_within, menu_frame, mono_share,
};
use super::crewrun::{levels, list_words};
use super::providers::{
    Next, can_sign_in, confirm_panel, counted, crew_accounts, group_account, idle_line, label,
    meta_line, quiet, remove_entry, row_state, sign_in_entry, step_control,
    step_lamps_with_failure, step_why, waiting,
};
use super::ui::{fold_chevron, note_chevron, text_measured};
use crate::api::{Account, ListFor, ModelRow, ProviderKind, ProviderStatus, Providers};
use crate::model::{HarnessList, Model, Need, ProviderStep, StepCard};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META};

/// The page's two headings, the first run's with the yard's machine for this
/// computer, since a yard can be somewhere else.
const HERE: &str = "On the yard's machine";
const NOT_HERE: &str = "Not on the yard's machine";

/// What a harness with no maker of its own says: it brings others' models.
const MANY: &str = "many providers";

/// What stands for the lamps of a harness whose sign-in no yard can lead.
const IN_TERMINAL: &str = "signs in in a terminal";

/// What the page says of a yard whose `Providers` does not say what is
/// installed.
const TOO_OLD: &str = "This yard is from before it said which harnesses are on its machine";

/// The frame's measures of a band, in rems (its pixels over 16): the lamps'
/// cell, the models' and the right end's, and the band's least height, in
/// pixels, inside its edge.
const LAMPS_CELL: f32 = 330. / 16.;
const MODELS_CELL: f32 = 120. / 16.;
const END_CELL: f32 = 84. / 16.;
const FACE: f32 = 50.;

/// The gap between two lamps, in pixels, and between two of a wrapped band.
const LAMPS_GAP: f32 = 16.;
const LAMPS_GAP_NARROW: f32 = 12.;

/// The least room of a band's name on one line with the rest, in rems.
const NAME_LEAST: f32 = 12.5;

/// The least pane the bands stand on one line in, in rems: the pane's sides
/// (24 pixels each), the band's padding (16 and 12) and its cells.
pub(crate) const HARNESS_LEAST: f32 =
    3. + 28. / 16. + NAME_LEAST + LAMPS_CELL + MODELS_CELL + END_CELL;

/// The columns of an open list, in rems: the frame's 140 and 200 at the
/// least, and past them what the longest value needs, up to the most.
const LABEL_LEAST: f32 = 140. / 16.;
const LABEL_MOST: f32 = 16.;
const ID_LEAST: f32 = 200. / 16.;
const ID_MOST: f32 = 21.;
const MODEL_LINE: f32 = 22. / 16.;

/// The key of a harness's band: what its menu is kept open by and what the
/// keys walk.
pub(crate) fn band_key(kind: &str) -> String {
    format!("harness {kind}")
}

/// Whether the yard says what is on its machine; one from before it said
/// has no row to draw.
pub(crate) fn told(providers: &Providers) -> bool {
    providers.kinds.is_empty() || providers.kinds.iter().any(|kind| kind.installed.is_some())
}

/// The harnesses of the page, each once and in the yard's order: the ones on
/// its machine, the ones it can install there, and the rest, which it
/// cannot.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Sections<'a> {
    pub here: Vec<&'a ProviderKind>,
    pub not_here: Vec<&'a ProviderKind>,
    pub rest: Vec<&'a ProviderKind>,
}

impl<'a> Sections<'a> {
    pub fn of(providers: &'a Providers) -> Sections<'a> {
        let mut sections = Sections::default();
        for kind in providers.kinds.iter().filter(|_| told(providers)) {
            match (kind.installed == Some(true), kind.fetch) {
                (true, _) => sections.here.push(kind),
                (false, true) => sections.not_here.push(kind),
                (false, false) => sections.rest.push(kind),
            }
        }
        sections
    }

    /// The harnesses that have a band, in the page's order.
    pub fn bands(&self) -> impl Iterator<Item = &'a ProviderKind> + use<'a, '_> {
        self.here.iter().chain(&self.not_here).copied()
    }
}

/// The list's count line: `3 on the yard's machine`.
pub(crate) fn harnesses_count(here: usize) -> String {
    format!("{here} on the yard's machine")
}

/// The line under a harness's name: who makes it, and the name people know
/// it by where its own does not hold that already, so that somebody who
/// picked "ChatGPT" on the first run finds it again.
pub(crate) fn maker_words(kind: &ProviderKind) -> String {
    let maker = match kind.maker.is_empty() {
        true => MANY,
        false => &kind.maker,
    };
    match kind.known_as.is_empty() || label(kind).contains(&kind.known_as) {
        true => maker.to_string(),
        false => format!("{maker} \u{b7} {}", kind.known_as),
    }
}

/// What a band's lamps, line and right end say.
#[derive(Debug, PartialEq)]
pub(crate) struct Harness {
    pub lit: [bool; 3],
    /// Its sign-in was lost: the lamp is in the accent's outline.
    pub lost: bool,
    /// How to sign in where the yard cannot lead it: the lamps past the
    /// first give their place to [`IN_TERMINAL`].
    pub by_hand: Option<String>,
    /// The step that stands in the place of the ⋯.
    pub step: Option<Next>,
    /// What the ⋯ menu holds besides the models.
    pub sign_in: bool,
    pub remove: bool,
}

/// The state lamp a refused step belongs to: installed, signed in, or in use.
fn failed_lamp(step: ProviderStep) -> usize {
    match step {
        ProviderStep::Install => 0,
        ProviderStep::SignIn | ProviderStep::SignInAgain | ProviderStep::Remove => 1,
        ProviderStep::Off | ProviderStep::On => 2,
    }
}

/// A harness's band. Install stands where it is not installed, and Sign in
/// where it is installed, not signed in and the yard can lead it; else the
/// ⋯, which offers Remove sign-in to every one that is signed in, a group of
/// it on or not: the yard refuses it then, and the band says why.
pub(crate) fn harness(
    kind: &ProviderKind,
    needing: &[Need],
    status: Option<&ProviderStatus>,
    cards: &[StepCard],
) -> Harness {
    let state = row_state(kind, needing, status, cards);
    let led = can_sign_in(kind);
    let lost = (state.next.as_ref()).is_some_and(|next| next.step == ProviderStep::SignInAgain);
    let step = state.next.filter(|next| match next.step {
        ProviderStep::Install => true,
        _ => led && !state.signed_in,
    });
    Harness {
        lit: [state.installed, state.signed_in && !lost, state.in_use],
        lost,
        by_hand: (state.installed && !led).then(|| {
            let name = label(kind);
            format!("start {name} in a terminal, and sign in on its own screen")
        }),
        sign_in: state.signed_in && led,
        remove: state.installed && state.signed_in,
        step,
    }
}

/// How many models a harness lists, each once over all its lists, or that it
/// lists none, or that none of its lists was read yet.
pub(crate) fn models_words(lists: &[HarnessList]) -> String {
    let mut ids: Vec<&str> = Vec::new();
    for row in lists.iter().flat_map(|list| list.rows.iter()) {
        if !ids.contains(&row.id.as_str()) {
            ids.push(&row.id);
        }
    }
    match (ids.len(), lists.iter().any(|list| !list.reading)) {
        (0, true) => "none listed".to_string(),
        (0, false) => "models not read".to_string(),
        (n, _) => counted(n, "model", "models"),
    }
}

/// One part of an open list: the accounts whose lists have the same rows.
#[derive(Debug, PartialEq)]
pub(crate) struct Part<'a> {
    pub who: Vec<&'a ListFor>,
    pub list: &'a HarnessList<'a>,
}

impl Part<'_> {
    /// The part's heading, where the lists differ: the names of the accounts
    /// whose list it is, each once. A list that nobody here runs on is the
    /// one a new group or crew member would have, on the operator's own
    /// sign-in, which has a name where the yard lists it with nobody on it.
    /// A yard that tells no accounts has the groups and crew members named.
    pub fn heading(&self, kind: &str, providers: &Providers, operator: &str) -> String {
        let own = |account: &&Account| {
            account.kind == kind
                && (account.groups.is_empty() && account.crew.is_empty())
                && (account.way == "program" || (account.way == "key" && account.user == operator))
        };
        let mut names: Vec<&str> = Vec::new();
        for who in &self.who {
            let (name, account) = match who {
                ListFor::Group(name) => (name.as_str(), group_account(providers, name)),
                ListFor::Crew(name) => {
                    let accounts = crew_accounts(providers, name, operator);
                    (name.as_str(), accounts.first().copied())
                }
                ListFor::New => continue,
            };
            let name = account.map_or(name, |account| &account.name);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if names.is_empty() {
            names.extend((providers.accounts().iter().find(own)).map(|own| own.name.as_str()));
        }
        match names.is_empty() {
            true => "a new group or crew member".to_string(),
            false => names.join(" \u{b7} "),
        }
    }

    /// Why the part has no rows, or why they are of an earlier read.
    pub fn trouble(&self) -> Option<String> {
        let why = &self.list.failed;
        match (self.list.rows.is_empty(), why.is_empty()) {
            (true, true) => Some("no models listed".to_string()),
            (true, false) => Some(format!("not listed: {why}")),
            (false, true) => None,
            (false, false) => Some(format!("the last read failed: {why}")),
        }
    }
}

/// The parts of a harness's lists, in their order: two lists with the same
/// rows, and the same said of them, are one part. A list that is still being
/// read is no part yet.
pub(crate) fn parts<'a>(lists: &'a [HarnessList<'a>]) -> Vec<Part<'a>> {
    let mut parts: Vec<Part> = Vec::new();
    for list in lists.iter().filter(|list| !list.reading) {
        let who = list.who.iter();
        match (parts.iter_mut())
            .find(|part| part.list.rows == list.rows && part.list.failed == list.failed)
        {
            Some(part) => part.who.extend(who),
            None => parts.push(Part {
                who: who.collect(),
                list,
            }),
        }
    }
    parts
}

/// The quiet line an open list starts with: when it was read, and with one
/// part why the last read failed. Of several lists it is the oldest, so that
/// it is true of them all, and each part says its own trouble under its
/// heading. Nothing where no list has a time.
pub(crate) fn read_line<Tz: TimeZone>(
    lists: &[HarnessList],
    parts: &[Part],
    now: &DateTime<Tz>,
) -> Option<String>
where
    Tz::Offset: Display,
{
    let at = |list: &&HarnessList| DateTime::parse_from_rfc3339(list.read_at).ok();
    let oldest = (lists.iter())
        .filter(|list| at(list).is_some())
        .min_by_key(at);
    match (oldest, parts) {
        (Some(list), [part]) if !part.list.rows.is_empty() => {
            Some(list_words(list.read_at, part.list.failed, now))
        }
        (Some(list), [_, _, ..]) => Some(list_words(list.read_at, "", now)),
        (_, [part]) => part.trouble(),
        _ => None,
    }
}

/// The efforts of a model as its row says them, joined; nothing where there
/// is none to choose, as the menus have it: a kind that takes none, or a
/// model with one level that it runs at.
pub(crate) fn effort_words(kind: &ProviderKind, row: &ModelRow) -> String {
    match levels(kind, Some(row)) {
        [only] if *only == row.effort => String::new(),
        levels => levels.join(" \u{b7} "),
    }
}

/// A column of an open list: as wide as its longest value of `longest`
/// chars, each `share` of a rem at the code size, between the two bounds.
pub(crate) fn column(longest: usize, share: f32, least: f32, most: f32) -> f32 {
    (longest as f32 * share * TYPE_CODE + 1.).clamp(least, most)
}

/// The key hint bar: the keys that act on the band walked to, or on any band
/// where none is; while Remove sign-in asks, its answers alone.
pub(crate) fn bar_keys(
    asking: bool,
    walked: Option<&Harness>,
) -> Vec<(&'static str, &'static str)> {
    if asking {
        return vec![("esc", "cancel"), ("\u{23ce}", "remove")];
    }
    let mut keys = vec![("tab", "harness")];
    if walked.is_none_or(|walked| walked.lit[0]) {
        keys.push(("\u{23ce}", "its models"));
    }
    keys.push((
        ".",
        match walked.and_then(|walked| walked.step.as_ref()) {
            Some(Next { card: Some(_), .. }) => "its card",
            Some(next) if next.step == ProviderStep::Install => "install",
            Some(_) => "sign in",
            None => "menu",
        },
    ));
    if walked.is_some_and(|walked| walked.remove) {
        keys.push((remove_key(), "remove sign-in"));
    }
    keys
}

/// The shortcut the window binds for Remove sign-in on each system.
fn remove_key() -> &'static str {
    match cfg!(target_os = "macos") {
        true => "\u{2318}\u{232b}",
        false => "Ctrl+Backspace",
    }
}

impl Footplate {
    /// The keys of the page's bands, in its order.
    pub(crate) fn harness_keys(&self) -> Vec<String> {
        (self.model.as_ref().and_then(Model::providers))
            .map(|providers| {
                let sections = Sections::of(providers);
                sections.bands().map(|kind| band_key(&kind.kind)).collect()
            })
            .unwrap_or_default()
    }

    /// The harness whose band is `key`, as its band stands now.
    fn harness_of(&self, key: &str) -> Option<(String, Harness)> {
        let model = self.model.as_ref()?;
        let kind = (model.providers()?.kinds.iter()).find(|kind| band_key(&kind.kind) == key)?;
        let needing = model.providers_needing(&Utc::now());
        let cards = model.step_cards();
        let state = harness(kind, &needing, model.provider_status(), &cards);
        Some((kind.kind.clone(), state))
    }

    /// The band the keys act on.
    pub(crate) fn walked_harness(&self) -> Option<(String, Harness)> {
        self.harness_of(&self.acted_band()?)
    }

    /// The band's models open in place, asked of the yard as every list of
    /// models that opens is, or shut again; one band's at a time.
    pub(crate) fn toggle_harness_models(&mut self, kind: &str, cx: &mut Context<Self>) {
        self.next_provider_act();
        if self.harness_open.as_deref() == Some(kind) {
            self.harness_open = None;
        } else {
            self.harness_open = Some(kind.to_string());
            self.change(cx, |model| model.ask_harness_lists(kind));
        }
        cx.notify();
    }

    /// Enter on the page: the Remove of the popover that asks, else the
    /// models of the band walked to.
    pub(crate) fn harness_enter(&mut self, cx: &mut Context<Self>) {
        if let Some(kind) = self.providers_confirm.clone() {
            return self.remove_sign_in(&kind, cx);
        }
        if let Some((kind, state)) = self.walked_harness()
            && state.lit[0]
        {
            self.toggle_harness_models(&kind, cx);
        }
    }

    /// `.` on the band `key`: what stands at its right end, its menu or the
    /// step in the menu's place, as a press does.
    pub(crate) fn walked_harness_end(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some((kind, state)) = self.harness_of(key) else {
            return;
        };
        match state.step {
            None => self.toggle_providers_menu(key, cx),
            Some(Next {
                card: Some((bead, ask)),
                ..
            }) => self.open_card(bead, ask, cx),
            Some(next) => {
                self.next_provider_act();
                self.change(cx, |model| model.provider_step(&kind, next.step, &[]));
            }
        }
    }

    /// ⌘⌫ on the page: Remove sign-in… of the band walked to, where its menu
    /// has it.
    pub(crate) fn walked_harness_remove(&mut self, cx: &mut Context<Self>) {
        if let Some((kind, state)) = self.walked_harness()
            && state.remove
        {
            self.confirm_remove(&kind, cx);
        }
    }

    /// The entries of a band's ⋯ menu: Its models, Sign in again… (or the
    /// card that stands for it), and apart and in red Remove sign-in….
    pub(crate) fn harness_menu(&self, key: &str) -> Option<Vec<MenuEntry>> {
        let model = self.model.as_ref()?;
        let (kind, state) = self.harness_of(key)?;
        let out = model.provider_step_out().is_some();
        let opened = kind.clone();
        let mut entries = vec![MenuEntry {
            selector: format!("harnesses menu item {kind} models"),
            label: "Its models".to_string(),
            separated: false,
            danger: false,
            disabled: false,
            act: Box::new(move |this, _, cx| this.toggle_harness_models(&opened, cx)),
            more: MenuMore::default(),
        }];
        if state.sign_in {
            let words = "Sign in again\u{2026}".to_string();
            entries.push(sign_in_entry(&kind, words, false, out, &model.step_cards()));
        }
        if state.remove {
            let words = "Remove sign-in\u{2026}".to_string();
            entries.push(remove_entry(&kind, words, true, out));
        }
        Some(entries)
    }

    /// The page: the bands under their headings, and the line of the kinds
    /// the yard cannot install. `narrow` where the pane has no room for a
    /// band's one line: then a band wraps, its name with its right end, then
    /// the lamps, then the models.
    pub(crate) fn harnesses_page(
        &self,
        mut body: Stateful<Div>,
        model: &Model,
        needing: &[Need<'_>],
        narrow: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(providers) = model.providers() else {
            return body;
        };
        if !told(providers) {
            return body.child(quiet("harnesses too old", TOO_OLD.to_string(), palette));
        }
        let sections = Sections::of(providers);
        let cards = model.step_cards();
        for (at, (words, kinds)) in [(HERE, &sections.here), (NOT_HERE, &sections.not_here)]
            .into_iter()
            .filter(|(_, kinds)| !kinds.is_empty())
            .enumerate()
        {
            body = body.child(
                div()
                    .debug_selector(move || format!("harnesses heading {words}"))
                    .when(at > 0, |el| el.pt_2p5())
                    .pb_0p5()
                    .pl_0p5()
                    .text_size(rems(TYPE_META))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.faint)
                    .child(words),
            );
            for kind in kinds {
                let state = harness(kind, needing, model.provider_status(), &cards);
                body =
                    body.child(self.harness_band(kind, state, model, needing, narrow, palette, cx));
            }
        }
        if !sections.rest.is_empty() {
            body = body.child(
                quiet("harnesses rest", idle_line(&sections.rest), palette)
                    .pt_2()
                    .pl_0p5(),
            );
        }
        if providers.kinds.is_empty() {
            let words = "The yard names no harness kinds".to_string();
            body = body.child(quiet("harnesses none", words, palette));
        }
        body.child(
            self.panel_spots
                .track_area("harnesses pane".to_string(), self.providers_menu.is_some()),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn harness_band(
        &self,
        kind: &ProviderKind,
        state: Harness,
        model: &Model,
        needing: &[Need<'_>],
        narrow: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = band_key(&kind.kind);
        let mono = select::mono(cx);
        let failed = (self.providers_failed.as_ref()).filter(|(failed, ..)| *failed == kind.kind);
        let failed_lamp = failed.map(|(_, step, _)| failed_lamp(*step));
        let open = state.lit[0] && self.harness_open.as_deref() == Some(kind.kind.as_str());
        let lists = match state.lit[0] {
            true => model.harness_lists(kind),
            false => Vec::new(),
        };
        let name = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(rems(TYPE_LABEL))
                    .line_height(rems(NAME_LINE))
                    .when_some(mono.clone(), |el, mono| el.font_family(mono))
                    .child(text_measured(
                        &format!("harnesses name {}", kind.kind),
                        label(kind).to_string(),
                    )),
            )
            .child(small(
                format!("harnesses maker {}", kind.kind),
                maker_words(kind),
                palette,
            ))
            .children(
                (state.by_hand.clone())
                    .map(|words| small(format!("harnesses by hand {}", kind.kind), words, palette)),
            );
        let led = state.by_hand.is_none();
        let lamps = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap_y_1()
            .map(|el| match narrow {
                true => el.w_full().gap_x(px(LAMPS_GAP_NARROW)),
                false => el.w(rems(LAMPS_CELL)).gap_x(px(LAMPS_GAP)),
            })
            .children(
                step_lamps_with_failure(
                    &format!("harnesses lamp {}", kind.kind),
                    state.lit,
                    state.lost.then_some(1),
                    failed_lamp,
                    palette,
                )
                .take(if led { 3 } else { 1 }),
            )
            .when(!led, |el| {
                let selector = format!("harnesses terminal {}", kind.kind);
                el.child(
                    meta_line(IN_TERMINAL.to_string(), palette)
                        .debug_selector(move || selector.clone()),
                )
            });
        let models = state.lit[0].then(|| {
            let selector = format!("harnesses models {}", kind.kind);
            let toggled = kind.kind.clone();
            div()
                .id(SharedString::from(selector.clone()))
                .debug_selector({
                    let selector = selector.clone();
                    move || selector.clone()
                })
                .flex()
                .items_center()
                .gap_1()
                .h(px(MODELS_HIGH))
                .px_1p5()
                .ml(px(-6.))
                .rounded_md()
                .cursor_pointer()
                .hover(|el| el.bg(palette.open))
                .active(|el| el.top(px(1.)))
                .text_size(rems(TYPE_META))
                .whitespace_nowrap()
                .on_click(
                    cx.listener(move |this, _, _, cx| this.toggle_harness_models(&toggled, cx)),
                )
                .child(text_measured(
                    &format!("{selector} words"),
                    models_words(&lists),
                ))
                .child(match open {
                    true => note_chevron(true, palette.faint).into_any_element(),
                    false => fold_chevron(false, palette.faint).into_any_element(),
                })
        });
        let end = self.harness_end(kind, &state, model, needing, palette, cx);
        let face = match narrow {
            true => div()
                .w_full()
                .px_2p5()
                .py_2()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(div().w_full().flex().gap_2().child(name).child(end))
                .child(lamps)
                .children(models.map(|models| div().flex().child(models))),
            false => div()
                .w_full()
                .min_h(px(FACE))
                .pl_4()
                .pr_3()
                .py_1p5()
                .flex()
                .items_center()
                .child(name.pr_3())
                .child(lamps)
                .child(
                    div()
                        .flex_none()
                        .w(rems(MODELS_CELL))
                        .flex()
                        .children(models),
                )
                .child(end.w(rems(END_CELL))),
        };
        let walked = self.agents_band.as_deref() == Some(key.as_str());
        band_shell(
            format!("harnesses band {}", kind.kind),
            Tone::Plain,
            palette,
        )
        .when(open, |shell| {
            shell.bg(palette.hover).border_color(palette.strong)
        })
        .map(|shell| match (failed.is_some(), walked) {
            (true, _) => shell.border_color(failed_edge(palette)),
            (false, true) => shell.border_color(palette.accent),
            (false, false) => shell,
        })
        .child(face)
        .when(open, |shell| {
            let share = mono_share(mono.as_ref(), cx);
            let none = Providers::default();
            shell.child(models_open(
                kind,
                &lists,
                model.providers().unwrap_or(&none),
                model.me(),
                share,
                mono.as_ref(),
                narrow,
                palette,
            ))
        })
    }

    /// A band's right end: the step it needs first, or its ⋯, with what
    /// floats from it: the menu, the popover that asks before Remove
    /// sign-in, and the one that says why a step was refused.
    fn harness_end(
        &self,
        kind: &ProviderKind,
        state: &Harness,
        model: &Model,
        needing: &[Need<'_>],
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = band_key(&kind.kind);
        let spot = format!("harnesses end {}", kind.kind);
        let out = model.provider_step_out().is_some();
        let cards = model.step_cards();
        let why = (self.providers_failed.as_ref())
            .filter(|(failed, ..)| *failed == kind.kind)
            .and_then(|(_, step, _)| {
                let words = model.provider_step_refused(&kind.kind)?;
                let status = model.provider_status();
                Some(step_why(
                    kind, *step, words, needing, status, &cards, palette, cx,
                ))
            });
        let (control, float) = match &state.step {
            Some(next) => {
                let words = next.step.label().to_string();
                let control = step_control(&kind.kind, &kind.kind, next, words, out, palette, cx);
                (div().flex_none().child(control), None)
            }
            None => {
                let open = self.providers_menu.as_deref() == Some(key.as_str());
                let confirm = (self.providers_confirm.as_deref() == Some(kind.kind.as_str()))
                    .then(|| confirm_panel(&kind.kind, label(kind), palette, cx));
                let menu = open.then(|| self.open_menu_for(&key)).flatten();
                let menu = menu
                    .map(|menu| menu_frame(format!("harnesses menu list {}", kind.kind), menu, cx));
                let toggled = key.clone();
                let dots = dots_control(
                    format!("harnesses menu {}", kind.kind),
                    open || confirm.is_some(),
                    cx.listener(move |this, _, _, cx| this.toggle_providers_menu(&toggled, cx)),
                );
                (dots, confirm.or(menu))
            }
        };
        div()
            .flex_none()
            .flex()
            .justify_end()
            .child(kit_hang_within(
                control.relative(),
                spot,
                &self.panel_spots,
                float.or(why),
                "harnesses pane",
            ))
    }
}

/// The height of the press that opens a band's models, in pixels: the ⋯'s.
const MODELS_HIGH: f32 = 28.;

/// A small quiet line under a harness's name, wrapped where the band has no
/// room for it: it says what to do, so none of it is cut.
fn small(selector: String, words: String, palette: Palette) -> Div {
    div()
        .min_w_0()
        .text_size(rems(CAPTION))
        .line_height(rems(CAPTION_LINE))
        .text_color(palette.faint)
        .child(text_measured(&selector, words))
        .debug_selector(move || selector.clone())
}

/// What an open list says after when it was read, where it has several parts
/// and the yard tells whose they are.
const DIFFER: &str = "the lists differ by account";

/// A band's open list, under a hairline: when it was read, then its models,
/// under a heading for each part where the lists differ.
#[allow(clippy::too_many_arguments)]
fn models_open(
    kind: &ProviderKind,
    lists: &[HarnessList],
    providers: &Providers,
    operator: &str,
    share: f32,
    mono: Option<&SharedString>,
    narrow: bool,
    palette: Palette,
) -> Div {
    let parts = parts(lists);
    let several = parts.len() > 1;
    let rows = || parts.iter().flat_map(|part| part.list.rows.iter());
    let longest = |of: fn(&ModelRow) -> &str| rows().map(|row| of(row).chars().count()).max();
    let label_wide = column(
        longest(ModelRow::name).unwrap_or(0),
        share,
        LABEL_LEAST,
        LABEL_MOST,
    );
    let id_wide = column(
        longest(|row| &row.id).unwrap_or(0),
        share,
        ID_LEAST,
        ID_MOST,
    );
    let word = kind.kind.clone();
    let line = read_line(lists, &parts, &chrono::Local::now())
        .into_iter()
        .chain((several && providers.accounts.is_some()).then(|| DIFFER.to_string()))
        .collect::<Vec<_>>()
        .join(" \u{b7} ");
    div()
        .debug_selector({
            let word = word.clone();
            move || format!("harnesses list {word}")
        })
        .map(|el| match narrow {
            true => el.mx_2p5(),
            false => el.ml_4().mr_3(),
        })
        .mb_3()
        .pt_2p5()
        .border_t_1()
        .border_color(palette.line)
        .flex()
        .flex_col()
        .gap_2()
        .when(!line.is_empty(), |el| {
            el.child(small(format!("harnesses read {word}"), line, palette))
        })
        .when(lists.iter().any(|list| list.reading), |el| {
            el.child(waiting(
                format!("harnesses reading {word}"),
                "reading the list",
                palette,
            ))
        })
        .children(parts.iter().enumerate().map(|(at, part)| {
            let selector = format!("harnesses part {word} {at}");
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .when(several, |el| {
                    el.child(
                        div()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(rems(TYPE_CODE))
                            .text_color(palette.faint)
                            .when_some(mono.cloned(), |el, mono| el.font_family(mono))
                            .child(text_measured(
                                &selector,
                                part.heading(&kind.kind, providers, operator),
                            )),
                    )
                    .children(
                        (part.trouble())
                            .map(|words| small(format!("{selector} trouble"), words, palette)),
                    )
                })
                .children(
                    part.list.rows.iter().map(|row| {
                        model_line(kind, row, label_wide, id_wide, mono, narrow, palette)
                    }),
                )
        }))
}

/// One model of an open list: its label, its id in the code face and its
/// efforts, in columns the list shares; one with no label is its id alone. A
/// value past its column ends in an ellipsis, its whole under the pointer.
fn model_line(
    kind: &ProviderKind,
    row: &ModelRow,
    label_wide: f32,
    id_wide: f32,
    mono: Option<&SharedString>,
    narrow: bool,
    palette: Palette,
) -> AnyElement {
    let word = &kind.kind;
    let cell = |wide: f32, what: &str, words: String| {
        let selector = format!("harnesses model {word} {} {what}", row.id);
        let whole = words.clone();
        div()
            .id(SharedString::from(selector.clone()))
            .map(|el| match narrow {
                true => el.max_w_full().pr_3(),
                false => el.flex_none().w(rems(wide)).pr_3(),
            })
            .min_w_0()
            .truncate()
            .overflow_hidden()
            .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
            .child(text_measured(&selector, words))
    };
    let code = |el: Stateful<Div>| {
        el.text_size(rems(TYPE_CODE))
            .when_some(mono.cloned(), |el, mono| el.font_family(mono))
    };
    let named = !row.label.is_empty();
    let selector = format!("harnesses model {word} {}", row.id);
    div()
        .debug_selector(move || selector.clone())
        .min_w_0()
        .flex()
        .items_center()
        .when(narrow, |el| el.flex_wrap())
        .text_size(rems(TYPE_BODY))
        .line_height(rems(MODEL_LINE))
        .map(|el| match named {
            true => el
                .child(cell(label_wide, "label", row.label.clone()))
                .child(code(cell(id_wide, "id", row.id.clone())).text_color(palette.faint)),
            false => el.child(code(cell(label_wide + id_wide, "id", row.id.clone()))),
        })
        .child(
            // Whole on a line of its own where the narrow line has no room
            // left, rather than broken in what is.
            div()
                .map(|el| match narrow {
                    true => el.max_w_full(),
                    false => el.flex_1().min_w_0(),
                })
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(text_measured(
                    &format!("harnesses model {word} {} efforts", row.id),
                    effort_words(kind, row),
                )),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ProviderUse;

    /// A harness as the yard says it, with a way to sign in.
    fn kind(kind: &str, installed: Option<bool>, fetch: bool, signed_in: &str) -> ProviderKind {
        ProviderKind {
            kind: kind.into(),
            label: kind.into(),
            installed,
            fetch,
            ways: vec!["API key".into()],
            signed_in: signed_in.into(),
            ..ProviderKind::default()
        }
    }

    fn row(id: &str, efforts: &[&str], effort: &str) -> ModelRow {
        ModelRow {
            id: id.into(),
            efforts: efforts.iter().map(|level| level.to_string()).collect(),
            effort: effort.into(),
            ..ModelRow::default()
        }
    }

    fn list(who: &[&str], ids: &[&str], read_at: &'static str) -> HarnessList<'static> {
        HarnessList {
            who: (who.iter())
                .map(|name| ListFor::Group(name.to_string()))
                .collect(),
            rows: ids.iter().map(|id| row(id, &[], "")).collect(),
            read_at,
            ..HarnessList::default()
        }
    }

    /// Each harness stands once: under the heading of where it is, or in the
    /// last line where the yard cannot install it. A yard that does not say
    /// what is installed has none.
    #[test]
    fn a_harness_stands_under_the_heading_of_where_it_is() {
        let providers = Providers {
            kinds: vec![
                kind("grok", Some(false), false, ""),
                kind("codex", Some(false), true, ""),
                kind("claude", Some(true), true, "login"),
                kind("mine", Some(true), false, ""),
            ],
            ..Providers::default()
        };
        let sections = Sections::of(&providers);
        let names = |kinds: &[&ProviderKind]| -> Vec<String> {
            kinds.iter().map(|kind| kind.kind.clone()).collect()
        };
        assert_eq!(names(&sections.here), ["claude", "mine"]);
        assert_eq!(names(&sections.not_here), ["codex"]);
        assert_eq!(names(&sections.rest), ["grok"]);
        let bands: Vec<&ProviderKind> = sections.bands().collect();
        assert_eq!(names(&bands), ["claude", "mine", "codex"]);
        assert_eq!(harnesses_count(2), "2 on the yard's machine");

        let older = Providers {
            kinds: vec![kind("claude", None, false, "")],
            ..Providers::default()
        };
        assert!(told(&providers) && told(&Providers::default()) && !told(&older));
        assert_eq!(Sections::of(&older), Sections::default());
    }

    /// Under the name stands the maker, with the name people know the
    /// harness by where its own name does not say it.
    #[test]
    fn a_harness_says_its_maker_and_the_name_people_know_it_by() {
        let named = |label: &str, maker: &str, known_as: &str| {
            maker_words(&ProviderKind {
                label: label.into(),
                maker: maker.into(),
                known_as: known_as.into(),
                ..ProviderKind::default()
            })
        };
        assert_eq!(named("Codex", "OpenAI", "ChatGPT"), "OpenAI \u{b7} ChatGPT");
        assert_eq!(named("Claude Code", "Anthropic", "Claude"), "Anthropic");
        assert_eq!(named("Grok", "xAI", ""), "xAI");
        assert_eq!(named("opencode", "", ""), "many providers");
    }

    /// What stands at a band's right end, and what its menu holds, by how far
    /// the harness is.
    #[test]
    fn a_band_offers_the_step_its_harness_needs_first_or_its_menu() {
        let none: [Need; 0] = [];
        let of = |kind: &ProviderKind| harness(kind, &none, None, &[]);
        let step = |state: &Harness| state.step.as_ref().map(|next| next.step);
        let state = of(&kind("codex", Some(false), true, ""));
        assert_eq!(step(&state), Some(ProviderStep::Install));
        assert_eq!((state.lit, state.by_hand), ([false; 3], None));
        let state = of(&kind("codex", Some(true), true, ""));
        assert_eq!(step(&state), Some(ProviderStep::SignIn));
        assert!(!state.sign_in && !state.remove);
        // Signed in, a group on it or not: the menu has both.
        let used = ProviderKind {
            in_use: true,
            groups: vec![ProviderUse::default()],
            ..kind("codex", Some(true), true, "login")
        };
        let state = of(&used);
        assert_eq!((step(&state), state.lit), (None, [true; 3]));
        assert!(state.sign_in && state.remove);
        // No sign-in the yard can lead: how to do it by hand, once it is
        // installed.
        let own = |installed: bool| ProviderKind {
            ways: Vec::new(),
            ..kind("opencode", Some(installed), true, "")
        };
        let state = of(&own(true));
        assert_eq!(
            state.by_hand.as_deref(),
            Some("start opencode in a terminal, and sign in on its own screen")
        );
        assert!(step(&state).is_none() && !state.sign_in && !state.remove);
        let state = of(&own(false));
        assert_eq!(state.by_hand, None);
        assert_eq!(step(&state), Some(ProviderStep::Install));
        // A sign-in lost of one that was signed in: its lamp says so, and
        // the menu keeps its models.
        let lost = [Need::SignedOut {
            kind: "codex",
            at: "",
            who: String::new(),
        }];
        let state = harness(&used, &lost, None, &[]);
        assert_eq!((state.lost, state.lit), (true, [true, false, true]));
        assert_eq!(
            [
                ProviderStep::Install,
                ProviderStep::SignIn,
                ProviderStep::SignInAgain,
                ProviderStep::Off,
                ProviderStep::On,
                ProviderStep::Remove,
            ]
            .map(failed_lamp),
            [0, 1, 1, 2, 2, 1]
        );
    }

    /// The models are counted once each over all the lists, and lists that
    /// say the same are one part.
    #[test]
    fn lists_that_differ_are_parts_and_a_model_is_counted_once() {
        let (nine, ten) = ("2026-10-08T09:00:00Z", "2026-10-08T10:00:00Z");
        let now: DateTime<Utc> = "2026-10-08T10:04:00Z".parse().unwrap();
        let same = [
            list(&["builders"], &["opus", "sonnet"], ten),
            list(&["scouts"], &["opus", "sonnet"], ten),
        ];
        let one = parts(&same);
        assert_eq!(one.len(), 1);
        let mut yard = Providers::default();
        assert_eq!(
            one[0].heading("claude", &yard, "jo"),
            "builders \u{b7} scouts"
        );
        assert_eq!(models_words(&same), "2 models");
        assert_eq!(
            read_line(&same, &one, &now).as_deref(),
            Some("list read 4m ago")
        );

        let differ = [
            list(&["builders"], &["opus", "sonnet"], ten),
            HarnessList {
                failed: "busy",
                ..list(&[], &["sonnet", "haiku"], nine)
            },
            HarnessList {
                failed: "no key",
                ..list(&["scouts"], &[], "")
            },
        ];
        let several = parts(&differ);
        let said: Vec<(String, Option<String>)> = (several.iter())
            .map(|part| (part.heading("claude", &yard, "jo"), part.trouble()))
            .collect();
        assert_eq!(
            said,
            [
                ("builders".to_string(), None),
                (
                    "a new group or crew member".to_string(),
                    Some("the last read failed: busy".to_string())
                ),
                ("scouts".to_string(), Some("not listed: no key".to_string()))
            ]
        );
        // Where the yard tells its accounts a part has their names, each
        // once, and the operator's own that nobody runs on.
        let account = |name: &str, way: &str, groups: &[&str]| Account {
            name: name.into(),
            kind: "claude".into(),
            way: way.into(),
            user: "jo".into(),
            groups: groups.iter().map(|group| group.to_string()).collect(),
            ..Account::default()
        };
        yard.accounts = Some(vec![
            account("jo@example.com", "program", &[]),
            account("ada's key", "env_file", &["scouts", "builders"]),
        ]);
        let named =
            |parts: &[Part], at: usize| -> String { parts[at].heading("claude", &yard, "jo") };
        assert_eq!(named(&one, 0), "ada's key");
        assert_eq!(named(&several, 1), "jo@example.com");
        assert_eq!(models_words(&differ), "3 models");
        // The time is the oldest list's, so that it is true of them all.
        assert_eq!(
            read_line(&differ, &several, &now).as_deref(),
            Some("list read 1h ago")
        );
        // One list alone says its trouble on that line.
        assert_eq!(
            read_line(&differ[1..2], &parts(&differ[1..2]), &now).as_deref(),
            Some("list read 1h ago \u{b7} the last read failed: busy")
        );
        assert_eq!(
            read_line(&differ[2..], &parts(&differ[2..]), &now).as_deref(),
            Some("not listed: no key")
        );
        assert_eq!(models_words(&differ[2..]), "none listed");
        let unread = [HarnessList {
            reading: true,
            ..HarnessList::default()
        }];
        assert_eq!(models_words(&unread), "models not read");
        assert!(parts(&unread).is_empty());
        assert_eq!(read_line(&unread, &[], &now), None);
    }

    /// A model's efforts are its own, else its harness's, and none where
    /// there is nothing to choose.
    #[test]
    fn a_model_says_the_efforts_there_are_to_choose() {
        let harness = ProviderKind {
            efforts: Some(vec!["low".into(), "high".into()]),
            ..ProviderKind::default()
        };
        let said = |row: &ModelRow| effort_words(&harness, row);
        assert_eq!(said(&row("a", &["low", "max"], "low")), "low \u{b7} max");
        assert_eq!(said(&row("b", &[], "")), "low \u{b7} high");
        assert_eq!(said(&row("c", &["low"], "low")), "");
        let plain = ProviderKind::default();
        assert_eq!(effort_words(&plain, &row("d", &[], "")), "");
        // The columns hold their longest value between their bounds.
        assert_eq!(column(3, 0.6, 8.75, 16.), 8.75);
        assert_eq!(column(400, 0.6, 8.75, 16.), 16.);
    }

    /// The bar names what the keys do on the band walked to.
    #[test]
    fn the_key_bar_says_what_the_walked_band_takes() {
        let none: [Need; 0] = [];
        let words = |asking: bool, walked: Option<&Harness>| -> Vec<&'static str> {
            (bar_keys(asking, walked).into_iter())
                .map(|(_, word)| word)
                .collect()
        };
        assert_eq!(words(false, None), ["harness", "its models", "menu"]);
        assert_eq!(words(true, None), ["cancel", "remove"]);
        let away = harness(&kind("codex", Some(false), true, ""), &none, None, &[]);
        assert_eq!(words(false, Some(&away)), ["harness", "install"]);
        let out = harness(&kind("codex", Some(true), true, ""), &none, None, &[]);
        assert_eq!(
            words(false, Some(&out)),
            ["harness", "its models", "sign in"]
        );
        let signed_in = harness(&kind("codex", Some(true), true, "login"), &none, None, &[]);
        assert_eq!(
            bar_keys(false, Some(&signed_in)),
            [
                ("tab", "harness"),
                ("\u{23ce}", "its models"),
                (".", "menu"),
                (remove_key(), "remove sign-in"),
            ]
        );
    }
}
