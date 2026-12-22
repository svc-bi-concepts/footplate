//! Decide's pane and column. The column lists every card that waits on the
//! person as a row: the asks under Waiting for You, then the ones the yard
//! will take the default of, then the parked beads under Parked, each group
//! folded by a press on its head; then Done's rows. The pane shows
//! the one card picked, alone and from its top, whole with its answer row at
//! its foot (`Footplate::decision` is its scroller); while that foot is below
//! the pane's, the answer row is drawn again pinned there, with the next
//! card's line over it.

use gpui::{
    AnyElement, ClipboardItem, Context, Div, Focusable, FontWeight, SharedString, Window, div,
    prelude::*, px, rems,
};

use super::Expanded;
use super::Footplate;
use super::agents::{MenuEntry, Tone, band_shell, key_bar_fitted, menu_on_right_press};
use super::ask::answer_move_button;
use super::chrome::row_shell;
use super::keys::{APPROVE_KEY, MAC, Row, row, spell};
use super::metrics::{
    HEAD_INSET, LIST_INSET, PANE_HEAD, PANE_SIDE, READING_WIDTH, ROW_LAMP, ROW_TWO, SUB_ROW_INDENT,
};
use super::providers::pill;
use super::ui::{
    button_plain, fold_chevron, in_row, key_tip, key_tipped, keys_hint, tip_words, tipped_row,
};
use super::waiting::{MOVE_HELD, MOVE_UNDERWAY, NEEDS_NOTE};
use super::words::lamp_dot;
use crate::api::DecidedAsk;
use crate::model::{
    self, CardKind, DecideCard, DecisionDetail, Model, Selected, WaitingDetail, decide_asks,
    decide_line, decide_parked_line, decide_waits,
};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_QUESTION, veiled};
use gpui_kit::component::button::Button;
use std::collections::BTreeSet;

/// A read-only band's height in Put aside and Answered.
const BAND_CLOSED: f32 = 44.;
/// The gap between two of those bands.
const BAND_GAP: f32 = 6.;
/// The open card's widest, in pixels at the usual text size: the reading
/// width, since a card is read. What stands under it and the foot pinned over
/// it have the same.
const DECIDE_CARD_MAX: f32 = READING_WIDTH;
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

/// The key a card's ⋯ menu is kept open by in `providers_menu`.
pub(crate) fn menu_key(card: &DecideCard) -> String {
    format!("decide {}", card_key(card))
}

/// The entries of a Decide card's ⋯ menu (for the kit's `PopupMenu`):
/// Show Bead, Copy ID, and, under a separator on an ask, Put Aside.
pub(crate) fn decide_menu_entries(card: &DecideCard) -> Vec<MenuEntry> {
    let prefix = format!("decide band {} menu", card_key(card));
    let mut entries = vec![
        MenuEntry {
            selector: format!("{prefix} show"),
            label: "Show Bead".to_string(),
            separated: false,
            danger: false,
            disabled: false,
            act: {
                let card = card.clone();
                Box::new(move |this, _, cx| this.decide_menu_act(&card, "show", cx))
            },
        },
        MenuEntry {
            selector: format!("{prefix} copy"),
            label: "Copy ID".to_string(),
            separated: false,
            danger: false,
            disabled: false,
            act: {
                let card = card.clone();
                Box::new(move |this, _, cx| this.decide_menu_act(&card, "copy", cx))
            },
        },
    ];
    if card.ask.is_some() {
        let card = card.clone();
        entries.push(MenuEntry {
            selector: format!("{prefix} aside"),
            label: "Put Aside".to_string(),
            separated: true,
            danger: false,
            disabled: false,
            act: Box::new(move |this, _, cx| this.decide_menu_act(&card, "aside", cx)),
        });
    }
    entries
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
const WAITING: &str = "Waiting for You";
/// The head over what was put aside, answered and taken.
const DONE: &str = "Done";
/// The head over the open asks the yard will take the default of.
const DEFAULTING: &str = "Will Take Their Default";
/// The row over the asks the yard took by default in the last days.
const TAKEN: &str = "Taken by Default";
/// The head over the beads parked for the person's move.
const PARKED: &str = "Parked";
/// What the column says at its top while no card stands in it.
const NOTHING: &str = "Nothing waits for you.";

/// A head of Decide's column, in the shape every list's group head has
/// ([`super::ask::group_head`]): its title and count quiet at the meta size,
/// the fold's chevron at its right end. A count is a plain number, and none
/// is drawn where there is nothing to count. `id` is its element id and
/// debug selector, its count's selector after it.
fn decide_head(
    id: &'static str,
    title: &'static str,
    count: Option<usize>,
    open: bool,
    palette: Palette,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .px(px(HEAD_INSET))
        .pt_3()
        .pb_1()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.faint)
        .hover(|style| style.text_color(palette.text))
        .child(title)
        .children(count.map(|n| {
            div()
                .debug_selector(move || format!("{id} count"))
                .font_weight(FontWeight::NORMAL)
                .child(n.to_string())
        }))
        .child(div().flex_1())
        .child(
            div()
                .debug_selector(move || format!("{id} chevron {open}"))
                .flex_none()
                .child(fold_chevron(open, palette.faint)),
        )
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
        .min_h(px(ROW_TWO))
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
                        .items_baseline()
                        .gap_2()
                        .text_size(rems(TYPE_LABEL))
                        .child(div().flex_1().min_w_0().truncate().child(head))
                        .child(
                            div()
                                .debug_selector(move || end_id.clone())
                                .flex_none()
                                .text_size(rems(TYPE_META))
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

/// A line of the column that is read and not pressed, faint, in line with
/// its heads.
fn quiet_line(id: &'static str, words: &'static str, palette: Palette) -> Div {
    div()
        .debug_selector(move || id.to_string())
        .px(px(HEAD_INSET))
        .pt_3()
        .pb_1()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(words)
}

/// A press of the column that shows more of what stands over it: a plain
/// button, its words in line with the rows' heads, with `says` quiet in it
/// after them (its selector is `{id} count`).
pub(crate) fn column_press(
    id: &'static str,
    label: String,
    says: Option<String>,
    palette: Palette,
) -> Pressed {
    let button = in_row(button_plain(id, label))
        .tab_stop(false)
        .text_color(palette.faint)
        .children(says.map(|says| {
            div()
                .debug_selector(move || format!("{id} count"))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(says)
        }));
    Pressed { button }
}

/// What [`column_press`] draws, once it has its press.
pub(crate) struct Pressed {
    button: Button,
}

impl Pressed {
    pub(crate) fn on_click(
        self,
        on: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> Div {
        div()
            .flex()
            .pl(px(LIST_INSET + SUB_ROW_INDENT))
            .child(div().ml(-rems(0.5)).child(self.button.on_click(on)))
    }
}

/// The small words of what a move does, where its label does not say them
/// already: "Move to build" needs no "to build" after it.
fn said_once(label: &str, does: &str) -> String {
    match label.to_lowercase().contains(&does.to_lowercase()) {
        true => String::new(),
        false => does.to_string(),
    }
}

/// How many of a choice's segments stand on each line of a column `room`
/// rems wide, in order: as many as fit, by what their labels come to at the
/// label size with a segment's own padding, and never none.
pub(crate) fn segment_lines(labels: &[&str], room: f32) -> Vec<usize> {
    /// A letter's width at the label size, and a segment's padding, in rems.
    const LETTER: f32 = TYPE_LABEL * 0.52;
    const AROUND: f32 = 1.25;
    let mut lines: Vec<usize> = Vec::new();
    let mut wide = f32::MAX;
    for label in labels {
        let segment = label.chars().count() as f32 * LETTER + AROUND;
        if wide + segment > room {
            lines.push(0);
            wide = 0.;
        }
        wide += segment;
        if let Some(line) = lines.last_mut() {
            *line += 1;
        }
    }
    lines
}

/// A row of the column that is a place and no card: its name on one line,
/// in line with the cards' heads, and at its end what it says of itself,
/// quiet: a number, or few words where it has no number to give. `mark`
/// stands in the lamp's room. `id` is its element id and debug selector,
/// and what it says is `{id} count`.
pub(crate) fn place_row(
    id: &'static str,
    name: &'static str,
    says: Option<String>,
    mark: Option<Div>,
    chosen: bool,
    palette: Palette,
) -> gpui::Stateful<Div> {
    row_shell(id.to_string(), chosen, palette)
        .child(
            div()
                .flex_none()
                .w(px(ROW_LAMP))
                .flex()
                .items_center()
                .children(mark),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(rems(TYPE_LABEL))
                .child(name),
        )
        .children(says.map(|says| {
            div()
                .debug_selector(move || format!("{id} count"))
                .flex_none()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(says)
        }))
}

/// The key hint bar's keys for the open card (b95y's S3): the picks, as
/// many as the card has options (up to nine) in one cap, and what Enter or ⌘Enter
/// sends, then put aside and decline on an ask, then the keys of the pane.
pub(crate) fn bar_keys(kind: CardKind, options: usize, ask: bool, mac: bool) -> Vec<Row> {
    let mut keys: Vec<Row> = Vec::new();
    // One cap for the picks, as the frames write them: `1`, `1 2`, `1–4`.
    let picks = match options.min(9) {
        0 => String::new(),
        1 => "1".to_string(),
        2 => "1 2".to_string(),
        n => format!("1\u{2013}{n}"),
    };
    match kind {
        CardKind::Run => keys.push(row(APPROVE_KEY, "approve", mac)),
        CardKind::Triage | CardKind::Move => {
            if !picks.is_empty() {
                keys.push(row(&picks, "answer", mac));
            }
        }
        CardKind::Question => {
            if !picks.is_empty() {
                keys.push(row(&picks, "pick", mac));
            }
            keys.push(row("enter", "answer", mac));
        }
    }
    if ask {
        keys.push(row("x", "put aside", mac));
        keys.push(row("d", "decline", mac));
    }
    keys.push(row("\u{2191}\u{2193}", "card", mac));
    keys.push(row("pageup · pagedown", "scroll", mac));
    keys.push(row(".", "menu", mac));
    keys.push(row("e", "whole bead", mac));
    keys.push(row("secondary-z", "take the answer back", mac));
    keys
}

/// Whether the open band's foot is below the pane's (b95y's B2): from the
/// band's layout bounds, which the scroll handle keeps free of the offset,
/// the offset now, and the pane's bounds. A band wholly below the pane is
/// not pinned: none of it shows.
pub(crate) fn foot_below(top: f32, bottom: f32, offset: f32, pane_bottom: f32) -> bool {
    top + offset < pane_bottom && bottom + offset > pane_bottom + 1.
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
    /// under them. Waiting for You heads the asks, Will Take Their Default
    /// the open asks that wait on nobody, Parked the beads parked for the
    /// person's move, and Done its rows, Put Aside, Answered Today and Taken
    /// by Default. A head or a row with nothing to say is not drawn, and a
    /// column with no card says so in one line. A press on Waiting for You
    /// from Done's rows goes back to the waiting cards; on it there, it
    /// folds.
    pub(crate) fn decide_column(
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
        let section = self.decide_section;
        let waiting = section == DecideSection::Waiting;
        let asks = decide_asks(&cards);
        let waits = decide_waits(&cards);
        let mut rows: Vec<AnyElement> = Vec::new();
        if cards.is_empty() && !model.waiting_too_old() {
            rows.push(quiet_line("decide none", NOTHING, palette).into_any_element());
        }
        // Waiting for You: the asks. How many of them are new is said under
        // the pointer, since each says it with its dot.
        if waits > 0 {
            let asks_open = !self.groups_folded.contains(WAITING);
            let line = decide_line(&cards, cards.iter().filter(|c| new(c)).count());
            rows.push(
                tipped_row(
                    decide_head("decide waiting", WAITING, Some(waits), asks_open, palette),
                    "decide waiting",
                    tip_words(line),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    match this.decide_section == DecideSection::Waiting {
                        true => this.fold_group(WAITING, cx),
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
        }
        // Under the waits, the asks that name a default, which are no wait:
        // none has a dot, and none counts in the head over them.
        if asks > waits {
            let open_group = !self.groups_folded.contains(DEFAULTING);
            rows.push(self.quiet_head(
                "decide defaulting",
                DEFAULTING,
                Some(asks - waits),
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
        // Parked. The first five rows stand by default; the open card past
        // them unfolds the rest, and the head can fold the whole group. A
        // yard from before the parked queue says so where they would stand,
        // faint and in no red.
        if model.waiting_too_old() {
            rows.push(
                quiet_line("waiting too old", model::WAITING_TOO_OLD, palette).into_any_element(),
            );
        }
        if cards.len() > asks {
            let open_past_fold = open.is_some_and(|at| at >= asks + PARKED_FOLD);
            let folded = self.decide_parked_folded && !open_past_fold;
            let show_all = self.decide_parked_all || open_past_fold;
            let drawn = match show_all {
                true => cards.len(),
                false => cards.len().min(asks + PARKED_FOLD),
            };
            rows.push(
                tipped_row(
                    decide_head(
                        "decide parked",
                        PARKED,
                        Some(cards.len() - asks),
                        !folded,
                        palette,
                    ),
                    "decide parked",
                    tip_words(decide_parked_line(&cards[asks..])),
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
                let all = cards.len() - asks;
                rows.push(
                    column_press(
                        "decide parked more",
                        format!("Show All {all}"),
                        None,
                        palette,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.decide_parked_all = true;
                        cx.notify();
                    }))
                    .into_any_element(),
                );
            }
        }
        // Done: what was put aside, today's answers, and what the yard took
        // by default, whose rows stand under its own.
        let aside = model.put_aside().len();
        let answered = model.answered_today(&now).len();
        let taken = model.taken_by_default(&now);
        let places = [
            ("decide aside", "Put Aside", aside, DecideSection::Aside),
            (
                "decide answered",
                "Answered Today",
                answered,
                DecideSection::Answered,
            ),
        ];
        let places: Vec<_> = places
            .into_iter()
            .filter(|(_, _, n, of)| *n > 0 || section == *of)
            .collect();
        if places.is_empty() && taken.is_empty() {
            return rows;
        }
        let done_open = !self.groups_folded.contains(DONE);
        rows.push(self.quiet_head("decide done", DONE, None, done_open, palette, cx));
        for (id, name, n, of) in places {
            if done_open || section == of {
                let says = (n > 0).then(|| n.to_string());
                rows.push(
                    place_row(id, name, says, None, section == of, palette)
                        .on_click(cx.listener(move |this, _, _, cx| this.show_decide(of, cx)))
                        .into_any_element(),
                );
            }
        }
        let taken_open = done_open && !self.groups_folded.contains(TAKEN);
        if done_open && !taken.is_empty() {
            rows.push(
                place_row(
                    "decide taken",
                    TAKEN,
                    Some(taken.len().to_string()),
                    None,
                    false,
                    palette,
                )
                .child(
                    div()
                        .flex_none()
                        .child(fold_chevron(taken_open, palette.faint)),
                )
                .on_click(cx.listener(|this, _, _, cx| this.fold_group(TAKEN, cx)))
                .into_any_element(),
            );
        }
        let picked = model.selected();
        for ask in taken {
            let chosen = picked == Some(&Selected::Decided(ask.bead.clone(), ask.ask));
            if taken_open || chosen {
                rows.push(self.taken_row(ask, chosen, &now, palette, cx));
            }
        }
        rows
    }

    /// Folds the column's group `title` heads, or opens it again.
    fn fold_group(&mut self, title: &'static str, cx: &mut Context<Self>) {
        if !self.groups_folded.remove(title) {
            self.groups_folded.insert(title);
        }
        cx.notify();
    }

    /// Shows a section of the column in the pane: the open waiting card (the
    /// first opens where none is), or the asks put aside, or today's answers.
    pub(crate) fn show_decide(&mut self, section: DecideSection, cx: &mut Context<Self>) {
        self.decide_section = section;
        self.providers_menu = None;
        self.decide_opened.set(None);
        self.decide_parked_all = false;
        if section == DecideSection::Waiting {
            self.change(cx, |m| match m.open_card(&m.decide_cards()) {
                Some(_) => Vec::new(),
                None => m.step_card(0),
            });
            return;
        }
        cx.notify();
    }

    /// Decide's pane: only the picked card below its head, from the top on a
    /// change of card. A tall card keeps its answer row pinned at the pane's
    /// foot with the next card's line above it; an empty queue says so.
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
            .px_6()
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
            .px(px(PANE_SIDE))
            .py_4()
            .flex()
            .flex_col()
            // The card and what stands under it, centred in the pane.
            .items_center();
        let now = chrono::Utc::now();
        // A parked bead's note line is drawn once it was asked for, while it
        // holds words, and while the picked move needs them. Where it is not drawn the line keeps no keys
        // (the window gives it them as it starts), so that what is typed
        // never goes into a line no one sees: a number picks a move.
        let parked = open
            .map(|at| &cards[at])
            .filter(|card| card.ask.is_none())
            .map(|card| card.bead.clone());
        let noting = parked
            .as_ref()
            .is_none_or(|bead| self.noting_move(model, bead, cx));
        if !noting && self.line.focus_handle(cx).is_focused(window) {
            let view = cx.entity().downgrade();
            window.on_next_frame(move |window, cx| {
                if let Some(view) = view.upgrade() {
                    let focus = view.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
            });
        }
        if let Some(at) = open {
            bands = bands
                .child(self.open_band(model, &cards[at], noting, palette, cx))
                .children(self.band_activity(model, &cards[at], palette, cx));
        }
        if cards.is_empty() {
            bands = bands.child(
                div()
                    .pt_8()
                    .flex()
                    .justify_center()
                    .text_color(palette.faint)
                    .child("Nothing to decide."),
            );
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
                bar_keys(card.kind, options, card.ask.is_some(), MAC)
            }
            None => vec![row("\u{2191}\u{2193}", "card", MAC)],
        };
        div()
            .debug_selector(|| "decide pane".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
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
            // The key hint bar is a key hint: where the window draws
            // none, the pane's body has its height.
            .children(self.hints().then(|| {
                self.foot_clear(
                    key_bar_fitted("decide", &keys, palette)
                        .child(keys_hint("keys hint card", cx).flex_none()),
                )
            }))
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
        let next = cards.get(at + 1).map(|next| {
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
        let pinned = div()
            .debug_selector(|| "decide pinned".to_string())
            .occlude()
            .w_full()
            .max_w(rems(DECIDE_CARD_MAX / 16.))
            .bg(palette.ground)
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
        // The toast stands clear of the whole foot, its edge with it.
        Some(
            self.clear_of_toast(div())
                .absolute()
                .bottom_0()
                .left(px(PANE_SIDE))
                .right(px(PANE_SIDE))
                .flex()
                .justify_center()
                .child(pinned),
        )
    }

    /// Opens the card `by` after the open one, as ↑↓ and the next card's
    /// line do: its band's top meets the pane's top.
    pub(crate) fn step_decide(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let cards = model.decide_cards();
        if cards.is_empty() {
            return;
        }
        let at = match model.open_card(&cards) {
            Some(at) => at.saturating_add_signed(by).min(cards.len() - 1),
            None => 0,
        };
        let card = cards[at].clone();
        self.open_decide(card, cx);
    }

    /// Opens a card's band: its bead's row, then its ask, each through the
    /// window's own switch, so that what is typed stays with the row or the
    /// ask it was typed for.
    pub(crate) fn open_decide(&mut self, card: DecideCard, cx: &mut Context<Self>) {
        self.providers_menu = None;
        self.declining = None;
        self.decide_note = None;
        // An answer still waited for does not take the person from here.
        self.answer_wanted = None;
        // A parked card opened, by the keys or the next card's line, shows
        // its row: its section opens.
        if card.ask.is_none() {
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

    /// Whether ↑↓ step Decide's cards: its pane shows the waiting cards.
    pub(crate) fn decide_steps(&self) -> bool {
        !self.sheet_open()
            && self.decide_section == DecideSection::Waiting
            && matches!(
                self.model.as_ref().and_then(|m| m.selected()),
                Some(Selected::Decision(_) | Selected::Waiting(_))
            )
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
        // An ask not opened yet has the accent's dot, in the room every row
        // keeps for one, so that the heads stand in one line.
        let lamp = new
            .then(|| lamp_dot("you", format!("decide row lamp {key}"), palette))
            .flatten();
        let head_key = key.clone();
        self.card_menu_row(
            row_shell(format!("decide row {key}"), chosen, palette),
            card,
            chosen,
            palette,
            cx,
        )
        .min_h(px(ROW_TWO))
        .items_start()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.decide_section = DecideSection::Waiting;
            this.open_decide(open.clone(), cx);
        }))
        .child(
            div()
                .flex_none()
                .w(px(ROW_LAMP))
                .h(select::line_of(TYPE_LABEL))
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
                        .text_size(rems(TYPE_LABEL))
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

    /// A card's row, which a right press opens the card's menu at: the row
    /// keeps the pointer's ground while the menu is open.
    fn card_menu_row(
        &self,
        row: gpui::Stateful<Div>,
        card: &DecideCard,
        chosen: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let key = menu_key(card);
        let open = self.menu_at_pointer(&key);
        menu_on_right_press(row, key, cx)
            .when(open && !chosen, |el| el.bg(palette.under_pointer(false)))
    }

    /// The head of one of the column's quiet groups, in the shape of every
    /// group head, which a press folds: its title and how many rows it has.
    fn quiet_head(
        &self,
        id: &'static str,
        title: &'static str,
        count: Option<usize>,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        decide_head(id, title, count, open, palette)
            .on_click(cx.listener(move |this, _, _, cx| this.fold_group(title, cx)))
            .into_any_element()
    }

    /// A row of "Will Take Their Default": the question, the time the yard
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
        let row = quiet_row(
            format!("decide row {}", card_key(card)),
            card.head.clone(),
            model::day_clock(&card.default_at, now),
            format!("{} · takes {}", card.bead, card.takes),
            chosen,
            palette,
        );
        self.card_menu_row(row, card, chosen, palette, cx)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.decide_section = DecideSection::Waiting;
                this.open_decide(open.clone(), cx);
            }))
            .into_any_element()
    }

    /// A row of "Taken by Default": the question, how long ago the yard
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
            let open = open.clone();
            this.change(cx, |m| m.select(open));
        }))
        .into_any_element()
    }

    /// Does what a card's menu item says, and shuts the menu.
    pub(crate) fn decide_menu_act(
        &mut self,
        card: &DecideCard,
        word: &str,
        cx: &mut Context<Self>,
    ) {
        self.providers_menu = None;
        match word {
            "copy" => {
                cx.write_to_clipboard(ClipboardItem::new_string(card.bead.clone()));
                cx.notify();
            }
            "aside" => {
                if let Some(ask) = card.ask
                    && self.write_sending(&card.bead, ask).is_none()
                {
                    self.send_later(card.bead.clone(), ask, cx);
                }
            }
            _ => {
                self.open_decide(card.clone(), cx);
                if let Some(ask) = card.ask {
                    let expanded = self.model.as_ref().is_some_and(|m| {
                        m.decision_detail(&card.bead, &chrono::Utc::now())
                            .is_some_and(|d| d.asks.iter().any(|a| a.ask == ask && a.expanded))
                    });
                    if !expanded {
                        self.expand_for(card.bead.clone(), ask, cx);
                    }
                }
            }
        }
    }

    /// The open card's menu, by `.`, where Decide shows the waiting cards.
    pub(crate) fn open_decide_menu(&mut self, cx: &mut Context<Self>) {
        if !self.decide_steps() {
            return;
        }
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let cards = model.decide_cards();
        if let Some(at) = model.open_card(&cards) {
            self.providers_menu = Some(menu_key(&cards[at]));
            self.menu_select_first = true;
            cx.notify();
        }
    }

    /// The card whose menu stands open in Decide, if one does: the keys
    /// its items name act on it.
    pub(crate) fn decide_menu_card(&self) -> Option<DecideCard> {
        let open = self.providers_menu.as_deref()?;
        if !self.decide_steps() {
            return None;
        }
        self.model
            .as_ref()?
            .decide_cards()
            .into_iter()
            .find(|card| menu_key(card) == open)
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
            .max_w(rems(DECIDE_CARD_MAX / 16.))
            .bg(palette.ground)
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
                        None => band = band.child(reading(palette)),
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
                        .child(reading(palette))
                }
            },
            None => match model.waiting_detail(&card.bead, &now) {
                Some(detail) => {
                    band = band.child(self.parked_body(model, &detail, noting, palette, cx))
                }
                None => band = band.child(reading(palette)),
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
            .max_w(rems(DECIDE_CARD_MAX / 16.))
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
                        true => key_tip("\u{25be} Fold the bead", &spell("e", MAC)),
                        false => key_tip("\u{25b8} Read the whole bead", &spell("e", MAC)),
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
            .children(about.map(|text| div().text_size(rems(TYPE_BODY)).child(text)));
        if detail.folded || !detail.flow_error.is_empty() || detail.moves.is_empty() {
            return body.child(self.moves_block_noting(detail, noting, palette, cx));
        }
        let quiet = |selector: String, words: &str| {
            div()
                .debug_selector(move || selector.clone())
                .text_size(rems(TYPE_BODY))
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
        .child(match noting {
            true => self.composer_box(cx).debug_selector({
                let bead = bead.clone();
                move || format!("waiting note {bead}")
            }),
            false => self.add_note(cx),
        })
        .children(self.refused.get(&(bead.clone(), 0)).map(|why| {
            div()
                .debug_selector({
                    let bead = bead.clone();
                    move || format!("waiting refused {bead}")
                })
                .text_size(rems(TYPE_BODY))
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
    /// (`to the backlog`, `closes it`). The pick is filled, the one
    /// Return makes, and none is before a pick. A move that waits for a note
    /// says so in its small words: a press on it picks it and types in the
    /// line it wants, and makes it once the line holds some.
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
        // A move's number is its key: on its chip while the window draws
        // its key hints, and under the pointer where it draws none.
        let hints = self.hints();
        let mut row = div().flex().flex_wrap().items_center().gap_2();
        for how in &detail.moves {
            let waits = how.note_required && !has_words;
            let click = (!held && !underway).then(|| {
                let bead = detail.bead.clone();
                let number = how.number;
                cx.listener(
                    move |this, _: &gpui::ClickEvent, window: &mut Window, cx| match waits {
                        true => this.note_move(bead.clone(), number, window, cx),
                        false => this.make_move(bead.clone(), number, cx),
                    },
                )
            });
            let id = format!("{prefix}decide move {} {}", detail.bead, how.number);
            let button = answer_move_button(
                id.clone(),
                hints.then(|| how.number.to_string()),
                how.label.clone(),
                match waits {
                    true => NEEDS_NOTE.to_string(),
                    false => said_once(&how.label, &how.does),
                },
                how.chosen,
                palette,
                click,
            );
            row = row.child(match hints {
                true => button,
                false => key_tipped(button, &id, key_tip(&how.label, &how.number.to_string())),
            });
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
                let row = self.card_answers(&detail, &found, prefix, palette, cx);
                // The line under a run card's own moves is below the fold
                // with them: their copy has its own.
                let promise = self.run_promise(&card.bead, &found, "promise pinned", palette);
                Some(match promise {
                    Some(promise) => div().flex().flex_col().gap_2p5().child(row).child(promise),
                    None => row,
                })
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
            .px(px(PANE_SIDE))
            .py_4()
            .flex()
            .flex_col()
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
                    .id(SharedString::from(format!("decide done {key}")))
                    .h(px(BAND_CLOSED))
                    .flex_row()
                    .items_center()
                    .px_3()
                    .cursor_pointer()
                    .hover(|style| style.bg(veiled(palette.hover, palette.raised)))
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
            .child(
                div()
                    .h(px(PANE_HEAD))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_6()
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

/// The quiet line of a card whose bead is not read yet.
fn reading(palette: Palette) -> Div {
    div().text_color(palette.faint).child("Reading the bead.")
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

    /// A move's button says what it does once.
    #[test]
    fn a_move_says_what_it_does_once() {
        assert_eq!(said_once("Accept", "to the backlog"), "to the backlog");
        assert_eq!(said_once("Move to build", "to build"), "");
        assert_eq!(said_once("Drop", ""), "");
    }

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
        };
        assert_eq!(head_left(&card), "yd-p1js · question · the yard");
        assert_eq!(head_right("14d"), "waiting 14d");
        assert_eq!(head_right(""), "");
        assert_eq!(card_key(&card), "yd-p1js 31590");
        assert_eq!(menu_key(&card), "decide yd-p1js 31590");
        // The bar as it reads, on a Mac and elsewhere.
        for (mac, enter, approve, last) in [
            (true, "\u{21b5}", "\u{2318}\u{21b5}", "\u{2318}Z"),
            (false, "Enter", "Ctrl+Enter", "Ctrl+Z"),
        ] {
            let bar = |kind, options, ask| -> Vec<String> {
                let keys = bar_keys(kind, options, ask, mac).into_iter();
                keys.map(|key| format!("{} {}", key.keys, key.what))
                    .collect()
            };
            let ask = bar(CardKind::Question, 4, true);
            assert_eq!(ask[0], "1\u{2013}4 pick");
            assert_eq!(ask[1], format!("{enter} answer"));
            assert!(ask.contains(&"PgUp · PgDn scroll".to_string()));
            assert!(ask.contains(&"X put aside".to_string()));
            assert_eq!(ask.last(), Some(&format!("{last} take the answer back")));
            let run = bar(CardKind::Run, 0, true);
            assert_eq!(run[0], format!("{approve} approve"));
            let triage = bar(CardKind::Triage, 2, false);
            assert_eq!(triage[0], "1 2 answer");
            assert_eq!(bar(CardKind::Move, 1, false)[0], "1 answer");
            assert!(!triage.contains(&"X put aside".to_string()));
            assert_eq!(bar(CardKind::Question, 12, true)[0], "1\u{2013}9 pick");
        }
        // The answer row's button says what the bar and the column say.
        assert_eq!(super::super::asks::PUT_ASIDE, "Put aside");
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
