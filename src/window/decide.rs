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
use super::agents::{MenuEntry, key_bar_fitted, menu_on_right_press};
use super::ask::{Approval, PINNED_OPTIONS, answer_move_button, card_plain, pins_options};
use super::bead::{crew_note_leads, crew_note_line};
use super::chrome::{fault_line, row_shell};
use super::commands::{self, Id};
use super::elsewhere;
use super::keys::{APPROVE_KEY, MAC, Row, row};
use super::metrics::{
    GROUP_GAP, HEAD_INSET, LIST_INSET, PANE_SIDE, RADIUS_CONTROL, READING_WIDTH, ROW_LAMP, ROW_ONE,
    ROW_TWO, SUB_ROW_INDENT,
};
use super::ui::{
    PaneHead, button_filled, button_plain, empty_state, fold_chevron, group, group_row, in_row,
    keys_hint, measure, pane_head, scrolls, section_label, semaphore_glyph_at, send_held,
    text_measured, tip_of, tip_words, tipped, tipped_row,
};
use super::waiting::{MOVE_HELD, MOVE_UNDERWAY, note_words};
use super::words::{begun, lamp_dot};
use crate::api::DecidedAsk;
use crate::model::{
    self, CardKind, DecideCard, DecisionDetail, Model, Selected, WaitingDetail, decide_asks,
    decide_line, decide_live, decide_parked_line, decide_waits,
};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META, TYPE_QUESTION, TYPE_READ};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, Sizable as _};
use std::collections::BTreeSet;

/// The notes Activity shows under a card before "Show all".
const ACTIVITY_SHOWN: usize = 3;
/// Parked beads in the column before the remaining rows fold behind a link.
const PARKED_FOLD: usize = 5;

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
            more: super::agents::MenuMore::default(),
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
            more: super::agents::MenuMore::default(),
        },
    ];
    // One that ran out would come back as dead as it went.
    if card.ask.is_some() && !card.ran_out {
        let card = card.clone();
        entries.push(MenuEntry {
            selector: format!("{prefix} aside"),
            label: "Put Aside".to_string(),
            separated: true,
            danger: false,
            disabled: false,
            act: Box::new(move |this, _, cx| this.decide_menu_act(&card, "aside", cx)),
            more: super::agents::MenuMore::default(),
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
/// it waits where the yard said when it began (`question · yardr · 3d`), or
/// how long a general card is good for (`run · yardr · 41 minutes left`).
pub(crate) fn row_meta(card: &DecideCard, waits: &str) -> String {
    match waits.is_empty() {
        true => format!("{} · {}", card.kind.word(), card.depot),
        false => format!("{} · {} · {waits}", card.kind.word(), card.depot),
    }
}

/// Whether `card` reads as new: an ask the person has not opened, by the
/// asks `seen` in this yard. A parked bead is never new, nor an ask the
/// yard will take the default of or one that ran out, which wait on nobody.
pub(crate) fn is_new(card: &DecideCard, seen: Option<&BTreeSet<String>>) -> bool {
    card.waits() && !seen.is_some_and(|seen| seen.contains(&card_key(card)))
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

/// The head over the asks, which a press folds.
const WAITING: &str = "Waiting for You";
/// The head over what was put aside, answered and taken.
const DONE: &str = "Done";
/// The head over the open asks the yard will take the default of.
const DEFAULTING: &str = "Will Take Their Default";
/// The head over the general cards whose hour is over, which approve nothing.
const RAN_OUT: &str = "Ran Out";
/// The row over the asks the yard took by default in the last days.
const TAKEN: &str = "Taken by Default";
/// The head over the beads parked for the person's move.
const PARKED: &str = "Parked";
/// The least of a quiet row's head that is read beside what stands at the
/// row's end, in rems: with less room than this the end goes under it.
const QUIET_HEAD_MIN: f32 = 5.;
/// What the column says at its top while no card stands in it, and the pane
/// while none is open.
const NOTHING: &str = "Nothing waits for you.";
/// The same where another yard of the list has something that waits.
const NOTHING_HERE: &str = "Nothing Waits for You Here";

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
        .child(div().min_w_0().truncate().child(title))
        .children(count.map(|n| {
            div()
                .debug_selector(move || format!("{id} count"))
                .font_weight(FontWeight::NORMAL)
                .child(text_measured(&format!("{id} count"), n.to_string()))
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
/// and `line` under it, quiet. Where the column has no room for both, `end`
/// stands under the head. `id` is its element id and debug selector.
fn quiet_row(
    id: String,
    head: String,
    end: String,
    line: String,
    chosen: bool,
    palette: Palette,
) -> gpui::Stateful<Div> {
    let head_id = format!("{id} head");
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
                        .flex_wrap()
                        .items_baseline()
                        .gap_x_2()
                        .text_size(rems(TYPE_LABEL))
                        .child(
                            div()
                                .debug_selector(move || head_id.clone())
                                .flex_1()
                                .min_w(rems(QUIET_HEAD_MIN))
                                .truncate()
                                .child(head),
                        )
                        .child(
                            div()
                                .debug_selector(move || end_id.clone())
                                .flex_none()
                                .max_w_full()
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
/// already: "Move to build" needs no "to build" after it, and "Move to
/// building" does.
fn said_once(label: &str, does: &str) -> String {
    match says(label, does) {
        true => String::new(),
        false => does.to_string(),
    }
}

/// Whether `label` has `words` in it whole, in any case: a stage's name is
/// not said by a longer one it begins.
pub(crate) fn says(label: &str, words: &str) -> bool {
    let (label, words) = (label.to_lowercase(), words.to_lowercase());
    let part = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    label.match_indices(&words).any(|(at, found)| {
        !label[..at].ends_with(part) && !label[at + found.len()..].starts_with(part)
    })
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
/// quiet: a number. `id` is its element id and debug selector, and what it
/// says is `{id} count`.
pub(crate) fn place_row(
    id: &'static str,
    name: &'static str,
    says: Option<String>,
    chosen: bool,
    palette: Palette,
) -> gpui::Stateful<Div> {
    row_shell(id.to_string(), chosen, palette)
        .child(div().flex_none().w(px(ROW_LAMP)))
        .child(
            div()
                .flex_none()
                .max_w_full()
                .truncate()
                .text_size(rems(TYPE_LABEL))
                .child(name),
        )
        .child(div().flex_1())
        .children(says.map(|says| {
            div()
                .debug_selector(move || format!("{id} count"))
                .min_w_0()
                .truncate()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(says)
        }))
}

/// The key hint bar's keys for the open card (b95y's S3): the picks, as
/// many as the card has options (up to nine) in one cap, and what Enter or ⌘Enter
/// sends, then put aside and decline on an ask, then the keys of the pane. A
/// card that ran out has what asks again where another approves, and is not
/// put aside: it would come back as dead as it went.
pub(crate) fn bar_keys(
    kind: CardKind,
    options: usize,
    ask: bool,
    ran_out: bool,
    mac: bool,
) -> Vec<Row> {
    let mut keys: Vec<Row> = Vec::new();
    // One cap for the picks, as the frames write them: `1`, `1 2`, `1–4`.
    let picks = match options.min(9) {
        0 => String::new(),
        1 => "1".to_string(),
        2 => "1 2".to_string(),
        n => format!("1\u{2013}{n}"),
    };
    match kind {
        CardKind::Run if ran_out => keys.push(row(APPROVE_KEY, "ask again", mac)),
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
    if ask && !ran_out {
        keys.push(row("x", "put aside", mac));
    }
    if ask {
        keys.push(row("d", "decline", mac));
    }
    keys.push(row("\u{2191}\u{2193}", "card", mac));
    keys.push(row("pageup · pagedown", "scroll", mac));
    keys.push(row(".", "menu", mac));
    keys.push(row("e", "whole bead", mac));
    keys.push(row("secondary-z", "change the last answer", mac));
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
fn nothing_waits(palette: Palette) -> Div {
    div()
        .debug_selector(|| "decide clear".to_string())
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .text_center()
        .text_color(palette.faint)
        .child(
            Icon::new(IconName::CircleCheck)
                .large()
                .text_color(palette.faint),
        )
        .child(NOTHING)
}

impl Footplate {
    /// What stands in the pane with no card open: that nothing waits, and
    /// where something does in another yard, which, with the way there.
    fn nothing_open(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let yards = self.waits_elsewhere();
        let Some(words) = elsewhere::waits_words(&yards) else {
            return nothing_waits(palette);
        };
        let go = button_filled("decide next yard", format!("Go to {}", yards[0].0))
            .on_click(cx.listener(|this, _, window, cx| this.next_waiting(window, cx)));
        empty_state(
            "decide elsewhere",
            Icon::new(IconName::CircleCheck)
                .size(px(32.))
                .text_color(palette.faint)
                .into_any_element(),
            NOTHING_HERE,
            &words,
            Some(tipped(
                go,
                "decide next yard",
                commands::tip(Id::NextWaiting),
            )),
            palette,
        )
    }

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
        let live = decide_live(&cards);
        let mut rows: Vec<AnyElement> = Vec::new();
        if cards.is_empty() && !model.waiting_too_old() {
            rows.push(quiet_line("decide none", NOTHING, palette).into_any_element());
        }
        // Waiting for You: the asks. The head has the number every other place
        // has, which counts beads: under the pointer it says how many
        // questions they have where that is more, and how many are new, since
        // each says it with its dot.
        if waits > 0 {
            let asks_open = !self.groups_folded.contains(WAITING);
            let line = decide_line(&cards, cards.iter().filter(|c| new(c)).count());
            rows.push(
                tipped_row(
                    decide_head(
                        "decide waiting",
                        WAITING,
                        Some(model.decisions_count()),
                        asks_open,
                        palette,
                    ),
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
                    let in_view = self.row_in_view(chosen, at == 0);
                    let row = self.card_row(card, chosen, new(card), &now, palette, cx);
                    rows.push(row.children(in_view).into_any_element());
                }
            }
        }
        // Under the waits, the asks that name a default, which are no wait:
        // none has a dot, and none counts in the head over them.
        if live > waits {
            let open_group = !self.groups_folded.contains(DEFAULTING);
            rows.push(self.quiet_head(
                "decide defaulting",
                DEFAULTING,
                Some(live - waits),
                open_group,
                palette,
                cx,
            ));
            for (at, card) in cards.iter().enumerate().take(live).skip(waits) {
                if open_group || open == Some(at) {
                    let chosen = waiting && open == Some(at);
                    let in_view = self.row_in_view(chosen, at == 0);
                    let row = self.defaulting_row(card, chosen, &now, palette, cx);
                    rows.push(row.children(in_view).into_any_element());
                }
            }
        }
        // Then the general cards whose hour is over: they approve nothing, so
        // they wait on nobody and count in no number either.
        if asks > live {
            let open_group = !self.groups_folded.contains(RAN_OUT);
            rows.push(self.quiet_head(
                "decide ran out",
                RAN_OUT,
                Some(asks - live),
                open_group,
                palette,
                cx,
            ));
            for (at, card) in cards.iter().enumerate().take(asks).skip(live) {
                if open_group || open == Some(at) {
                    let chosen = waiting && open == Some(at);
                    let in_view = self.row_in_view(chosen, at == 0);
                    let row = self.ran_out_row(card, chosen, &now, palette, cx);
                    rows.push(row.children(in_view).into_any_element());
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
                    let in_view = self.row_in_view(chosen, at == 0);
                    let row = self.card_row(card, chosen, false, &now, palette, cx);
                    rows.push(row.children(in_view).into_any_element());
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
                    place_row(id, name, says, section == of, palette)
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
                let row = self.taken_row(ask, chosen, &now, palette, cx);
                rows.push(
                    row.children(self.row_in_view(chosen, false))
                        .into_any_element(),
                );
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
    /// first question that waits opens where none is, and with none the pane
    /// says that nothing waits), or the asks put aside, or today's answers,
    /// over a card of theirs that stands there.
    pub(crate) fn show_decide(&mut self, section: DecideSection, cx: &mut Context<Self>) {
        self.decide_section = section;
        self.screen_open = None;
        self.providers_menu = None;
        self.decide_opened.set(None);
        self.decide_parked_all = false;
        if section == DecideSection::Waiting {
            self.change(cx, Model::show_waiting);
            self.card_opened();
            return;
        }
        self.change(cx, |m| {
            m.shut_decided();
            Vec::new()
        });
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
            self.pane_to_top();
        }
        self.decide_opened.set(opened);
        let mut bands = div()
            .id("decision")
            .debug_selector(|| "decide bands".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .px(px(PANE_SIDE))
            .py(px(GROUP_GAP))
            .flex()
            .flex_col();
        let now = chrono::Utc::now();
        // A parked bead's note line is drawn once it was asked for, while it
        // holds words, and while the picked move needs them. Where it is not
        // drawn the line keeps no keys (the window gives it them as it
        // starts), so that what is typed never goes into a line no one sees:
        // a number picks a move.
        let parked = open
            .map(|at| &cards[at])
            .filter(|card| card.ask.is_none())
            .map(|card| card.bead.clone());
        let noting = parked
            .as_ref()
            .is_none_or(|bead| self.noting_move(model, bead, cx));
        // With no card open none of the fields is drawn, and one that kept
        // the keys as its card went would leave the arrows dead.
        let undrawn = match open {
            Some(_) => !noting && self.line.focus_handle(cx).is_focused(window),
            None => [
                self.line.focus_handle(cx),
                self.secret.focus_handle(cx),
                self.typeback.focus_handle(cx),
            ]
            .iter()
            .any(|field| field.is_focused(window)),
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
        // With nothing open the pane says that nothing waits here, and where
        // something does.
        let empty = open.is_none().then(|| {
            div()
                .debug_selector(|| "decide empty".to_string())
                .size_full()
                .p(px(PANE_SIDE))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(self.nothing_open(palette, cx))
        });
        // The pinned foot, while the open band's foot is below the fold: the
        // next card's line over the answer row, at the band's width.
        let standing = self.decide_foot(model, window);
        self.recheck_foot(standing, window, cx);
        let foot = match (standing.pinned, open) {
            (true, Some(at)) => self.pinned_foot(model, &cards, at, standing, palette, cx),
            _ => None,
        };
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
                let mut keys = bar_keys(card.kind, options, card.ask.is_some(), card.ran_out, MAC);
                // While a decline waits for its words Return sends it: it
                // answers nothing, and no key approves.
                if (card.ask).is_some_and(|ask| self.declines(&card.bead, ask)) {
                    let sends = [APPROVE_KEY, "enter"].map(|key| row(key, "", MAC).code);
                    for key in keys.iter_mut().filter(|key| sends.contains(&key.code)) {
                        *key = row("enter", "send decline", MAC);
                    }
                }
                keys
            }
            None => {
                let mut keys = vec![row("\u{2191}\u{2193}", "card", MAC)];
                if !self.waits_elsewhere().is_empty() {
                    keys.push(row("secondary-j", "next yard", MAC));
                }
                keys
            }
        };
        div()
            .group(super::asks::CARD_DROP)
            .debug_selector(|| "decide pane".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.decide_pane_head("Decide", None, palette, cx))
            .child(match empty {
                Some(empty) => div().flex_1().min_h_0().child(empty),
                None => scrolls(bands, &self.decision).children(foot),
            })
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
        ) && !self.foot_crowds(model)
    }

    /// Whether the pinned foot would leave a card no room to be read in, as
    /// in the smallest window at the largest text, with a number to type back
    /// or a refusal over the row: the card has the pane then, and its answer
    /// row at its end.
    fn foot_crowds(&self, model: &Model) -> bool {
        let Some(key) = self.open_foot(model) else {
            return false;
        };
        let least = CARD_LEAST * f32::from(self.settings.text);
        (self.decide_foot_high.get()).is_some_and(|(of, high)| {
            of == key && f32::from(self.decision.bounds().size.height) - high < least
        })
    }

    /// The same of the open card, a parked bead's as well.
    fn open_foot(&self, model: &Model) -> Option<u64> {
        let cards = model.decide_cards();
        let card = &cards[model.open_card(&cards)?];
        Some(self.foot_key(model, &card.bead, card.ask.unwrap_or(0)))
    }

    /// What the height of a card's pinned foot goes by, without the options that
    /// stand in it only where there is room.
    fn foot_key(&self, model: &Model, bead: &str, ask: u64) -> u64 {
        let wide = f32::from(self.decision.bounds().size.width) as i32;
        let refused = self.refused.contains_key(&(bead.to_string(), ask));
        let state = (
            refused,
            self.declines(bead, ask),
            model.sending(bead, ask).is_some(),
            model.ran_out(bead, ask),
        );
        select::key((bead, ask, self.settings.text, wide, state))
    }

    /// What the pane's foot holds now ([`Foot`]), from the bounds the last
    /// frame laid out.
    pub(crate) fn decide_foot(&self, model: &Model, window: &Window) -> Foot {
        if !self.decide_pinned(model) {
            return Foot::default();
        }
        let pane = self.decision.bounds();
        let high = f32::from(pane.size.height);
        let next = high >= NEXT_LEAST;
        let options = self.pinnable(model).is_some_and(|(options, gated)| {
            let rest = self.rest_under_options(model, f32::from(window.rem_size()), gated);
            // None of the card's own rows shows where their place is not
            // known yet: the frame after says.
            let under =
                (self.decide_options_top.get()).map_or(high, |top| top - f32::from(pane.top()));
            pins_options(options, under, rest, high)
        });
        Foot {
            link: (self.options_link(f32::from(window.rem_size()))).is_some(),
            pinned: true,
            next,
            options,
            unread: self.open_command_unread(),
        }
    }

    /// The open run card: one that waits, or one put aside, which is approved
    /// from its own card too.
    pub(super) fn open_command(&self, model: &Model) -> Option<(String, u64)> {
        let (bead, ask) = match model.selected()? {
            Selected::Decided(bead, ask) => (bead.clone(), *ask),
            _ => model.current_ask()?,
        };
        model.approving(&bead, ask)?;
        Some((bead, ask))
    }

    /// Where the pane's room for the open card ends: at the pinned foot's top,
    /// or at the pane's own.
    pub(super) fn command_floor(&self) -> f32 {
        let bottom = f32::from(self.decision.bounds().bottom());
        if !self.model.as_ref().is_some_and(|m| self.decide_pinned(m)) {
            return bottom;
        }
        // The frame that draws it says; until then a high one is meant.
        (self.decide_foot_top.get()).unwrap_or(bottom - FOOT_HIGH)
    }

    /// The options of the open card, where it is a question with some, and
    /// whether it takes its number back.
    fn pinnable(&self, model: &Model) -> Option<(usize, bool)> {
        let cards = model.decide_cards();
        let card = &cards[model.open_card(&cards)?];
        let ask = card.ask?;
        let full = model.bead_ask(&card.bead, ask)?;
        let code = model.shows_code(&card.bead, ask);
        (full.secret.is_none() && full.run.is_none() && !code).then(|| {
            let gate = self.card_approval(&card.bead, ask);
            (full.options.len(), gate == Approval::TypeBack)
        })
    }

    /// How many options the open question has, where its answer row stands
    /// pinned with none of them in view over it and the pane is too low for
    /// the foot to repeat them: the row then leads to them. `rem` is the
    /// size of the text, and the rest is as the last frame laid it out.
    pub(crate) fn options_link(&self, rem: f32) -> Option<usize> {
        let model = self.model.as_ref()?;
        if !self.decide_pinned(model) {
            return None;
        }
        let (options, gated) = self.pinnable(model)?;
        let pane = self.decision.bounds();
        let high = f32::from(pane.size.height);
        let under = self.decide_options_top.get()? - f32::from(pane.top());
        let rest = self.rest_under_options(model, rem, gated);
        super::ask::links_options(options, under, rest, high).then_some(options)
    }

    /// The height of the open question's foot without its options, with a
    /// refusal where one stands there: the foot repeats the options, or leads
    /// to them, by this one height, so that never neither does.
    fn rest_under_options(&self, model: &Model, rem: f32, gated: bool) -> f32 {
        let pane = self.decision.bounds();
        let (high, wide) = (f32::from(pane.size.height), f32::from(pane.size.width));
        let refused = (model.current_ask()).is_some_and(|at| self.refused.contains_key(&at));
        foot_rest(rem, wide, high >= NEXT_LEAST, gated)
            + if refused { REFUSED_HIGH * rem } else { 0. }
    }

    /// Brings the open card's foot into view, once the line for a move's note
    /// has been drawn there: a tall card, or a low window, has it below the
    /// pane, and what is typed would go where no one sees it.
    pub(crate) fn show_card_foot(&self, window: &Window, cx: &mut Context<Self>) {
        let view = cx.entity().downgrade();
        // The next frame draws the line, and the one after knows its place.
        window.on_next_frame(move |window, _| {
            window.on_next_frame(move |_, cx| {
                let Some(view) = view.upgrade() else {
                    return;
                };
                view.update(cx, |this, cx| this.card_foot_in_view(None, cx));
            });
        });
    }

    /// Scrolls to the open card's foot where it is below the pane, as the last
    /// frame laid it out, but not past the `part` of it that is asked for: in a
    /// low pane the foot may be the higher of the two.
    fn card_foot_in_view(
        &mut self,
        part: Option<gpui::Bounds<gpui::Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let (pane, at) = (self.decision.bounds(), self.decision.offset());
        // A card dealt with has its foot there too, though no row of it stands
        // pinned.
        let foot = (self.decision.bounds_for_item(0)).filter(|band| {
            let (top, end) = (f32::from(band.top()), f32::from(band.bottom()));
            foot_below(top, end, f32::from(at.y), f32::from(pane.bottom()))
        });
        self.scroll_to_foot(foot.map(|band| band.bottom() + at.y), part, cx);
    }

    /// The same for a `foot` that ends elsewhere, in the window as `part` is.
    fn scroll_to_foot(
        &mut self,
        foot: Option<gpui::Pixels>,
        part: Option<gpui::Bounds<gpui::Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let pane = self.decision.bounds();
        // With the inset under it that the pane has at its end.
        let mut by = foot.map_or(px(0.), |foot| pane.bottom() - foot - px(GROUP_GAP));
        if let Some(part) = part {
            by += (pane.top() + px(PANE_SIDE) - (part.top() + by)).max(px(0.));
        }
        if by != px(0.) {
            let mut to = self.decision.offset();
            to.y += by;
            self.decision.set_offset(to);
            cx.notify();
        }
    }

    /// `block`, the field of the number typed back or why the yard refused the
    /// answer, measured where the open card's foot is to be shown: it is from
    /// the first of them on, since the field keeps the keys.
    pub(super) fn foot_part(&self, block: Div) -> Div {
        if !self.card_foot_shows.get() {
            return block;
        }
        let at = self.card_foot_part.clone();
        let measure = gpui::canvas(
            move |bounds, _, _| {
                let whole = at.get().map_or(bounds, |before| before.union(&bounds));
                at.set(Some(whole));
            },
            |_, _, _, _| {},
        );
        (div().relative().child(block)).child(measure.absolute().inset_0())
    }

    /// After the frame, asks again what the foot holds, with the bounds that
    /// frame laid out, and draws again where it changed: a card just opened
    /// or grown is measured only once it is drawn. Where nothing stands pinned,
    /// the card's own foot comes into view if it is asked for
    /// (`Footplate::show_answer_row`).
    fn recheck_foot(&self, drawn: Foot, window: &Window, cx: &mut Context<Self>) {
        let view = cx.entity().downgrade();
        let shows = self.card_foot_shows.take();
        // What a narrow pane leaves out (`feed_has_days`) goes by its width.
        let wide = self.decision.bounds().size.width;
        window.on_next_frame(move |window, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    let now = (this.model.as_ref())
                        .map(|m| this.decide_foot(m, window))
                        .unwrap_or_default();
                    if now != drawn || this.decision.bounds().size.width != wide {
                        cx.notify();
                    }
                    if shows {
                        let part = this.card_foot_part.take();
                        if !now.pinned && !this.move_shows(part) {
                            this.card_foot_in_view(part, cx);
                        }
                    }
                });
            }
        });
    }

    /// Whether `part`, the picked move of a parked bead or why the yard refused
    /// it, is whole in view already: the card stays where it is then.
    fn move_shows(&self, part: Option<gpui::Bounds<gpui::Pixels>>) -> bool {
        let open = self.model.as_ref().and_then(|m| m.selected());
        let pane = self.decision.bounds();
        matches!(open, Some(Selected::Waiting(_) | Selected::Bead(_)))
            && part.is_some_and(|part| part.top() >= pane.top() && part.bottom() <= pane.bottom())
    }

    /// The same for a bead's page, which ends with its moves and pins nothing.
    pub(crate) fn recheck_page(&self, window: &Window, cx: &mut Context<Self>) {
        if !self.card_foot_shows.take() {
            return;
        }
        let view = cx.entity().downgrade();
        window.on_next_frame(move |_, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    let part = this.card_foot_part.take();
                    if let Some(at) = part.filter(|_| !this.move_shows(part)) {
                        this.scroll_to_foot(Some(at.bottom()), part, cx);
                    }
                });
            }
        });
    }

    /// After the frame, keeps the line that is typed in view, on the open card
    /// and on one that stands in place: as the words grow or the caret moves in
    /// them, and where what is pinned at the foot, a refusal, or the size of the
    /// text or the window pushed it out. Once the person scrolled away from it,
    /// it stays out until they type on.
    pub(crate) fn recheck_words(&self, window: &Window, cx: &mut Context<Self>) {
        let (view, frame) = (cx.entity().downgrade(), self.frame);
        window.on_next_frame(move |window, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    // Drawn again since: that one says, over where all stands
                    // now, and nothing is moved twice by the same way.
                    if this.frame != frame {
                        return;
                    }
                    this.keep_caret(window, cx);
                    this.keep_card(cx);
                });
            }
        });
    }

    fn keep_caret(&mut self, window: &Window, cx: &mut Context<Self>) {
        let drawn = self.words_scrolled.take();
        let Some(words) = self.words_typed_in(window, cx) else {
            self.caret_stood.set(None);
            self.caret_due.set(false);
            return;
        };
        // The open card's was scrolled since that frame, or its foot is drawn in
        // the next one: that says.
        let pinned = (self.model.as_ref()).is_some_and(|m| self.decide_pinned(m));
        let moved = drawn != Some(self.decision.offset().y);
        if words.open && (moved || (pinned && self.decide_foot_top.get().is_none())) {
            return;
        }
        let state = words.field.read(cx);
        let Some((caret, high)) = state.cursor_layout() else {
            return;
        };
        let field = state.input_bounds();
        // Its line, or the end of the field that it is past: Select All and a
        // paste leave the field where it was scrolled.
        let inner = state.scroll_offset().y;
        let top = (caret.top() + inner)
            .min(field.bottom() - high)
            .max(field.top());
        let line = gpui::Bounds::new(gpui::point(caret.left(), top), gpui::size(px(1.), high));
        // With the frame around it where that is the first or last.
        let line = line.extend(gpui::Edges {
            top: px(CARET_ROOM),
            bottom: px(CARET_ROOM),
            ..Default::default()
        });
        let stood = Caret {
            of: words.of,
            text: select::key(state.value().as_ref()),
            at: state.cursor(),
            inner: (inner, field.size, high),
            scrolled: match &words.scroll {
                Some(scroll) => (0, scroll.offset().y),
                None => {
                    let top = self.mail.logical_scroll_top();
                    (top.item_ix, top.offset_in_item)
                }
            },
            seen: line.top() >= words.view.0 && line.bottom() <= words.view.1,
        };
        let before = self.caret_stood.replace(Some(stood));
        let keys = window.last_input_was_keyboard();
        let follows = self.caret_due.take()
            || before
                .filter(|before| before.of == stood.of)
                .is_some_and(|before| before.leads_to(&stood, keys));
        if stood.seen || !follows {
            return;
        }
        let by = match line.top() < words.view.0 {
            true => words.view.0 - line.top(),
            false => words.view.1 - line.bottom(),
        };
        let below = by < px(0.);
        match (&words.scroll, self.dealt_row.get()) {
            // What the card has under the field comes along.
            (Some(_), row) if below && words.open => {
                match (self.model.as_ref()).and_then(|m| m.selected()) {
                    Some(Selected::Decided(_, _)) => {
                        let foot = row.map_or(line.bottom(), |row| row.bottom());
                        self.scroll_to_foot(Some(foot), Some(line), cx);
                    }
                    _ if self.mode() == model::Mode::Decisions => {
                        self.card_foot_in_view(Some(line), cx)
                    }
                    _ => self.scroll_to_foot(Some(line.bottom()), Some(line), cx),
                }
            }
            (Some(scroll), _) => {
                let mut to = scroll.offset();
                to.y += by;
                scroll.set_offset(to);
            }
            (None, _) => self.mail.scroll_by(-by),
        }
        cx.notify();
    }

    /// The field that words are typed in on a card, where one has the keys, and
    /// what it scrolls in.
    fn words_typed_in(&self, window: &Window, cx: &gpui::App) -> Option<Words> {
        let pane = self.decision.bounds();
        let decide = self.mode() == model::Mode::Decisions;
        if self.line.focus_handle(cx).is_focused(window) {
            // Elsewhere it is a conversation's.
            let open = self.answering()?;
            let floor = match decide {
                true => px(self.command_floor()),
                false => pane.bottom(),
            };
            return Some(Words {
                of: select::key(open),
                field: self.line.clone(),
                scroll: Some(self.decision.clone()),
                view: (pane.top(), floor),
                open: true,
            });
        }
        let (of, field) = self.inline_cards.iter().find_map(|(of, card)| {
            let field = card.words.as_ref()?;
            (field.focus_handle(cx).is_focused(window)).then_some((of, field))
        })?;
        let scroll = self.inline_scroll();
        let view = match &scroll {
            Some(scroll) => scroll.bounds(),
            None => self.mail.viewport_bounds(),
        };
        Some(Words {
            of: select::key(of),
            field: field.clone(),
            scroll,
            view: (view.top(), view.bottom()),
            open: false,
        })
    }

    /// The same for a card under Put Aside or Answered, which pins nothing:
    /// what was asked to be shown of it is where the frame laid it out.
    pub(crate) fn recheck_dealt(&self, window: &Window, cx: &mut Context<Self>) {
        let view = cx.entity().downgrade();
        window.on_next_frame(move |_, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    if this.dealt_shows.take()
                        && let Some(row) = this.dealt_row.get()
                    {
                        let mut offset = this.decision.offset();
                        offset.y += super::asks::reveal_by(this.decision.bounds(), row);
                        this.decision.set_offset(offset);
                        cx.notify();
                    }
                });
            }
        });
    }

    /// `block`, a part of what a card under Put Aside or Answered is answered
    /// by (its field, its number's, its buttons), measured as it is laid out:
    /// together they are what the keys and a refusal bring into view.
    pub(crate) fn dealt_measured(&self, block: impl IntoElement) -> Div {
        let row = self.dealt_row.clone();
        div().relative().child(block).child(
            gpui::canvas(
                move |bounds, _, _| {
                    let whole = row.get().map_or(bounds, |before| before.union(&bounds));
                    row.set(Some(whole));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }

    /// Decide's head: the yard first where no list stands to name it, the
    /// title, and how many rows a list of it holds.
    pub(crate) fn decide_pane_head(
        &self,
        title: &str,
        count: Option<usize>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> PaneHead {
        let mut head = pane_head("decide", title.to_string(), palette);
        if let Some(yard) = self.yard_lead(palette, cx) {
            head = head.lead(yard);
        }
        match count {
            Some(count) => head.quiet(count.to_string()),
            None => head,
        }
    }

    /// The pinned foot: the next card's line (none on the last card), a
    /// question's first options while none of its own is in view, and the
    /// open card's answer row, across the pane's foot on the pane's own
    /// ground, with a line over it.
    fn pinned_foot(
        &self,
        model: &Model,
        cards: &[DecideCard],
        at: usize,
        standing: Foot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let answers = self.band_answers(model, &cards[at], "pinned ", palette, cx)?;
        let options = (standing.options)
            .then(|| self.pinned_options(model, &cards[at], palette, cx))
            .flatten();
        let next = (standing.next)
            .then(|| cards.get(at + 1))
            .flatten()
            .map(|next| {
                div()
                    .id("decide next")
                    .debug_selector(|| "decide next".to_string())
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .mx(px(-8.))
                    .px_2()
                    .py_1()
                    .rounded(px(RADIUS_CONTROL))
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .hover(|style| style.bg(palette.hover))
                    .active(|style| style.bg(palette.open))
                    .on_click(cx.listener(|this, _, _, cx| this.step_decide(1, cx)))
                    .child(div().flex_none().child("Next"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(palette.text)
                            .child(next.head.clone()),
                    )
                    .child(div().flex_none().child(format!(
                        "{} \u{b7} {}",
                        next.kind.word(),
                        next.depot
                    )))
            });
        let bare = options.is_none();
        let pinned = div()
            .debug_selector(|| "decide pinned".to_string())
            .occlude()
            .w_full()
            .px(px(PANE_SIDE))
            .py_3()
            .bg(palette.ground)
            .border_t_1()
            .border_color(palette.line)
            .child(measure(
                READING_WIDTH,
                true,
                div()
                    .debug_selector(|| "decide pinned column".to_string())
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(next)
                    .children(options)
                    .child(answers),
            ));
        let (top, high) = (self.decide_foot_top.clone(), self.decide_foot_high.clone());
        let of = self.open_foot(model).filter(|_| bare);
        let pinned = pinned.child(
            gpui::canvas(
                move |bounds, _, _| {
                    top.set(Some(f32::from(bounds.top())));
                    high.set(of.map(|of| (of, f32::from(bounds.size.height))));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            // With the line over it, which `inset_0` leaves out.
            .top(px(-1.)),
        );
        // The toast stands clear of the whole foot, its edge with it.
        Some(
            self.clear_of_toast(div())
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .child(pinned),
        )
    }

    /// A question's first options in the pinned foot, a line each: the plate
    /// and the label, the picked one on the open ground. Show All goes to
    /// the card's own, with what each leads to.
    fn pinned_options(
        &self,
        model: &Model,
        card: &DecideCard,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let ask = card.ask?;
        let detail = model.decision_detail(&card.bead, &chrono::Utc::now())?;
        let found = detail.asks.iter().find(|a| a.ask == ask)?;
        let answered = match found.chosen {
            0 => found.recommend,
            chosen => chosen,
        };
        let all = found.options.len();
        let rows = found.options.iter().take(PINNED_OPTIONS).map(|option| {
            let n = option.number;
            let chosen = match found.several {
                true => found.ticked.contains(&n),
                false => n == answered,
            };
            let id = format!("pinned pick {} {ask} {n}", card.bead);
            let bead = card.bead.clone();
            div()
                .id(SharedString::from(id.clone()))
                .debug_selector(move || id)
                .h(px(ROW_ONE))
                .mx(px(-8.))
                .px_2()
                .flex()
                .items_center()
                .gap_3()
                .rounded(px(RADIUS_CONTROL))
                .when(chosen, |el| el.bg(palette.open))
                .hover(|style| style.bg(palette.under_pointer(chosen)))
                .active(|style| style.bg(palette.open))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.pick_for(bead.clone(), ask, n, cx)),
                )
                .child(super::asks::number_plate(n, chosen, palette))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(rems(TYPE_LABEL))
                        .child(option.label.clone()),
                )
        });
        let more = (all > PINNED_OPTIONS).then(|| {
            div().flex().child(
                card_plain("decide show all", format!("Show All {all}"))
                    .on_click(cx.listener(|this, _, _, cx| this.show_options(cx))),
            )
        });
        Some(div().flex().flex_col().children(rows).children(more))
    }

    /// Scrolls the open card to its options.
    pub(crate) fn show_options(&mut self, cx: &mut Context<Self>) {
        let Some(top) = self.decide_options_top.get() else {
            return;
        };
        let pane = f32::from(self.decision.bounds().top());
        let mut at = self.decision.offset();
        at.y = (at.y - px(top - pane - PANE_SIDE)).max(-self.decision.max_offset().y);
        self.decision.set_offset(at);
        cx.notify();
    }

    /// Opens the card `by` after the open one, as ↑↓ and the next card's
    /// line do: its band's top meets the pane's top. With none open, ↓ opens
    /// the column's first.
    pub(crate) fn step_decide(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(card) = self.model.as_ref().and_then(|m| m.stepped_card(by)) {
            self.open_decide(card, cx);
            self.row_to.set(true);
        }
    }

    /// Opens a card's band: its bead's row, then its ask, each through the
    /// window's own switch, so that what is typed stays with the row or the
    /// ask it was typed for.
    pub(crate) fn open_decide(&mut self, card: DecideCard, cx: &mut Context<Self>) {
        self.screen_open = None;
        self.providers_menu = None;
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
        self.card_opened();
    }

    /// Whether ↑↓ step Decide's cards: its pane shows the waiting cards, or
    /// that nothing waits.
    pub(crate) fn decide_steps(&self) -> bool {
        !self.row_covered()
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
    ) -> gpui::Stateful<Div>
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
                        .child(row_meta(
                            card,
                            &match card.ends {
                                Some(ends) => model::run_left(ends, now.to_utc()),
                                None => model::waits(&card.since, now),
                            },
                        )),
                ),
        )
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
    ) -> gpui::Stateful<Div>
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
    }

    /// A row of "Ran Out": the command's card, how long ago its hour ended at
    /// the row's end, and under them the bead. No lamp: it waits on nobody.
    fn ran_out_row<Tz: chrono::TimeZone>(
        &self,
        card: &DecideCard,
        chosen: bool,
        now: &chrono::DateTime<Tz>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div>
    where
        Tz::Offset: std::fmt::Display,
    {
        let open = card.clone();
        let ago = (card.ends).map_or(String::new(), |ends| model::waits(&ends.to_rfc3339(), now));
        let row = quiet_row(
            format!("decide row {}", card_key(card)),
            card.head.clone(),
            match ago.as_str() {
                "" | "now" => ago,
                _ => format!("{ago} ago"),
            },
            format!("{} · nothing ran", card.bead),
            chosen,
            palette,
        );
        self.card_menu_row(row, card, chosen, palette, cx)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.decide_section = DecideSection::Waiting;
                this.open_decide(open.clone(), cx);
            }))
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
    ) -> gpui::Stateful<Div>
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
            this.screen_open = None;
            let open = open.clone();
            this.change(cx, |m| m.select(open));
            this.card_opened();
        }))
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
                    && !card.ran_out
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
        if let Some(key) = self.open_card_menu_key() {
            self.providers_menu = Some(key);
            self.menu_point = None;
            self.menu_select_first = true;
            cx.notify();
        }
    }

    /// The key the open card's menu is kept open by, where Decide shows the
    /// waiting cards and one is open.
    pub(crate) fn open_card_menu_key(&self) -> Option<String> {
        if !self.decide_steps() {
            return None;
        }
        let model = self.model.as_ref()?;
        let cards = model.decide_cards();
        model.open_card(&cards).map(|at| menu_key(&cards[at]))
    }

    /// A press on the open card's ⋯: its menu opens, or shuts.
    pub(crate) fn toggle_card_menu(&mut self, cx: &mut Context<Self>) {
        let key = self.open_card_menu_key();
        let open = key.as_deref().is_some_and(|key| self.menu_at_dots(key));
        self.menu_point = None;
        self.providers_menu = key.filter(|_| !open);
        cx.notify();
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

    /// The open card whole, flat on the pane in a column to read, its answer
    /// row at its foot, under a quiet line on a parked bead (an ask's card
    /// draws its own). `noting` draws a parked bead's note line.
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
        let mut band = div()
            .debug_selector({
                let key = key.clone();
                move || format!("decide open {key}")
            })
            .w_full()
            .flex()
            .flex_col()
            .gap_3();
        // A parked bead's quiet line, as an ask's card has its own: what it
        // is and how long it waits, with the card's menu at its end.
        if card.ask.is_none() {
            let waits = head_right(&model::waits(&card.since, &now));
            let line = match waits.is_empty() {
                true => head_left(card),
                false => format!("{} \u{b7} {waits}", head_left(card)),
            };
            band = band.child(
                div()
                    .debug_selector(move || format!("decide open head {key}"))
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(div().flex_1().min_w_0().child(line))
                    .child(self.card_menu(cx)),
            );
        }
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
        measure(READING_WIDTH, true, band).into_any_element()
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
            .pt_3()
            .flex()
            .flex_col()
            .gap_2();
        let (lead, more) = body_lead(&detail.body);
        let shown = match whole {
            true => detail.body.clone(),
            false => lead,
        };
        // Whether one of the crew is on it, first: what a person opens the
        // card to ask of the bead before reading it. Not where the feed says
        // it a few lines down.
        let crew = (model.crew_note(&card.bead))
            .filter(|note| crew_note_leads(&shown, &detail.notes, note));
        if let Some(note) = crew {
            out = out.child(crew_note_line(&card.bead, &note, palette));
        }
        // About: what the work is.
        if !detail.body.is_empty() || extra {
            let mut about = div()
                .debug_selector(|| "decide about".to_string())
                .flex()
                .flex_col()
                .child(section_label(
                    "about",
                    &about_title(&detail.bead, &detail.title),
                    palette,
                ));
            if !shown.is_empty() {
                about = about.child(
                    div()
                        .debug_selector(|| "decide about body".to_string())
                        .text_size(rems(TYPE_READ))
                        .line_height(rems(TYPE_READ * super::asks::LINE_READ))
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
                about = about.child(div().pt_1().flex().child(
                    whole_act("decide about all".to_string(), whole).on_click(
                        cx.listener(move |this, _, _, cx| this.expand_for(bead.clone(), ask, cx)),
                    ),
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
                .child(section_label(
                    "activity",
                    &format!("Activity · {n}"),
                    palette,
                ))
                .child(self.activity_feed(&detail, shown, palette, cx));
            if n > ACTIVITY_SHOWN {
                let label = match all {
                    true => "Show Less".to_string(),
                    false => format!("Show All {n}"),
                };
                activity = activity.child(div().pt_1().flex().child(
                    card_plain("decide activity all", label).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.decide_activity_all =
                                match this.decide_activity_all.as_deref() == Some(key.as_str()) {
                                    true => None,
                                    false => Some(key.clone()),
                                };
                            cx.notify();
                        },
                    )),
                ));
            }
            out = out.child(activity);
        }
        Some(measure(READING_WIDTH, true, out))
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
            true => self.note_frame(format!("waiting note {bead}"), palette, cx),
            false => self.add_note(cx),
        })
        .children(
            self.refused
                .get(&(bead.clone(), 0))
                .map(|why| fault_line(&format!("waiting refused {bead}"), begun(why), palette))
                .map(|why| self.foot_part(div().child(why))),
        )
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
                    true => note_words(&how.label).to_string(),
                    false => said_once(&how.label, &how.does),
                },
                how.chosen,
                palette,
                click,
            );
            let button = match hints {
                true => tipped(button, &id, tip_words(how.label.clone())),
                false => tipped(
                    button,
                    &id,
                    tip_of(how.label.clone(), Some(how.number.to_string())),
                ),
            };
            // The picked one is what comes into view, but for why it was refused.
            let measured = how.chosen
                && prefix.is_empty()
                && self.card_foot_shows.get()
                && !self.refused.contains_key(&(detail.bead.clone(), 0));
            row = match measured {
                true => row.child(self.foot_part(div().child(button))),
                false => row.child(button),
            };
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
        // Why the yard did not take the last answer stands in the card over
        // its own row, below the fold with it: their copy says it too, over
        // the row that was pressed.
        let refused = self.pinned_refusal(&card.bead, card.ask.unwrap_or(0), palette);
        match card.ask {
            Some(ask) => {
                let detail: DecisionDetail = model.decision_detail(&card.bead, &now)?;
                let found = detail.asks.iter().find(|a| a.ask == ask)?.clone();
                let row = self.card_answers(&detail, &found, prefix, palette, cx);
                // What a run card says under its own moves is below the fold
                // with them: where its approval stands with the yard, and
                // what the card promises of Enter.
                let run = found.run.is_some();
                let held = run && self.reconnecting();
                let sending = run
                    .then(|| self.sending_words_in(prefix, &card.bead, ask, palette))
                    .flatten();
                let promise = self.run_promise(&card.bead, &found, "promise pinned", palette);
                // So is the number a weighty card takes back.
                let gate = self.card_gate(&card.bead, &found);
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(refused)
                        .children(gate.map(|verb| {
                            self.typeback_lines(&card.bead, ask, verb, true, palette, cx)
                        }))
                        .child(row)
                        .when(held, |el| el.child(send_held(palette)))
                        .children(sending)
                        .children(promise),
                )
            }
            None => {
                let detail = model.waiting_detail(&card.bead, &now)?;
                (!detail.moves.is_empty() && !detail.folded && detail.flow_error.is_empty()).then(
                    || {
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(refused)
                            .child(self.moves_row(&detail, prefix, palette, cx))
                    },
                )
            }
        }
    }

    /// Why the yard did not take the open card's last answer, in the pinned
    /// foot: whole, but no higher than a few lines, past which it scrolls,
    /// since the foot stands over the card it is about.
    fn pinned_refusal(
        &self,
        bead: &str,
        ask: u64,
        palette: Palette,
    ) -> Option<gpui::Stateful<Div>> {
        let why = self.refused.get(&(bead.to_string(), ask))?;
        let id = format!("pinned refused {bead} {ask}");
        let words = format!("pinned refused words {bead} {ask}");
        Some(
            div()
                .id(SharedString::from(id.clone()))
                .debug_selector(move || id)
                .max_h(rems(REFUSED_HIGH))
                .overflow_y_scroll()
                .child(fault_line(&words, begun(why), palette)),
        )
    }

    /// The pane of Put aside or Answered: a row for each, its question, its
    /// bead and what became of it; a press opens its card among the
    /// decided, read-only as the history's row is, or answerable early where
    /// it is put aside and the bead's read, made afresh, still has it so
    /// ([`Model::aside_open`]).
    fn talk_decided_bands(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        let now = chrono::Local::now();
        let (title, asks): (&str, Vec<&DecidedAsk>) = match self.decide_section {
            DecideSection::Aside => ("Put Aside", model.put_aside()),
            _ => ("Answered Today", model.answered_today(&now)),
        };
        let head =
            self.decide_pane_head(title, (!asks.is_empty()).then_some(asks.len()), palette, cx);
        let pane = div()
            .debug_selector(|| "decide pane".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(head);
        if asks.is_empty() {
            let (title, sentence) = match self.decide_section {
                DecideSection::Aside => (
                    "Nothing Put Aside",
                    "A question you put aside waits here until it comes back.",
                ),
                _ => (
                    "Nothing Answered Today",
                    "What you answer today stands here.",
                ),
            };
            return pane.child(div().flex_1().min_h_0().child(empty_state(
                "decide done empty",
                semaphore_glyph_at(32., palette.faint).into_any_element(),
                title,
                sentence,
                None,
                palette,
            )));
        }
        let rows: Vec<_> = (asks.iter().enumerate())
            .map(|(at, ask)| {
                let open = Selected::Decided(ask.bead.clone(), ask.ask);
                let outcome = model::outcome_of(ask).word().to_string();
                group_row(
                    format!("decide done {} {}", ask.bead, ask.ask),
                    at == 0,
                    palette,
                )
                .role(gpui::Role::Button)
                .aria_label(super::asks::decided_name(
                    &model::row_head(&ask.question),
                    &outcome,
                ))
                .hover(|style| style.bg(palette.hover))
                .active(|style| style.bg(palette.open))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let open = open.clone();
                    this.change(cx, |m| {
                        if !m.decided_expanded() {
                            let _ = m.toggle_decided();
                        }
                        m.select(open)
                    });
                    // The card takes this list's place under the pointer, so
                    // it stays held: the second press of a double click may
                    // be on its Answer.
                    this.row_to.set(true);
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .truncate()
                                .text_size(rems(TYPE_LABEL))
                                .child(model::row_head(&ask.question)),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(super::ask::ask_line(&ask.bead, ask.ask)),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(outcome),
                )
            })
            .collect();
        let bands = div()
            .id("decided bands")
            .debug_selector(|| "decide bands".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .px(px(PANE_SIDE))
            .py(px(GROUP_GAP))
            .child(measure(
                READING_WIDTH,
                true,
                group("decide done list", palette).children(rows),
            ));
        pane.child(scrolls(bands, &self.decision))
    }
}

/// What the pane's foot holds while the open card's own foot is below the
/// fold: nothing where the card shows whole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Foot {
    /// The way to the question's options in the answer row, while none of
    /// the card's own shows and the foot has no room to repeat them.
    pub link: bool,
    pub pinned: bool,
    /// The next card's line, where the pane is high enough for it.
    pub next: bool,
    /// The question's first options, while none of the card's own shows.
    pub options: bool,
    /// The way to the command in Approve's place, while its end has not been
    /// in view.
    pub unread: bool,
}

/// The field of a card that words are typed in ([`Footplate::keep_caret`]).
struct Words {
    /// Its card.
    of: u64,
    field: gpui::Entity<gpui_kit::component::input::TextareaState>,
    /// What it scrolls in: none is a conversation's list.
    scroll: Option<gpui::ScrollHandle>,
    /// Between which heights of the window it is seen.
    view: (gpui::Pixels, gpui::Pixels),
    /// Whether that is the open card's, in the pane.
    open: bool,
}

/// Where the caret of such a field stood in a frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Caret {
    of: u64,
    /// The text, as one number.
    text: u64,
    /// The caret's place in it.
    at: usize,
    /// How far the field itself was scrolled, with its size and a line's.
    inner: (gpui::Pixels, gpui::Size<gpui::Pixels>, gpui::Pixels),
    /// How far what it scrolls in was scrolled.
    scrolled: (usize, gpui::Pixels),
    /// Whether its line was in view.
    seen: bool,
}

impl Caret {
    /// Whether the line is to be brought into view where it stands `now`: it was
    /// typed on, or the `keys` moved the caret, or something pushed it out. Not
    /// where the pointer put it: the pane would move under the button that is
    /// down, and select what it moved over. Nor where the person scrolled, the
    /// pane or the field alone.
    fn leads_to(&self, now: &Caret, keys: bool) -> bool {
        if self.text != now.text {
            return true;
        }
        if self.at != now.at {
            return keys;
        }
        let wheeled = self.inner.0 != now.inner.0
            && (self.inner.1, self.inner.2) == (now.inner.1, now.inner.2);
        self.seen && self.scrolled == now.scrolled && !wheeled
    }
}

/// What stays in view over and under the line that is typed: the field's own
/// frame.
const CARET_ROOM: f32 = 10.;

/// The height a card's pinned foot is taken for before it was drawn: its
/// moves on two lines, the next card's line and what it promises of Enter.
const FOOT_HIGH: f32 = 160.;

/// The least of the pane that a card's pinned foot leaves to the card, in
/// rems: four lines of it.
const CARD_LEAST: f32 = 6.;

/// The most the pinned foot gives a refusal, in rems: four lines of it.
const REFUSED_HIGH: f32 = 4. * TYPE_BODY * select::LEADING;

/// The least height of a pane whose pinned foot names the next card.
const NEXT_LEAST: f32 = 420.;

/// The height of the pinned foot without its options, in pixels at `rem`:
/// its padding, the answer row on two lines in a narrow pane, the next
/// card's line, and the field of a number typed back.
fn foot_rest(rem: f32, wide: f32, next: bool, gated: bool) -> f32 {
    let scale = rem / 16.;
    let row = match wide < 600. * scale {
        true => 64.,
        false => 28.,
    };
    let next = if next { 32. } else { 0. };
    let gate = if gated { 64. } else { 0. };
    24. + (row + next + gate) * scale
}

/// The head of what a card is about: its bead, and the bead's title.
pub(crate) fn about_title(bead: &str, title: &str) -> String {
    match title.is_empty() {
        true => format!("About {bead}"),
        false => format!("About {bead} · {title}"),
    }
}

/// What shows the bead whole under a card, or folds it again, with its key
/// under the pointer.
pub(crate) fn whole_act(id: String, whole: bool) -> Button {
    let title = commands::command(Id::CardExpand).title;
    let label = match whole {
        true => "Show Less",
        false => title,
    };
    let key = Some(super::keys::spell("e", MAC));
    tipped(card_plain(id.clone(), label), &id, tip_of(label, key))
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
        // A stage whose name only begins the label's is said.
        assert_eq!(said_once("Move to building", "to build"), "to build");
        assert_eq!(said_once("Move to build-2", "to build"), "to build");
        assert_eq!(said_once("Drop: closes it", "closes it"), "");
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
            ends: None,
            ran_out: false,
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
                let keys = bar_keys(kind, options, ask, false, mac).into_iter();
                keys.map(|key| format!("{} {}", key.keys, key.what))
                    .collect()
            };
            let ask = bar(CardKind::Question, 4, true);
            assert_eq!(ask[0], "1\u{2013}4 pick");
            assert_eq!(ask[1], format!("{enter} answer"));
            assert!(ask.contains(&"PgUp · PgDn scroll".to_string()));
            assert!(ask.contains(&"X put aside".to_string()));
            assert_eq!(ask.last(), Some(&format!("{last} change the last answer")));
            let run = bar(CardKind::Run, 0, true);
            assert_eq!(run[0], format!("{approve} approve"));
            assert!(run.contains(&"X put aside".to_string()));
            // One that ran out is asked for again by the same key, and is
            // not put aside.
            let over = bar_keys(CardKind::Run, 0, true, true, mac);
            assert_eq!(
                (over[0].keys.as_str(), over[0].what.as_str()),
                (approve, "ask again")
            );
            assert!(over.iter().all(|key| key.what != "put aside"));
            let triage = bar(CardKind::Triage, 2, false);
            assert_eq!(triage[0], "1 2 answer");
            assert_eq!(bar(CardKind::Move, 1, false)[0], "1 answer");
            assert!(!triage.contains(&"X put aside".to_string()));
            assert_eq!(bar(CardKind::Question, 12, true)[0], "1\u{2013}9 pick");
        }
        // The answer row's button says what the bar and the column say.
        assert_eq!(super::super::asks::PUT_ASIDE, "Put Aside");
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
