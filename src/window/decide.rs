//! Decide's pane and column. The column lists every card that waits on the
//! person as a row: the asks under Waits for you, oldest first, then the
//! parked beads, oldest first, under Parked beads, a section a press on its
//! head folds and opens; then Put aside and Answered. The pane shows
//! the one card picked, alone and from its top, whole with its answer row at
//! its foot (`Footplate::decision` is its scroller); while that foot is below
//! the pane's, the answer row is drawn again pinned there, with the next
//! card's line over it.

use gpui::{
    AnyElement, Context, Div, Focusable, FontWeight, SharedString, Window, div, prelude::*, px,
    rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};

use super::Expanded;
use super::Footplate;
use super::agents::{Tone, band_shell, key_bar_fitted};
use super::ask::answer_move_button;
use super::bead::bead_unread;
use super::chrome::row_shell;
use super::metrics::{PAGE_GUTTER, ROW_LAMP, ROW_LAMP_GAP, SUB_ROW_INDENT, WIDE_WIDTH};
use super::providers::{PANE_HEAD, pill};
use super::ui::{fold_chevron, keys_hint};
use super::waiting::{MOVE_HELD, MOVE_UNDERWAY, NEEDS_NOTE};
use super::words::lamp_dot;
use crate::api::DecidedAsk;
use crate::model::{
    self, CardKind, DecideCard, DecisionDetail, Model, Selected, WaitingDetail, decide_asks,
    decide_line, decide_parked_line, decide_waits,
};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_QUESTION};
use std::collections::BTreeSet;

/// A read-only band's height in Put aside and Answered.
const BAND_CLOSED: f32 = 44.;
/// The gap between two of those bands.
const BAND_GAP: f32 = 6.;
/// The notes Activity shows under a card before "Show all".
const ACTIVITY_SHOWN: usize = 3;
/// Parked beads in the column before the remaining rows fold behind a link.
const PARKED_FOLD: usize = 5;
/// The pane's scroll thumb's width.
const THUMB: f32 = 4.;

/// Which of the column's sections the pane shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DecideSection {
    /// Every card that waits on the person, or a depot's.
    #[default]
    Waiting,
    /// The asks put aside, until they come back.
    Aside,
    /// Today's answers.
    Answered,
}

/// A card's name among the bands: its bead, and its ask where it is one.
pub(crate) fn card_key(card: &DecideCard) -> String {
    match card.ask {
        Some(ask) => format!("{} {ask}", card.bead),
        None => card.bead.clone(),
    }
}

/// The key that is ⌘ on macOS and Ctrl elsewhere, as a chip spells it.
fn secondary() -> &'static str {
    match cfg!(target_os = "macos") {
        true => "\u{2318}",
        false => "Ctrl+",
    }
}

/// The open band's head line, left: the bead, what the card asks, its
/// depot (`yd-p1js · question · the yard`).
pub(crate) fn head_left(card: &DecideCard) -> String {
    format!("{} · {} · {}", card.bead, card.kind.word(), card.depot)
}

/// A column row's quiet line: what the card asks, its depot, and how long
/// it waits where the yard said when it began (`question · yardr · 3d`).
pub(crate) fn row_meta(card: &DecideCard, waits: &str) -> String {
    match waits.is_empty() {
        true => format!("{} · {}", card.kind.word(), card.depot),
        false => format!("{} · {} · {waits}", card.kind.word(), card.depot),
    }
}

/// Whether `card` reads as new: an ask the person has not opened, by the
/// asks `seen` in this yard. A parked bead is never new, nor an ask the
/// yard will take the default of, which waits on nobody.
pub(crate) fn is_new(card: &DecideCard, seen: Option<&BTreeSet<String>>) -> bool {
    card.ask.is_some()
        && !card.defaults()
        && !seen.is_some_and(|seen| seen.contains(&card_key(card)))
}

/// The asks seen once `opened` is: those of `seen` still among `cards`, and
/// it, so that what is kept never outgrows the queue.
pub(crate) fn seen_with(
    seen: Option<&BTreeSet<String>>,
    cards: &[DecideCard],
    opened: &DecideCard,
) -> BTreeSet<String> {
    let mut kept: BTreeSet<String> = cards
        .iter()
        .filter(|card| card.ask.is_some())
        .map(card_key)
        .filter(|key| seen.is_some_and(|seen| seen.contains(key)))
        .collect();
    kept.insert(card_key(opened));
    kept
}

/// A parked band's head line, right: how long it waits (`waiting 14d`), or
/// nothing where the yard did not say.
pub(crate) fn head_right(waits: &str) -> String {
    match waits.is_empty() {
        true => String::new(),
        false => format!("waiting {waits}"),
    }
}

/// A bead body's lead, as About shows it folded: its first heading with the
/// paragraph under it, or its first paragraph where it opens with none; and
/// whether more follows.
pub(crate) fn body_lead(body: &str) -> (String, bool) {
    let paragraphs: Vec<&str> = body
        .trim()
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let mut lead: Vec<&str> = Vec::new();
    for paragraph in &paragraphs {
        lead.push(paragraph);
        if !paragraph.starts_with('#') {
            break;
        }
    }
    (lead.join("\n\n"), lead.len() < paragraphs.len())
}

/// A section's head under the card: its name in the label size, quiet.
fn section_head(text: String, palette: Palette) -> Div {
    div()
        .text_size(rems(TYPE_LABEL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.faint)
        .child(text)
}

/// A quiet press that folds or opens a section.
fn quiet_toggle(
    id: &'static str,
    text: String,
    palette: Palette,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .pt_1()
        .cursor_pointer()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .hover(|style| style.text_color(palette.text))
        .on_click(on_click)
        .child(text)
}

/// The head over the asks, which a press folds.
const WAITING: &str = "Waits for you";
/// The head over the beads parked for the person's move.
const PARKED: &str = "Parked beads";
/// The head over what was put aside and answered.
const DONE: &str = "Done";
/// The head over the open asks the yard will take the default of.
const DEFAULTING: &str = "Will take their default";
/// The head over the asks the yard took by default in the last days.
const TAKEN: &str = "Taken by default";

/// A head of Decide's column, in the shape every list's group head has
/// ([`super::ask::group_head`]): its title and count quiet at the meta size,
/// the fold's chevron at its right end, none on a head that does not fold
/// (`open` is none). `id` is its element id and debug selector, its count's
/// selector after it.
fn decide_head(
    id: &'static str,
    title: &'static str,
    count: String,
    open: Option<bool>,
    palette: Palette,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .px_3()
        .pt_3()
        .pb_1()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.faint)
        .when(open.is_some(), |el| {
            el.cursor_pointer()
                .hover(|style| style.text_color(palette.text))
        })
        .child(title)
        .child(
            div()
                .debug_selector(move || format!("{id} count"))
                .font_weight(FontWeight::NORMAL)
                .child(count),
        )
        .child(div().flex_1())
        .children(open.map(|open| {
            div()
                .debug_selector(move || format!("{id} chevron {open}"))
                .flex_none()
                .child(fold_chevron(open, palette.faint))
        }))
}

/// A row of one of the column's quiet groups, in the shape of the card rows
/// over it with the lamp's room left empty: its head with `end` at its right,
/// and `line` under it, quiet. `id` is its element id and debug selector.
fn quiet_row(
    id: String,
    head: String,
    end: String,
    line: String,
    chosen: bool,
    palette: Palette,
) -> gpui::Stateful<Div> {
    let end_id = format!("{id} end");
    let line_id = format!("{id} line");
    row_shell(id, chosen, palette)
        .items_start()
        .pl(px(SUB_ROW_INDENT))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .text_size(rems(TYPE_META))
                        .child(div().flex_1().min_w_0().truncate().child(head))
                        .child(
                            div()
                                .debug_selector(move || end_id.clone())
                                .flex_none()
                                .text_color(palette.faint)
                                .child(end),
                        ),
                )
                .child(
                    div()
                        .debug_selector(move || line_id.clone())
                        .truncate()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(line),
                ),
        )
}

/// A row of Decide's column that opens a section in the pane, in the
/// shape of the card rows over it: its name, and what it holds under it,
/// quiet, in the lamp's room left empty.
fn section_row(
    id: &'static str,
    name: &'static str,
    line: String,
    chosen: bool,
    palette: Palette,
) -> gpui::Stateful<Div> {
    row_shell(id.to_string(), chosen, palette)
        .items_start()
        .pl(px(SUB_ROW_INDENT))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().text_size(rems(TYPE_META)).child(name))
                .child(
                    div()
                        .debug_selector(move || format!("{id} count"))
                        .truncate()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(line),
                ),
        )
}

/// The key hint bar's keys for the open card (b95y's S3): the picks, as
/// many as the card has options (up to nine) in one cap, and what Enter or ⌘Enter
/// sends, then put aside and decline on an ask, then the keys of the pane.
/// While the card asks for a decline's words (`declining`), what Enter and
/// Esc do then stands in place of the card's own keys.
pub(crate) fn bar_keys(
    kind: CardKind,
    options: usize,
    ask: bool,
    declining: bool,
) -> Vec<(String, String)> {
    let mut keys: Vec<(String, String)> = Vec::new();
    // One cap for the picks, as the frames write them: `1`, `1 2`, `1–4`.
    let picks = match options.min(9) {
        0 => String::new(),
        1 => "1".to_string(),
        2 => "1 2".to_string(),
        n => format!("1\u{2013}{n}"),
    };
    match kind {
        _ if declining => {
            keys.push(("\u{23ce}".into(), "send decline".into()));
            keys.push(("esc".into(), "leave".into()));
        }
        CardKind::Run => keys.push((format!("{}\u{23ce}", secondary()), "approve".into())),
        CardKind::Triage | CardKind::Move => {
            if !picks.is_empty() {
                keys.push((picks, "answer".into()));
            }
        }
        CardKind::Question => {
            if !picks.is_empty() {
                keys.push((picks, "pick".into()));
            }
            keys.push(("\u{23ce}".into(), "answer".into()));
        }
    }
    if ask && !declining {
        keys.push(("x".into(), "put aside".into()));
        keys.push(("d".into(), "decline".into()));
    }
    keys.push(("\u{2191}\u{2193}".into(), "card".into()));
    keys.push(("pgup pgdn".into(), "scroll".into()));
    keys.push(("e".into(), "whole bead".into()));
    keys.push((format!("{}Z", secondary()), "take the answer back".into()));
    keys
}

/// Whether the open band's foot is below the pane's (b95y's B2): from the
/// band's layout bounds, which the scroll handle keeps free of the offset,
/// the offset now, and the pane's bounds. A band wholly below the pane is
/// not pinned: none of it shows.
pub(crate) fn foot_below(top: f32, bottom: f32, offset: f32, pane_bottom: f32) -> bool {
    top + offset < pane_bottom && bottom + offset > pane_bottom + 1.
}

/// What stands in the pane with no card open: a check mark over the words,
/// quiet, since it asks for nothing.
pub(crate) fn nothing_waits(palette: Palette) -> Div {
    div()
        .debug_selector(|| "decide clear".to_string())
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .text_color(palette.faint)
        .child(
            Icon::new(IconName::CircleCheck)
                .large()
                .text_color(palette.faint),
        )
        .child("Nothing waits for you.")
}

impl Footplate {
    /// Whether the pane is a read-only history list rather than the picked
    /// waiting card or a decided card opened from that list.
    pub(crate) fn decide_history_list(&self) -> bool {
        self.mode() == model::Mode::Decisions
            && self.decide_section != DecideSection::Waiting
            && !matches!(
                self.model.as_ref().and_then(Model::selected),
                Some(Selected::Decided(_, _))
            )
    }

    /// The column's rows in Decide, in the one shape every list has: quiet
    /// heads with their counts, each folding the rows under it, and rows
    /// under them. Waits for you heads the asks, Parked beads the beads
    /// parked for the person's move, and Done its two rows, Put aside and
    /// Answered today. A press on Waits for you from Done's rows goes back
    /// to the waiting cards; on it there, it folds. While words are typed in
    /// the filter over them, the groups are what it finds.
    pub(crate) fn decide_column(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut rows = match model.decide_filtering() {
            true => self.found_groups(model, palette, cx),
            false => self.standing_groups(model, palette, cx),
        };
        rows.extend(self.done_group(model, palette, cx));
        rows
    }

    /// The groups the filter finds a card in, each open with every card it
    /// finds and with no fold, its head counting them (`2 of 9`). The open
    /// card's row stays, found or not. How the person left the folds is kept
    /// for when the filter is empty again.
    fn found_groups(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let cards = model.decide_cards();
        let open = model.open_card(&cards);
        let seen = self.settings.asks_seen_of(&self.yard);
        let now = chrono::Local::now();
        let waiting = self.decide_section == DecideSection::Waiting;
        let head = |id, title, found: usize, of: usize| {
            decide_head(id, title, format!("{found} of {of}"), None, palette).into_any_element()
        };
        let group = |id, title, from: usize, to: usize, cx: &mut Context<Self>| {
            let mut rows = Vec::new();
            for (at, card) in cards.iter().enumerate().take(to).skip(from) {
                let picked = open == Some(at);
                if !card.matches && !picked {
                    continue;
                }
                let chosen = waiting && picked;
                rows.push(match card.defaults() {
                    true => self.defaulting_row(card, chosen, &now, palette, cx),
                    false => self.card_row(card, chosen, is_new(card, seen), &now, palette, cx),
                });
            }
            if !rows.is_empty() {
                let found = cards[from..to].iter().filter(|card| card.matches).count();
                rows.insert(0, head(id, title, found, to - from));
            }
            rows
        };
        let (waits, asks) = (decide_waits(&cards), decide_asks(&cards));
        let mut rows = group("decide waiting", WAITING, 0, waits, cx);
        rows.extend(group("decide defaulting", DEFAULTING, waits, asks, cx));
        let taken = model.taken_by_default(&now);
        let mut taken_rows = Vec::new();
        for ask in &taken {
            let chosen = model.selected() == Some(&Selected::Decided(ask.bead.clone(), ask.ask));
            if model.finds_decided(ask) || chosen {
                taken_rows.push(self.taken_row(ask, chosen, &now, palette, cx));
            }
        }
        if !taken_rows.is_empty() {
            let found = taken.iter().filter(|ask| model.finds_decided(ask)).count();
            rows.push(head("decide taken", TAKEN, found, taken.len()));
            rows.extend(taken_rows);
        }
        rows.extend(group("decide parked", PARKED, asks, cards.len(), cx));
        rows
    }

    /// The groups with no word in the filter, each as the person left it.
    fn standing_groups(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let cards = model.decide_cards();
        let open = model.open_card(&cards);
        let seen = self.settings.asks_seen_of(&self.yard);
        let new = |card: &DecideCard| is_new(card, seen);
        let now = chrono::Local::now();
        let waiting = self.decide_section == DecideSection::Waiting;
        let asks = decide_asks(&cards);
        let waits = decide_waits(&cards);
        let mut rows: Vec<AnyElement> = Vec::new();
        // Waits for you: the asks.
        let asks_open = !self.groups_folded.contains(WAITING);
        rows.push(
            decide_head(
                "decide waiting",
                WAITING,
                decide_line(&cards, cards.iter().filter(|c| new(c)).count()),
                Some(asks_open),
                palette,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                match this.decide_section == DecideSection::Waiting {
                    true => {
                        if !this.groups_folded.remove(WAITING) {
                            this.groups_folded.insert(WAITING);
                        }
                        cx.notify();
                    }
                    false => {
                        this.groups_folded.remove(WAITING);
                        this.show_decide(DecideSection::Waiting, cx);
                    }
                }
            }))
            .into_any_element(),
        );
        for (at, card) in cards.iter().enumerate().take(waits) {
            if asks_open || open == Some(at) {
                let chosen = waiting && open == Some(at);
                rows.push(self.card_row(card, chosen, new(card), &now, palette, cx));
            }
        }
        // Under the waits, two quiet groups of the asks that name a default,
        // which are no wait: none has a lamp, and neither counts in the
        // head's line. A group with no row is left out.
        if asks > waits {
            let open_group = !self.groups_folded.contains(DEFAULTING);
            rows.push(self.quiet_head(
                "decide defaulting",
                DEFAULTING,
                asks - waits,
                open_group,
                palette,
                cx,
            ));
            for (at, card) in cards.iter().enumerate().take(asks).skip(waits) {
                if open_group || open == Some(at) {
                    let chosen = waiting && open == Some(at);
                    rows.push(self.defaulting_row(card, chosen, &now, palette, cx));
                }
            }
        }
        let taken = model.taken_by_default(&now);
        if !taken.is_empty() {
            let open_group = !self.groups_folded.contains(TAKEN);
            rows.push(self.quiet_head("decide taken", TAKEN, taken.len(), open_group, palette, cx));
            let picked = model.selected();
            for ask in taken {
                let chosen = picked == Some(&Selected::Decided(ask.bead.clone(), ask.ask));
                if open_group || chosen {
                    rows.push(self.taken_row(ask, chosen, &now, palette, cx));
                }
            }
        }
        // Parked beads. The first five rows stand by default; the open card
        // past them unfolds the rest, and the head can fold the whole group.
        let open_past_fold = open.is_some_and(|at| at >= asks + PARKED_FOLD);
        let folded = self.decide_parked_folded && !open_past_fold;
        let show_all = self.decide_parked_all || open_past_fold;
        let drawn = if show_all {
            cards.len()
        } else {
            cards.len().min(asks + PARKED_FOLD)
        };
        rows.push(
            decide_head(
                "decide parked",
                PARKED,
                decide_parked_line(&cards[asks..]),
                Some(!folded),
                palette,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.decide_parked_folded = !this.decide_parked_folded;
                cx.notify();
            }))
            .into_any_element(),
        );
        for (at, card) in cards.iter().enumerate().skip(asks) {
            if (!folded && at < drawn) || open == Some(at) {
                let chosen = waiting && open == Some(at);
                rows.push(self.card_row(card, chosen, false, &now, palette, cx));
            }
        }
        if !folded && drawn < cards.len() {
            let more = cards.len() - drawn;
            rows.push(
                div()
                    .id("decide parked more")
                    .debug_selector(|| "decide parked more".to_string())
                    .pl(px(SUB_ROW_INDENT))
                    .pt_1()
                    .cursor_pointer()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .hover(|style| style.text_color(palette.text))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.decide_parked_all = true;
                        cx.notify();
                    }))
                    .child(format!("▸ {more} more"))
                    .into_any_element(),
            );
        }
        rows
    }

    /// Done: what was put aside, and today's answers.
    fn done_group(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let aside = model.put_aside().len();
        let answered = model.answered_today(&chrono::Local::now()).len();
        let section = self.decide_section;
        let mut rows: Vec<AnyElement> = Vec::new();
        let done_open = !self.groups_folded.contains(DONE);
        rows.push(
            decide_head("decide done", DONE, String::new(), Some(done_open), palette)
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.groups_folded.remove(DONE) {
                        this.groups_folded.insert(DONE);
                    }
                    cx.notify();
                }))
                .into_any_element(),
        );
        if done_open || section != DecideSection::Waiting {
            rows.push(
                section_row(
                    "decide aside",
                    "Put aside",
                    match aside {
                        0 => "none".to_string(),
                        n => format!("{n} put aside"),
                    },
                    section == DecideSection::Aside,
                    palette,
                )
                .on_click(cx.listener(|this, _, _, cx| this.show_decide(DecideSection::Aside, cx)))
                .into_any_element(),
            );
            rows.push(
                section_row(
                    "decide answered",
                    "Answered today",
                    match answered {
                        0 => "none".to_string(),
                        1 => "1 answer".to_string(),
                        n => format!("{n} answers"),
                    },
                    section == DecideSection::Answered,
                    palette,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.show_decide(DecideSection::Answered, cx)),
                )
                .into_any_element(),
            );
        }
        rows
    }

    /// Shows a section of the column in the pane: the open waiting card (the
    /// first question that waits opens where none is, and with none the pane
    /// says that nothing waits), or the asks put aside, or today's answers.
    pub(crate) fn show_decide(&mut self, section: DecideSection, cx: &mut Context<Self>) {
        self.decide_section = section;
        self.leave_main(cx);
        self.providers_menu = None;
        self.decide_opened.set(None);
        self.decide_parked_all = false;
        if section == DecideSection::Waiting {
            self.change(cx, Model::show_waiting);
            return;
        }
        cx.notify();
    }

    /// Decide's pane: only the picked card below its head, from the top on a
    /// change of card. A tall card keeps its answer row pinned at the pane's
    /// foot with the next card's line above it; with no card open it says
    /// that nothing waits.
    pub(crate) fn talk_decide(
        &self,
        model: &Model,
        window: &Window,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.decide_section != DecideSection::Waiting {
            return self.talk_decided_bands(model, palette, cx);
        }
        let cards = model.decide_cards();
        let open = model.open_card(&cards);
        // An ask shown here is seen: kept in the settings once this frame is
        // built, where it was not yet.
        if let Some(at) = open
            && is_new(&cards[at], self.settings.asks_seen_of(&self.yard))
        {
            let seen = seen_with(self.settings.asks_seen_of(&self.yard), &cards, &cards[at]);
            let view = cx.entity().downgrade();
            cx.defer(move |cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, |this, cx| {
                        let yard = this.yard.clone();
                        this.set(this.settings.clone().with_asks_seen(&yard, seen), cx);
                    });
                }
            });
        }
        // Opening a card stands the pane at its top.
        let opened = open.map(|at| card_key(&cards[at]));
        if opened != self.decide_opened.take() {
            self.decision.scroll_to_top_of_item(0);
        }
        self.decide_opened.set(opened);
        let head = div()
            .h(px(PANE_HEAD))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px(rems(PAGE_GUTTER))
            .border_b_1()
            .border_color(palette.line)
            .child(
                div()
                    .debug_selector(|| "decide head".to_string())
                    .flex_none()
                    .text_size(rems(TYPE_LABEL + 0.0625))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Decide"),
            );
        let mut bands = div()
            .id("decision")
            .debug_selector(|| "decide bands".to_string())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .px(rems(PAGE_GUTTER))
            .py_4()
            .flex()
            .flex_col()
            // The card and what stands under it, centred in the pane.
            .items_center();
        let now = chrono::Utc::now();
        // A parked bead's note line is drawn once `i` has asked for it, or
        // while it holds words. Where it is not drawn the line keeps no keys
        // (the window gives it them as it starts), so that what is typed
        // never goes into a line no one sees: a number picks a move.
        let parked = open
            .map(|at| &cards[at])
            .filter(|card| card.ask.is_none())
            .map(|card| card.bead.clone());
        let noting = parked.is_none()
            || self.decide_note == parked
            || !self.line.read(cx).value().is_empty();
        // With no card open none of the card's fields is drawn, nor the
        // column's filter with nothing left to filter, and one that kept
        // the keys as it went would leave the arrows dead.
        let undrawn = match open {
            Some(_) => !noting && self.line.focus_handle(cx).is_focused(window),
            None => {
                [
                    self.line.focus_handle(cx),
                    self.secret.focus_handle(cx),
                    self.typeback.focus_handle(cx),
                ]
                .iter()
                .any(|field| field.is_focused(window))
                    || (!model.decide_filterable()
                        && self.filter.focus_handle(cx).is_focused(window))
            }
        };
        if undrawn {
            let (handle, focus) = (self.handle, self.focus.clone());
            // Afterwards: the window is not to be had while it draws.
            cx.defer(move |cx| {
                // A window that is closed has no focus to move.
                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
            });
        }
        if let Some(at) = open {
            bands = bands
                .child(self.open_band(model, &cards[at], noting, palette, cx))
                .children(self.band_activity(model, &cards[at], palette, cx));
        }
        if open.is_none() {
            bands = bands.justify_center().child(nothing_waits(palette));
        }
        // The pinned foot, while the open band's foot is below the fold: the
        // next card's line over the answer row, at the band's width.
        let pinned = self.decide_pinned(model);
        self.recheck_pinned(pinned, window, cx);
        let foot = match (pinned, open) {
            (true, Some(at)) => self.pinned_foot(model, &cards, at, palette, cx),
            _ => None,
        };
        // The thumb, only where the bands overrun the pane.
        let max = f32::from(self.decision.max_offset().y);
        let pane = self.decision.bounds();
        let thumb = (max > 0.5).then(|| {
            let view = f32::from(pane.size.height);
            let total = view + max;
            let length = (view * view / total).max(24.);
            let at = -f32::from(self.decision.offset().y) / max * (view - length);
            div()
                .debug_selector(|| "decide thumb".to_string())
                .absolute()
                .right(px(3.))
                .top(px(at.clamp(0., view - length)))
                .w(px(THUMB))
                .h(px(length))
                .rounded(px(THUMB / 2.))
                .bg(palette.strong)
        });
        let keys = match open.map(|at| &cards[at]) {
            Some(card) => {
                let options = match card.ask {
                    Some(ask) => model
                        .decision_detail(&card.bead, &now)
                        .and_then(|d| d.asks.into_iter().find(|a| a.ask == ask))
                        .map_or(0, |a| a.options.len()),
                    None => model
                        .waiting_detail(&card.bead, &now)
                        .map_or(0, |d| d.moves.len()),
                };
                let declining = card
                    .ask
                    .is_some_and(|ask| self.declining == Some((card.bead.clone(), ask)));
                bar_keys(card.kind, options, card.ask.is_some(), declining)
            }
            None => vec![("\u{2191}\u{2193}".into(), "card".into())],
        };
        let keys: Vec<(&str, &str)> = keys.iter().map(|(k, w)| (k.as_str(), w.as_str())).collect();
        div()
            .debug_selector(|| "decide pane".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(self.reconnect_strip(palette))
            .child(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(bands)
                    .children(foot)
                    .children(thumb),
            )
            .child(
                key_bar_fitted("decide", &keys, palette)
                    .child(keys_hint("keys hint card", cx).flex_none()),
            )
    }

    /// Whether the open band's answer row stands pinned at the pane's foot:
    /// from the bounds the last frame laid out (one frame late is fine).
    pub(crate) fn decide_pinned(&self, model: &Model) -> bool {
        if model.open_card(&model.decide_cards()).is_none() {
            return false;
        }
        let Some(band) = self.decision.bounds_for_item(0) else {
            return false;
        };
        foot_below(
            f32::from(band.top()),
            f32::from(band.bottom()),
            f32::from(self.decision.offset().y),
            f32::from(self.decision.bounds().bottom()),
        )
    }

    /// After the frame, asks again whether the answer row is pinned, with the
    /// bounds that frame laid out, and draws again where it changed: a band
    /// just opened or grown is measured only once it is drawn.
    fn recheck_pinned(&self, drawn: bool, window: &Window, cx: &mut Context<Self>) {
        let view = cx.entity().downgrade();
        window.on_next_frame(move |_, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    let now = this.model.as_ref().is_some_and(|m| this.decide_pinned(m));
                    if now != drawn {
                        cx.notify();
                    }
                });
            }
        });
    }

    /// The pinned foot: the next card's line (none on the last card), then
    /// the open card's answer row, in the band's fill between its side
    /// edges, with a shadow over it.
    fn pinned_foot(
        &self,
        model: &Model,
        cards: &[DecideCard],
        at: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let answers = self.band_answers(model, &cards[at], "pinned ", palette, cx)?;
        let mono = select::mono(cx);
        // The card ↓ opens, past those the filter hides.
        let next = model.stepped_card(1).filter(|next| *next != cards[at]);
        let next = next.map(|next| {
            let id = next.bead.clone();
            div()
                .id("decide next")
                .debug_selector(|| "decide next".to_string())
                .flex()
                .items_center()
                .gap_3()
                .pb_2p5()
                .mb_2p5()
                .border_b_1()
                .border_color(palette.line)
                .cursor_pointer()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .hover(|style| style.text_color(palette.text))
                .on_click(cx.listener(|this, _, _, cx| this.step_decide(1, cx)))
                .child(
                    div()
                        .flex_none()
                        .text_size(rems(TYPE_CODE))
                        .when_some(mono, |el, mono| el.font_family(mono))
                        .child(id),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .overflow_hidden()
                        .child(next.head.clone()),
                )
        });
        // A strip across the pane's foot centres it under the card.
        let pinned = self
            .clear_of_toast(div())
            .debug_selector(|| "decide pinned".to_string())
            .occlude()
            .w_full()
            .max_w(px(WIDE_WIDTH))
            .bg(palette.hover)
            .border_1()
            .border_b_0()
            .border_color(palette.strong)
            .px_4()
            .pt_3()
            .pb_3p5()
            .shadow(vec![gpui::BoxShadow {
                color: palette.shadow.into(),
                offset: gpui::point(px(0.), px(-10.)),
                blur_radius: px(18.),
                spread_radius: px(0.),
                inset: false,
            }])
            .children(next)
            .child(answers);
        Some(
            div()
                .absolute()
                .bottom_0()
                .left(rems(PAGE_GUTTER))
                .right(rems(PAGE_GUTTER))
                .flex()
                .justify_center()
                .child(pinned),
        )
    }

    /// Opens the card `by` after the open one, as ↑↓ and the next card's
    /// line do: its band's top meets the pane's top. With none open, ↓ opens
    /// the column's first.
    pub(crate) fn step_decide(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(card) = self.model.as_ref().and_then(|m| m.stepped_card(by)) {
            self.open_decide(card, cx);
        }
    }

    /// Opens a card's band: its bead's row, then its ask, each through the
    /// window's own switch, so that what is typed stays with the row or the
    /// ask it was typed for.
    pub(crate) fn open_decide(&mut self, card: DecideCard, cx: &mut Context<Self>) {
        self.leave_main(cx);
        self.providers_menu = None;
        self.declining = None;
        self.decide_note = None;
        // A parked card opened, by the keys or the next card's line, shows
        // its row: its section opens. Under the filter it stands open anyway,
        // and is left as it was.
        if card.ask.is_none() && !self.model.as_ref().is_some_and(Model::decide_filtering) {
            self.decide_parked_folded = false;
        }
        let row = card.selected();
        if self.model.as_ref().and_then(|m| m.selected()) != Some(&row) {
            self.change(cx, |m| m.select(row));
        }
        if let Some(ask) = card.ask {
            self.select_ask(card.bead.clone(), ask, cx);
        }
    }

    /// Whether ↑↓ step Decide's cards: its pane shows the waiting cards, or
    /// that nothing waits.
    pub(crate) fn decide_steps(&self) -> bool {
        !self.covered()
            && self.decide_section == DecideSection::Waiting
            && self.model.as_ref().is_some_and(|m| {
                matches!(
                    m.selected(),
                    None | Some(Selected::Decision(_) | Selected::Waiting(_))
                )
            })
            && self.mode() == model::Mode::Decisions
    }

    /// A waiting card's row in the column: its question or title, and under
    /// it what it asks, its depot and how long it waits. A press opens it.
    fn card_row<Tz: chrono::TimeZone>(
        &self,
        card: &DecideCard,
        chosen: bool,
        new: bool,
        now: &chrono::DateTime<Tz>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        Tz::Offset: std::fmt::Display,
    {
        let key = card_key(card);
        let open = card.clone();
        // An ask waits on the person: the rust lamp, in the room every row
        // keeps for one, so that the heads stand in one line.
        let lamp = card
            .ask
            .and_then(|_| lamp_dot("you", format!("decide row lamp {key}"), palette));
        let head_key = key.clone();
        row_shell(format!("decide row {key}"), chosen, palette)
            .items_start()
            .pl(px(SUB_ROW_INDENT - ROW_LAMP - ROW_LAMP_GAP))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.decide_section = DecideSection::Waiting;
                this.open_decide(open.clone(), cx);
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(ROW_LAMP + ROW_LAMP_GAP))
                    .h(rems(TYPE_META * 1.5))
                    .flex()
                    .items_center()
                    .children(lamp),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .debug_selector(move || match new {
                                true => format!("decide row head {head_key} new"),
                                false => format!("decide row head {head_key}"),
                            })
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_META))
                            .when(new, |el| el.font_weight(FontWeight::SEMIBOLD))
                            .child(card.head.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(row_meta(card, &model::waits(&card.since, now))),
                    ),
            )
            .into_any_element()
    }

    /// The head of one of the column's quiet groups, in the shape of every
    /// group head, which a press folds: its title and how many rows it has.
    fn quiet_head(
        &self,
        id: &'static str,
        title: &'static str,
        count: usize,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        decide_head(id, title, count.to_string(), Some(open), palette)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.groups_folded.remove(title) {
                    this.groups_folded.insert(title);
                }
                cx.notify();
            }))
            .into_any_element()
    }

    /// A row of "Will take their default": the question, the time the yard
    /// takes it at the row's end, and under them the bead and what it
    /// takes. No lamp: it waits on nobody.
    fn defaulting_row<Tz: chrono::TimeZone>(
        &self,
        card: &DecideCard,
        chosen: bool,
        now: &chrono::DateTime<Tz>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        Tz::Offset: std::fmt::Display,
    {
        let open = card.clone();
        quiet_row(
            format!("decide row {}", card_key(card)),
            card.head.clone(),
            model::day_clock(&card.default_at, now),
            format!("{} · takes {}", card.bead, card.takes),
            chosen,
            palette,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.decide_section = DecideSection::Waiting;
            this.open_decide(open.clone(), cx);
        }))
        .into_any_element()
    }

    /// A row of "Taken by default": the question, how long ago the yard
    /// took it at the row's end, and under them the bead and what it took.
    /// A press opens its card, which offers Change.
    fn taken_row<Tz: chrono::TimeZone>(
        &self,
        ask: &DecidedAsk,
        chosen: bool,
        now: &chrono::DateTime<Tz>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        Tz::Offset: std::fmt::Display,
    {
        let open = Selected::Decided(ask.bead.clone(), ask.ask);
        let ago = model::waits(&ask.answered_at, now);
        quiet_row(
            format!("decide taken {} {}", ask.bead, ask.ask),
            model::row_head(&ask.question),
            match ago.as_str() {
                "" | "now" => ago,
                _ => format!("{ago} ago"),
            },
            format!("{} · took {}", ask.bead, model::taken_picks(ask)),
            chosen,
            palette,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.decide_section = DecideSection::Waiting;
            this.leave_main(cx);
            let open = open.clone();
            this.change(cx, |m| m.select(open));
        }))
        .into_any_element()
    }

    /// The open band: the card whole as Decide draws it, its answer row at
    /// its foot, under a head line on a parked bead (an ask's card names its
    /// bead and asker itself). `noting` draws a parked bead's note line.
    fn open_band(
        &self,
        model: &Model,
        card: &DecideCard,
        noting: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = card_key(card);
        let now = chrono::Utc::now();
        let mono = select::mono(cx);
        let waits = model::waits(&card.since, &now);
        let head = div()
            .debug_selector({
                let key = key.clone();
                move || format!("decide open head {key}")
            })
            .flex()
            .justify_between()
            .gap_4()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .when_some(mono, |el, mono| el.font_family(mono))
            .child(div().min_w_0().truncate().child(head_left(card)))
            .child(div().flex_none().child(head_right(&waits)));
        let mut band = band_shell(format!("decide band {key}"), Tone::Plain, palette)
            .debug_selector({
                let key = key.clone();
                move || format!("decide open {key}")
            })
            .w_full()
            .max_w(px(WIDE_WIDTH))
            .bg(palette.hover)
            .border_color(palette.strong)
            .px_4()
            .pt_3p5()
            .pb_4()
            .gap_2()
            .when(card.ask.is_none(), |band| band.child(head));
        match card.ask {
            Some(ask) => match model.decision_detail(&card.bead, &now) {
                Some(detail) if model.has_bead(&card.bead) => {
                    match detail.asks.iter().find(|a| a.ask == ask) {
                        Some(found) => {
                            band = band.child(self.decision_card(&detail, found, palette, cx));
                        }
                        None => band = band.child(bead_unread(model, &card.bead, palette)),
                    }
                }
                _ => {
                    band = band
                        .child(
                            div()
                                .text_size(rems(TYPE_QUESTION))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(card.head.clone()),
                        )
                        .child(bead_unread(model, &card.bead, palette))
                }
            },
            None => match model.waiting_detail(&card.bead, &now) {
                Some(detail) => {
                    band = band.child(self.parked_body(model, &detail, noting, palette, cx))
                }
                None => band = band.child(bead_unread(model, &card.bead, palette)),
            },
        }
        band.into_any_element()
    }

    /// Under an ask's band, the bead in two sections: About, what the work
    /// is (its body, folded to its lead until the ask is expanded, by its
    /// press or `e`, then its design doc and the beads it is about), and
    /// Activity, what happened to it (its notes as a feed, the latest
    /// `ACTIVITY_SHOWN` until "Show all").
    fn band_activity(
        &self,
        model: &Model,
        card: &DecideCard,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let ask = card.ask?;
        if !model.has_bead(&card.bead) {
            return None;
        }
        let detail = model.decision_detail(&card.bead, &chrono::Utc::now())?;
        let found = detail.asks.iter().find(|a| a.ask == ask)?;
        let extra = !detail.doc.is_empty() || !found.about.is_empty();
        if detail.body.is_empty() && !extra && detail.notes.is_empty() {
            return None;
        }
        let whole = found.expanded;
        let text_key = select::key((card.bead.clone(), ask));
        let mut out = div()
            .debug_selector(|| "decide activity".to_string())
            .w_full()
            .max_w(px(WIDE_WIDTH))
            .pt_6()
            .px_4()
            .flex()
            .flex_col()
            .gap_6();
        // Whether one of the crew is on it, first: what a person opens the
        // card to ask of the bead before reading it.
        if let Some(note) = model.crew_note(&card.bead) {
            out = out.child(super::bead::crew_note_line(&card.bead, &note, palette));
        }
        // About: what the work is.
        if !detail.body.is_empty() || extra {
            let (lead, more) = body_lead(&detail.body);
            let shown = match whole {
                true => detail.body.clone(),
                false => lead,
            };
            let title = match detail.title.is_empty() {
                true => format!("About {}", detail.bead),
                false => format!("About {} · {}", detail.bead, detail.title),
            };
            let mut about = div()
                .debug_selector(|| "decide about".to_string())
                .flex()
                .flex_col()
                .gap_2()
                .child(section_head(title, palette));
            if !shown.is_empty() {
                about = about.child(
                    div()
                        .debug_selector(|| "decide about body".to_string())
                        .text_size(rems(TYPE_BODY))
                        .child(select::text(
                            super::expanded_text_key(text_key, "body", 0, &shown),
                            shown,
                            &self.selection,
                        )),
                );
            }
            if whole && extra {
                about = about.child(self.expanded_body(
                    text_key,
                    Expanded {
                        body: "",
                        notes: &[],
                        about: &found.about,
                        doc: &detail.doc,
                    },
                    palette,
                    cx,
                ));
            }
            if more || extra {
                let bead = card.bead.clone();
                about = about.child(quiet_toggle(
                    "decide about all",
                    match whole {
                        true => "\u{25be} Fold the bead (e)".to_string(),
                        false => "\u{25b8} Read the whole bead (e)".to_string(),
                    },
                    palette,
                    cx.listener(move |this, _, _, cx| this.expand_for(bead.clone(), ask, cx)),
                ));
            }
            out = out.child(about);
        }
        // Activity: what happened to it.
        if !detail.notes.is_empty() {
            let key = card_key(card);
            let all = self.decide_activity_all.as_deref() == Some(key.as_str());
            let n = detail.notes.len();
            let shown = match all {
                true => n,
                false => n.min(ACTIVITY_SHOWN),
            };
            let mut activity = div()
                .debug_selector(|| "decide activity feed".to_string())
                .flex()
                .flex_col()
                .gap_1()
                .child(section_head(format!("Activity · {n}"), palette))
                .child(self.activity_feed(&detail, shown, palette, cx));
            if n > ACTIVITY_SHOWN {
                activity = activity.child(quiet_toggle(
                    "decide activity all",
                    match all {
                        true => format!("\u{25be} Show the latest {ACTIVITY_SHOWN}"),
                        false => format!("\u{25b8} Show all {n}"),
                    },
                    palette,
                    cx.listener(move |this, _, _, cx| {
                        this.decide_activity_all =
                            match this.decide_activity_all.as_deref() == Some(key.as_str()) {
                                true => None,
                                false => Some(key.clone()),
                            };
                        cx.notify();
                    }),
                ));
            }
            out = out.child(activity);
        }
        Some(out)
    }

    /// A parked bead's body in its band: its title, the first paragraph of
    /// the bead's body once it is read, and its moves as the answer row at
    /// the band's foot. The line for a move's note stands under the row only
    /// once `i` has focused it, or while it holds words; why the last move
    /// was refused, or that it waits, under that. A flow that does not
    /// resolve, or moves that stand folded, keep the moves block the Lines
    /// details draw, which says so.
    fn parked_body(
        &self,
        model: &Model,
        detail: &WaitingDetail,
        noting: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let bead = detail.bead.clone();
        let about = model
            .arrival_detail(&bead)
            .map(|whole| first_paragraph(&whole.body))
            .filter(|text| !text.is_empty());
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .debug_selector({
                        let bead = bead.clone();
                        move || format!("waiting title {bead}")
                    })
                    .text_size(rems(TYPE_QUESTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(detail.title.clone()),
            )
            .children(
                about.map(|text| div().text_size(rems(TYPE_BODY)).max_w(px(720.)).child(text)),
            );
        if detail.folded || !detail.flow_error.is_empty() || detail.moves.is_empty() {
            return body.child(self.moves_block(detail, palette, cx));
        }
        let quiet = |selector: String, words: &str| {
            div()
                .debug_selector(move || selector.clone())
                .text_xs()
                .text_color(palette.faint)
                .child(words.to_string())
        };
        body.when(!detail.template_error.is_empty(), |el| {
            el.child(super::waiting::move_error(
                &bead,
                "template",
                &detail.template_error,
                palette,
            ))
        })
        .child(div().pt_1().child(self.moves_row(detail, "", palette, cx)))
        .when(noting, |el| {
            el.child(self.composer_box(cx).debug_selector({
                let bead = bead.clone();
                move || format!("waiting note {bead}")
            }))
        })
        .children(self.refused.get(&(bead.clone(), 0)).map(|why| {
            div()
                .debug_selector({
                    let bead = bead.clone();
                    move || format!("waiting refused {bead}")
                })
                .text_sm()
                .text_color(palette.warn)
                .child(format!("! {why}"))
        }))
        .when(self.reconnecting(), |el| {
            el.child(quiet(format!("waiting held {bead}"), MOVE_HELD))
        })
        .when(
            !self.reconnecting() && self.moving.contains(&(self.session, bead.clone())),
            |el| el.child(quiet(format!("waiting underway {bead}"), MOVE_UNDERWAY)),
        )
    }

    /// A parked bead's moves as one answer row, at the band's foot and in
    /// the pinned copy, as the held frame draws a triage card's: each its
    /// number on a chip, its label and the small words of what it does
    /// (`to the backlog`, `closes it`). The pick is filled, or the first
    /// where none is picked, as the frame fills it; Enter still makes only
    /// a pick. A move that waits for a note says so in its small words and
    /// takes no press until the line holds some.
    fn moves_row(
        &self,
        detail: &WaitingDetail,
        prefix: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let has_words = !self.line.read(cx).value().trim().is_empty();
        let held = self.reconnecting();
        let underway = self.moving.contains(&(self.session, detail.bead.clone()));
        let picked = detail.moves.iter().any(|how| how.chosen);
        let mut row = div().flex().flex_wrap().items_center().gap_2();
        for (at, how) in detail.moves.iter().enumerate() {
            let waits = how.note_required && !has_words;
            let click = (!waits && !held && !underway).then(|| {
                let bead = detail.bead.clone();
                let number = how.number;
                cx.listener(move |this, _: &gpui::ClickEvent, _: &mut Window, cx| {
                    this.make_move(bead.clone(), number, cx)
                })
            });
            row = row.child(answer_move_button(
                format!("{prefix}decide move {} {}", detail.bead, how.number),
                how.number.to_string(),
                how.label.clone(),
                match waits {
                    true => NEEDS_NOTE.to_string(),
                    false => how.does.clone(),
                },
                how.chosen || (!picked && at == 0),
                palette,
                click,
            ));
        }
        self.clear_of_toast(row)
    }

    /// The open card's answer row, for the band's foot or the pinned copy
    /// (`prefix` names its controls apart): an ask's, or a parked bead's
    /// moves. None where the card has none to draw.
    fn band_answers(
        &self,
        model: &Model,
        card: &DecideCard,
        prefix: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let now = chrono::Utc::now();
        match card.ask {
            Some(ask) => {
                let detail: DecisionDetail = model.decision_detail(&card.bead, &now)?;
                let found = detail.asks.iter().find(|a| a.ask == ask)?.clone();
                Some(self.card_answers(&detail, &found, prefix, palette, cx))
            }
            None => {
                let detail = model.waiting_detail(&card.bead, &now)?;
                (!detail.moves.is_empty() && !detail.folded && detail.flow_error.is_empty())
                    .then(|| self.moves_row(&detail, prefix, palette, cx))
            }
        }
    }

    /// The pane of Put aside or Answered: a band for each, its bead, its
    /// question and what became of it; a press opens its card among the
    /// decided, read-only as the history's row is, or answerable early where
    /// it is put aside and the bead's read, made afresh, still has it so
    /// ([`Model::aside_open`]).
    fn talk_decided_bands(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        let now = chrono::Local::now();
        let (title, asks): (&str, Vec<&DecidedAsk>) = match self.decide_section {
            DecideSection::Aside => ("Put aside", model.put_aside()),
            _ => ("Answered", model.answered_today(&now)),
        };
        let mono = select::mono(cx);
        let mut bands = div()
            .id("decided bands")
            .debug_selector(|| "decide bands".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .px(rems(PAGE_GUTTER))
            .py_4()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(BAND_GAP));
        if asks.is_empty() {
            bands = bands.child(
                div()
                    .pt_8()
                    .flex()
                    .justify_center()
                    .text_color(palette.faint)
                    .child(match self.decide_section {
                        DecideSection::Aside => "None put aside.",
                        _ => "None answered today.",
                    }),
            );
        }
        for ask in &asks {
            let key = format!("{} {}", ask.bead, ask.ask);
            let open = Selected::Decided(ask.bead.clone(), ask.ask);
            let outcome = model::outcome_of(ask).word().to_string();
            bands = bands.child(
                band_shell(format!("decide done {key}"), Tone::Quiet, palette)
                    .max_w(px(WIDE_WIDTH))
                    .id(SharedString::from(format!("decide done {key}")))
                    .h(px(BAND_CLOSED))
                    .flex_row()
                    .items_center()
                    .px_3()
                    .cursor_pointer()
                    .hover(|style| style.bg(palette.hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let open = open.clone();
                        this.change(cx, |m| {
                            if !m.decided_expanded() {
                                let _ = m.toggle_decided();
                            }
                            m.select(open)
                        });
                        let _ = window;
                    }))
                    .child(
                        div()
                            .flex_none()
                            .w(px(118.))
                            .truncate()
                            .text_size(rems(TYPE_CODE))
                            .text_color(palette.faint)
                            .when_some(mono.clone(), |el, mono| el.font_family(mono))
                            .child(ask.bead.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pr_4()
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_LABEL))
                            .text_color(palette.faint)
                            .child(model::row_head(&ask.question)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(outcome),
                    ),
            );
        }
        div()
            .debug_selector(|| "decide pane".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(self.reconnect_strip(palette))
            .child(
                div()
                    .h(px(PANE_HEAD))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px(rems(PAGE_GUTTER))
                    .border_b_1()
                    .border_color(palette.line)
                    .child(
                        div()
                            .debug_selector(|| "decide head".to_string())
                            .text_size(rems(TYPE_LABEL + 0.0625))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(div().flex_1())
                    .child(pill(
                        "decide pill done",
                        asks.len().to_string(),
                        false,
                        false,
                        palette,
                    )),
            )
            .child(bands)
    }
}

/// A bead body's first paragraph, as the triage band shows it under the
/// title: up to the first empty line, its lines joined.
pub(crate) fn first_paragraph(body: &str) -> String {
    body.trim()
        .split("\n\n")
        .next()
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of the open band and the bar are plain functions.
    #[test]
    fn the_band_and_bar_say_what_the_card_is_and_what_its_keys_do() {
        let card = DecideCard {
            bead: "yd-p1js".into(),
            ask: Some(31590),
            kind: CardKind::Question,
            depot: "the yard".into(),
            head: "Cut it?".into(),
            since: String::new(),
            default_at: String::new(),
            takes: String::new(),
            matches: true,
        };
        assert_eq!(head_left(&card), "yd-p1js · question · the yard");
        assert_eq!(head_right("14d"), "waiting 14d");
        assert_eq!(head_right(""), "");
        assert_eq!(card_key(&card), "yd-p1js 31590");
        let words = |keys: Vec<(String, String)>| -> Vec<String> {
            keys.into_iter().map(|(k, w)| format!("{k} {w}")).collect()
        };
        let ask = words(bar_keys(CardKind::Question, 4, true, false));
        assert_eq!(ask[0], "1\u{2013}4 pick");
        assert_eq!(ask[1], "\u{23ce} answer");
        assert!(ask.contains(&"pgup pgdn scroll".to_string()));
        assert!(ask.contains(&"x put aside".to_string()));
        let question = bar_keys(CardKind::Question, 4, true, false);
        assert!(question.iter().all(|(key, _)| key != "."));
        // The answer row's button says what the bar and the column say.
        assert_eq!(super::super::asks::PUT_ASIDE, "Put aside");
        let run = words(bar_keys(CardKind::Run, 0, true, false));
        assert!(run[0].ends_with("\u{23ce} approve"));
        let triage = words(bar_keys(CardKind::Triage, 2, false, false));
        assert_eq!(triage[0], "1 2 answer");
        assert_eq!(
            words(bar_keys(CardKind::Move, 1, false, false))[0],
            "1 answer"
        );
        assert!(!triage.contains(&"x put aside".to_string()));
        assert_eq!(
            words(bar_keys(CardKind::Question, 12, true, false))[0],
            "1\u{2013}9 pick"
        );
        // While a decline asks for its words, a question's bar and a run's
        // say what Enter and Esc do then, and the pane's keys follow.
        for (kind, options) in [(CardKind::Question, 4), (CardKind::Run, 0)] {
            let declining = words(bar_keys(kind, options, true, true));
            assert_eq!(
                declining[..3],
                [
                    "\u{23ce} send decline",
                    "esc leave",
                    "\u{2191}\u{2193} card"
                ]
            );
            let usual = words(bar_keys(kind, options, true, false));
            assert!(usual.ends_with(&declining[2..]));
        }
        // The foot is pinned while it is below the pane and some of the band
        // shows; not where the band is wholly below.
        assert!(foot_below(100., 900., 0., 700.));
        assert!(!foot_below(100., 600., 0., 700.));
        assert!(!foot_below(100., 900., -250., 700.));
        assert!(!foot_below(800., 900., 0., 700.));
        // The feed stands the newest first by when each note was written,
        // whatever order the yard served them in; notes of one time as they
        // came, and one whose time does not read last.
        let note = |at: &str| model::CardNote {
            author: "jo".into(),
            at: at.into(),
            text: String::new(),
            files: Vec::new(),
        };
        let notes = [
            note("2026-12-07T09:00:00Z"),
            note(""),
            note("2026-11-23T21:35:00Z"),
            note("2026-12-07T09:00:00Z"),
            note("2026-12-01T09:35:00Z"),
        ];
        assert_eq!(super::super::asks::feed_order(&notes), [0, 3, 4, 2, 1]);
        // A body folds to its first heading and the paragraph under it, or
        // its first paragraph where it opens with none.
        assert_eq!(
            body_lead("## Goal\n\nKnow the share.\n\n## How\n\n- read"),
            ("## Goal\n\nKnow the share.".to_string(), true)
        );
        assert_eq!(
            body_lead("Just this.\n\nAnd more."),
            ("Just this.".to_string(), true)
        );
        assert_eq!(body_lead("Only this."), ("Only this.".to_string(), false));
        assert_eq!(body_lead(""), (String::new(), false));
        assert_eq!(
            first_paragraph("Add OpenAI GPT-Live\nto Settings.\n\nMore."),
            "Add OpenAI GPT-Live to Settings."
        );
    }
}
