//! The decisions' views: the decisions list with its decided history,
//! each open ask's card with its secret and run blocks, and what
//! the cards do: answer, approve, give, decline, put aside.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, BoxShadow, ClipboardItem, Context, Div, Entity, ExternalPaths, Focusable,
    FontWeight, HighlightStyle, MouseButton, ObjectFit, SharedString, StyledText, Window, div, img,
    prelude::*, px, relative, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Icon, Sizable as _,
    checkbox::Checkbox,
    input::{
        Copy as InputCopy, Cut as InputCut, Enter, InputEvent, InputState, RopeExt as _,
        TextareaState,
    },
    kbd::Kbd,
};

use super::Expanded;
use super::Footplate;
use super::agents::{dots_control, kit_hang, menu_frame};
use super::ask::{
    ANSWER_WORDS, APPROVE_ELSEWHERE, ASK_AGAIN_WORDS, ASK_TEXT_CUT, Approval, CHANGE_WORDS,
    CODE_COPY, CODE_HEAD, CODE_READING, DEFAULT_MARK, FOLLOWS_HEAD, INLINE_FOLD_OPTIONS,
    OutsideKind, PICK_SEVERAL, RAN_OUT_LINE, RECOMMENDED, RUN_PROPOSED, RunText, SEND_WORDS,
    TEAMMATE_CORRECTION, Teammate, WRITE_ANSWER, answer_act, answer_label, approval,
    approval_words, approve_act, ask_again_act, ask_file_name, ask_line, asked_line, card_act,
    card_plain, decided_keys, decline_tip, description_line, enter_label, fenced, fold_head,
    fold_label, follow_head, from_words, give_label, give_unlock_label, inline_fold_label,
    is_device_pair_run, lever_plate, needs_words, options_label, pair_door, pins_aside, read_label,
    recommended_line, run_keys, run_promises, run_runs, run_texts, secret_goes, secret_keys,
    secret_promises, several_label, show_button, teammate_email, teammate_kind, teammate_of,
    teammate_role, teammate_user, texts_label, typeback_line, typeback_mismatch, words_send,
    words_wanted,
};
use super::bead::{Thread, composer_words};
use super::chrome::fault_line;
use super::commands::{self, Id};
use super::decide::{about_title, column_press, segment_lines, whole_act};
use super::expanded_text_key;
use super::keys::{self, APPROVE_FIELD_CONTEXT, MAC, spell};
use super::metrics::{
    ASK_PIC_H, ASK_QUESTION_MIN, ASK_TEXT_H, ASK_TILE_MIN, GROUP_GAP, HEAD_INSET, LAMP_LINE_OFFSET,
    LINE_MARK, LIST, LIST_INSET, PANE_SIDE, RADIUS_CARD, RADIUS_CONTROL, READING_WIDTH, ROW_LAMP,
    ROW_LAMP_GAP, ROW_MARK, ROW_SIDE, THREAD_PIC_H, THREAD_PIC_W,
};
use super::rail::{AskText, Picture, UnsentNote, post_note};
use super::seen::{Part, Weighed};
use super::state::ApprovalPairing;
use super::ui::{
    button_bezel, button_symbol, empty_state, focus_ring, fold_chevron, group, group_row, in_row,
    input as kit_input, keys_row, measure, outcome_color, outcome_glyph, promise_row, scrolls,
    section_label, segmented, semaphore_glyph_at, send_held, set_input_masked,
    set_input_placeholder, set_input_value, set_textarea_placeholder, set_textarea_value,
    textarea as kit_textarea, tip_of, tip_words, tipped, tipped_row, yard_mark,
};
use super::words::{begun, decided_words, left_words};
use super::{AskAbout, Decline, Expand, FocusFilter, FocusWords};
use crate::api::{self, BlobRef};
use crate::draft::{self, Attachment};
use crate::model::{
    self, AnswerAction, AskFileKind, DecidedEntry, DecidedFold, DecidedRow, DecisionAsk,
    DecisionDetail, Effect, Mode, Model, NoticeAct, OptionLayout, Outcome, Selected, Sending,
    Taken, Width, Write,
};
use crate::select::{self};
use crate::theme::{
    LINE_QUESTION, Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_QUESTION, TYPE_READ,
    TYPE_TITLE,
};
use crate::unlock;

/// An answered ask to open once the history holds it: in which yard's
/// following, when, and where the person stood as they asked for it.
pub(crate) struct AnswerWanted {
    session: u64,
    stamp: u64,
    bead: String,
    ask: u64,
    from: (Mode, bool),
}

/// The width of the activity feed's day column, in pixels: room for
/// "Yesterday" at the meta size.
const FEED_DAY: f32 = 76.;

/// How far a page scrolls for `card` to stand in its `view`: whole where it
/// fits, else from its top. A card that is in view moves nothing.
pub(super) fn reveal_by(
    view: gpui::Bounds<gpui::Pixels>,
    card: gpui::Bounds<gpui::Pixels>,
) -> gpui::Pixels {
    if card.top() < view.top() || card.size.height > view.size.height {
        view.top() - card.top()
    } else if card.bottom() > view.bottom() {
        view.bottom() - card.bottom()
    } else {
        px(0.)
    }
}

/// The order the activity feed stands `notes` in, as their indices: newest
/// first by when each was written, a note whose time does not read last,
/// and notes of one time in the order they came.
pub(crate) fn feed_order(notes: &[model::CardNote]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..notes.len()).collect();
    let at = |ix: usize| chrono::DateTime::parse_from_rfc3339(&notes[ix].at).ok();
    order.sort_by_key(|ix| std::cmp::Reverse(at(*ix)));
    order
}

/// The least pane, in pixels, whose activity feed has its day column. In a
/// narrower one each note's head says its day before its time, and the words
/// have the column's room.
const FEED_DAY_LEAST: f32 = 480.;

/// Whether the activity feed of a pane `pane` wide has its day column; one not
/// measured yet has it.
pub(crate) fn feed_has_days(pane: f32) -> bool {
    pane == 0. || pane >= FEED_DAY_LEAST
}

/// Where an open ask's card stands: in Decide's pane or inline under a
/// conversation letter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardPlace {
    Decide,
    Inline,
}

/// Focus follows the ask, even when older mail arrives above it or the
/// same letter holds several cards. Neither field shares the mail draft.
pub(crate) struct InlineCard {
    pub(super) focus: gpui::FocusHandle,
    reveal: Rc<Cell<bool>>,
    /// Where what a run card's approval runs stood as it was last drawn.
    pub(super) command: Rc<Cell<Option<super::seen::Drawn>>>,
    number: Option<Entity<InputState>>,
    pub(super) words: Option<Entity<TextareaState>>,
    /// Whether its ask is being declined: the words for that are kept with the
    /// ask, and the card has no field for them.
    declining: bool,
}

impl InlineCard {
    /// Whether `focus` is the card's own or one of its fields', drawn or not.
    pub(super) fn holds(&self, focus: &gpui::FocusHandle, cx: &gpui::App) -> bool {
        let number = self.number.as_ref().map(|field| field.focus_handle(cx));
        let words = self.words.as_ref().map(|field| field.focus_handle(cx));
        self.focus == *focus || [number, words].iter().flatten().any(|f| f == focus)
    }

    /// Whether words are typed on it.
    pub(super) fn has_words(&self, cx: &gpui::App) -> bool {
        let words = self.words.as_ref();
        words.is_some_and(|field| !field.read(cx).value().trim().is_empty())
    }

    /// The number typed back on it.
    #[cfg(test)]
    pub(super) fn number_typed(&self, cx: &gpui::App) -> String {
        let number = self.number.as_ref();
        number.map_or(String::new(), |field| field.read(cx).value().to_string())
    }

    /// The words typed on it.
    #[cfg(test)]
    pub(super) fn typed(&self, cx: &gpui::App) -> String {
        let words = self.words.as_ref();
        words.map_or(String::new(), |field| field.read(cx).value().to_string())
    }
}

/// A prompt of the system's unlock that stands: the following `session` of the
/// yard it was asked for, and the ask, where it is one's.
pub(crate) struct Unlocking {
    id: u64,
    session: u64,
    yard: String,
    of: Option<(String, u64)>,
    pressed: Option<Pressed>,
    prompt: unlock::Prompt,
    /// What puts the card back where nothing is sent.
    cancel: Sent,
}

/// How an ask and its card stood as the prompt was asked for.
#[derive(Clone)]
struct Pressed {
    about: Weighed,
    /// What the card would have answered. None of a command or a secret.
    answer: Option<AnswerAction>,
    /// Whether the ask was among the open ones, and whether it was one of these
    /// or put aside, and not dealt with.
    open: bool,
    listed: bool,
    files: usize,
    /// How many times a card had been left ([`Footplate::secret_left`]).
    left: u64,
}

/// What a card says whose ask changed under the prompt of its unlock.
pub(super) const UNLOCK_CHANGED: &str =
    "Not sent: this changed while the unlock was asked for. Read it again first.";

/// What is said over the window as an ask waits no more that something was to be
/// sent for: its prompt goes, and so does the value typed for a secret. Which of
/// the two became of it is in the history, which the window need not have read.
pub(super) const ASK_GONE: &str = "Not sent: this was put aside or dealt with elsewhere meanwhile.";
pub(super) const VALUE_GONE: &str = "Not sent: this was put aside or dealt with elsewhere meanwhile. The value you typed is dropped.";

/// What a secret's card says where another value is typed under its prompt.
pub(super) const UNLOCK_TYPED: &str =
    "Not given yet: you typed another value while the unlock was asked for.";

/// What a secret's card says that wants another value than the one typed.
pub(super) const VALUE_CHANGED: &str = "This wants another value by now, and the one you typed is dropped. Read it again, then type the value anew.";

/// What is said where the field of a secret was gone between two letters of its
/// value, which would be given without the rest.
pub(super) const VALUE_BROKEN: &str =
    "Not sent: the question changed as you typed. The value you typed is dropped: type it anew.";

/// What a secret's card says whose prompt was cancelled while a sheet stood over
/// it: the value is put in no field that nobody sees.
pub(super) const VALUE_UNSEEN: &str =
    "Not given: the unlock was cancelled while this card was out of view. Type the value anew.";

/// Whether `why` is what a card says that waits for a write still: none stands
/// on one that was dealt with.
fn is_of_waiting(why: &str) -> bool {
    let warnings = [UNLOCK_CHANGED, UNLOCK_TYPED, VALUE_CHANGED, VALUE_UNSEEN];
    model::is_not_taken(why) || warnings.iter().any(|warning| why.starts_with(warning))
}

/// What is said as the prompt of a yard goes that is followed no more, or was
/// opened anew.
fn unlock_cut_off(yard: &str) -> String {
    format!(
        "Not sent: the connection to {yard} ended while the unlock was asked for. Answer again."
    )
}

/// What is done for the following session of a yard once a prompt was answered.
type Sent = Box<dyn FnOnce(&mut Footplate, u64, &mut Context<Footplate>)>;

impl Footplate {
    pub(super) fn inline_focused(&self, window: &Window, cx: &gpui::App) -> Option<&InlineCard> {
        self.inline_cards
            .values()
            .find(|card| card.focus.contains_focused(window, cx))
    }

    /// The card in the conversation that has the keys, by its bead and ask.
    pub(super) fn inline_focused_at(
        &self,
        window: &Window,
        cx: &gpui::App,
    ) -> Option<(String, u64)> {
        (self.inline_cards.iter())
            .find(|(_, card)| card.focus.contains_focused(window, cx))
            .map(|(at, _)| at.clone())
    }

    /// Whether the open row is the page of `bead`.
    fn on_page(&self, bead: &str) -> bool {
        (self.model.as_ref()).and_then(Model::bead_page) == Some(bead)
    }

    /// What has the keys once an inline card gives them up: the line of the
    /// conversation it stands in, or the window over a bead's page.
    pub(super) fn beside_inline(&self, cx: &gpui::App) -> gpui::FocusHandle {
        match self.model.as_ref().and_then(Model::thread) {
            Some(_) => self.line.focus_handle(cx),
            None => self.focus.clone(),
        }
    }

    pub(super) fn step_inline(&self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = &self.model else { return };
        let mut cards: Vec<(Option<usize>, &InlineCard)> = match model.bead_page() {
            // Its cards stand under Description alone, and one that is not
            // drawn takes no key.
            Some(_) if !self.inspector.page_has_cards() => return,
            Some(bead) => (model.bead_open_asks(bead).iter())
                .filter_map(|ask| self.inline_cards.get(&(bead.to_string(), ask.ask)))
                .map(|card| (None, card))
                .collect(),
            None => {
                let seen = self.mail_seen.borrow();
                let yard = self.on_yard_row().then(|| model.yard_rows());
                let rows = yard.as_ref().or(seen.as_ref().map(|seen| &*seen.rows));
                let Some(rows) = rows else { return };
                let mut cards: Vec<_> = (self.inline_cards.iter())
                    .filter_map(|(at, card)| Some((rows.card_position(at)?, card)))
                    .collect();
                cards.sort_by_key(|(position, _)| *position);
                // Only a conversation's list makes its rows as they come into
                // view.
                (cards.into_iter())
                    .map(|((row, _), card)| (yard.is_none().then_some(row), card))
                    .collect()
            }
        };
        if back {
            cards.reverse();
        }
        let now = (cards.iter()).position(|(_, card)| card.focus.contains_focused(window, cx));
        let next = now.and_then(|now| cards.get(now + 1)).or(cards.first());
        let Some((row, card)) = next else { return };
        // Bring the row in first, then reveal the individual card inside it at
        // prepaint.
        if let Some(row) = row {
            self.show_mail_row(*row);
        }
        card.reveal.set(true);
        window.focus(&card.focus, cx);
        cx.notify();
    }

    /// Whether the mail's row `row` is in view, as the list was last laid out.
    fn mail_row_shows(&self, row: usize) -> bool {
        let row = self
            .mail
            .bounds_for_item(super::bead::ROWS_BEFORE_MAIL + row);
        row.is_some_and(|row| row.intersects(&self.mail.viewport_bounds()))
    }

    /// Puts the mail's row `row` at the top of the view where it is not in it.
    fn show_mail_row(&self, row: usize) {
        if !self.mail_row_shows(row) {
            self.mail.scroll_to(gpui::ListOffset {
                item_ix: super::bead::ROWS_BEFORE_MAIL + row,
                offset_in_item: px(0.),
            });
        }
    }

    /// The row of the conversation's list in which the card stands that has the
    /// keys, or has them back once what stands over it is left.
    fn held_row(&self) -> Option<usize> {
        let at = self.inline_held.as_ref()?;
        let seen = self.mail_seen.borrow();
        Some(seen.as_ref()?.rows.card_position(at)?.0)
    }

    /// Whether the conversation stays where it is, whatever arrives, since such
    /// a card is in view: a field that is not drawn takes no letter. With the
    /// card out of view, as the person went on reading, it holds nothing.
    pub(crate) fn card_holds(&self) -> bool {
        self.mail_open() && self.held_row().is_some_and(|row| self.mail_row_shows(row))
    }

    /// Whether that card is above the view once the conversation stands at its
    /// newest, as it was last laid out.
    pub(crate) fn newest_hides_card(&self) -> bool {
        let row = self
            .held_row()
            .map(|row| super::bead::ROWS_BEFORE_MAIL + row);
        let last = self.mail.item_count().checked_sub(1);
        let [row, last] = [row, last].map(|at| self.mail.bounds_for_item(at?));
        let view = self.mail.viewport_bounds();
        row.zip(last).is_none_or(|(row, last)| {
            row.bottom() - (last.bottom() - view.bottom()).max(px(0.)) <= view.top()
        })
    }

    /// The view of the conversation was made anew, or has another size, under a
    /// card that held it: once that is laid out the card is brought into view
    /// again where it is not, with the line that is typed on it.
    pub(crate) fn keep_card(&mut self, cx: &mut Context<Self>) {
        if !self.card_due {
            return;
        }
        let Some(card) = (self.inline_held.as_ref()).and_then(|at| self.inline_cards.get(at))
        else {
            self.card_due = false;
            return;
        };
        // None while its mail is read again.
        let Some(row) = self.held_row() else { return };
        self.card_due = false;
        if !self.mail_row_shows(row) {
            card.reveal.set(true);
            self.show_mail_row(row);
        }
        self.caret_due.set(true);
        cx.notify();
    }

    /// Whether the cards that stand in place are the yard row's.
    fn on_yard_row(&self) -> bool {
        matches!(self.inline_thread, Some((_, Selected::Yard)))
    }

    /// What scrolls the cards that stand in place: a page's handle or the yard
    /// row's. None for a conversation, whose list brings what asks for it into
    /// view.
    pub(super) fn inline_scroll(&self) -> Option<gpui::ScrollHandle> {
        match self.inline_thread.as_ref()? {
            (_, Selected::Bead(_)) => Some(self.decision.clone()),
            (_, Selected::Yard) => Some(self.conversation.clone()),
            _ => None,
        }
    }

    pub(crate) fn sync_inline_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The cards are drawn with no window at hand.
        self.inline_keys = self.inline_focused_at(window, cx);
        // What stands over the conversation gives the keys back as it is left.
        let over = self.layer_over().is_some_and(|at| !at.beside_talk());
        if self.inline_keys.is_some() || !over {
            self.inline_held = self.inline_keys.clone();
        }
        // The conversation or the yard row that shows, or the bead whose page
        // does.
        let place = self
            .model
            .as_ref()
            .and_then(|m| m.thread().or_else(|| m.selected().cloned()))
            .filter(|row| {
                matches!(
                    row,
                    Selected::Conversation(_) | Selected::Yard | Selected::Bead(_)
                )
            })
            .map(|row| (self.session, row));
        if self.inline_thread != place {
            self.keep_inline_words(cx);
            self.inline_cards.clear();
            self.inline_thread = place;
        }
        let seen = self.mail_seen.borrow();
        let (Some(model), Some((_, place))) = (&self.model, &self.inline_thread) else {
            return;
        };
        let yard = (*place == Selected::Yard).then(|| model.yard_rows());
        let rows = match place {
            Selected::Bead(_) => None,
            Selected::Yard => yard.as_ref(),
            _ => match seen.as_ref() {
                Some(seen) => Some(&*seen.rows),
                None => return,
            },
        };
        let home = self.beside_inline(cx);
        let mut previous = std::mem::take(&mut self.inline_cards);
        for (a, words) in model.inline_cards(rows) {
            let at = (a.bead.clone(), a.ask);
            let mut card = previous.remove(&at).unwrap_or_else(|| InlineCard {
                focus: cx.focus_handle(),
                reveal: Rc::default(),
                command: Rc::default(),
                number: None,
                words: None,
                declining: false,
            });
            card.declining = model.declines(&at.0, at.1);
            if !a.weight.is_empty() && self.card_approval(&at.0, at.1) == Approval::TypeBack {
                card.number.get_or_insert_with(|| {
                    let field = cx.new(|cx| InputState::new(window, cx));
                    let (bead, ask) = at.clone();
                    let pick = a.run.is_none()
                        && model
                            .bead_ask(&at.0, at.1)
                            .is_some_and(|full| !full.options.is_empty());
                    cx.subscribe_in(&field, window, move |this, _, event: &InputEvent, _, cx| {
                        match event {
                            InputEvent::PressEnter {
                                secondary: true, ..
                            } => this.approve_inline(bead.clone(), ask, cx),
                            InputEvent::PressEnter {
                                secondary: false,
                                shift: false,
                            } if pick => this.answer_inline(bead.clone(), ask, cx),
                            InputEvent::Change => cx.notify(),
                            _ => {}
                        }
                    })
                    .detach();
                    field
                });
            } else {
                card.number = None;
            }
            // What was written to decline an ask is no words for a pick: it
            // waits for the decline, which Decide has.
            let words = words && !card.declining;
            if words {
                let field = card.words.get_or_insert_with(|| {
                    let field = cx.new(|cx| {
                        TextareaState::new(window, cx)
                            .auto_grow(1, 8)
                            .submit_on_enter(true)
                            .placeholder("Words with the pick")
                    });
                    let (bead, ask) = at.clone();
                    cx.subscribe_in(&field, window, move |this, _, event: &InputEvent, _, cx| {
                        match event {
                            InputEvent::PressEnter {
                                secondary: false,
                                shift: false,
                            } => this.answer_inline(bead.clone(), ask, cx),
                            InputEvent::Change => cx.notify(),
                            _ => {}
                        }
                    })
                    .detach();
                    field
                });
                // What was typed for the ask before, here or in Decide, and
                // what Decide sent that the yard has not taken: kept out of
                // view, the pick would go again from here without it.
                let kept = self.ask_words.remove(&at).unwrap_or_default();
                if !kept.is_empty() {
                    field.update(cx, |field, cx| {
                        let all = draft::rejoin(kept, field.value().to_string());
                        field.set_value(all, window, cx)
                    });
                }
            }
            // Typed here while the decline was with the yard, which has not
            // taken it: it waits after the decline's words, with the keys on
            // the card.
            if !words && let Some(field) = card.words.take() {
                let typed = field.read(cx).value().to_string();
                if !typed.is_empty() {
                    let kept = self.ask_words.remove(&at).unwrap_or_default();
                    (self.ask_words).insert(at.clone(), draft::rejoin(kept, typed));
                }
                if field.focus_handle(cx).is_focused(window) {
                    window.focus(&card.focus, cx);
                }
            }
            self.inline_cards.insert(at, card);
        }
        // A yard found again has its beads and its mail read again: a card
        // whose question stands open keeps its words and the keys meanwhile,
        // or the rest of what is typed on it would go into the mail.
        for (at, card) in std::mem::take(&mut previous) {
            match model.card_reading(&at.0, at.1) {
                true => self.inline_cards.insert(at, card),
                false => previous.insert(at, card),
            };
        }
        drop(seen);
        (self.inline_held).take_if(|at| !self.inline_cards.contains_key(at));
        // A card that is no longer here leaves its words with its ask, where
        // those of a decline are already. A card that took none has nothing to
        // say of what is kept there: a command that was approved on it ran.
        let left: Vec<_> = (previous.iter())
            .filter(|(_, card)| card.words.is_some() || card.declining)
            .map(|(at, _)| at.clone())
            .collect();
        keep_words(&mut self.ask_words, &mut previous, cx);
        self.kept_words_said(left, cx);
        // A live read can replace the focused card with its outcome.
        if previous
            .values()
            .any(|card| card.focus.contains_focused(window, cx))
        {
            window.focus(&home, cx);
            // Beside the card stands what the person had begun to write: the
            // press that answered the card, made twice or held, sends none of
            // it.
            self.card_shows(cx);
        }
    }

    /// What is typed on the cards of the conversation or the page that is
    /// left stays with the asks it was typed for: it is on the card when that
    /// stands again, and in Decide's line when the ask is opened there.
    pub(super) fn keep_inline_words(&mut self, cx: &gpui::App) {
        keep_words(&mut self.ask_words, &mut self.inline_cards, cx);
    }

    /// The line says whom it writes to, or what words on a card do.
    pub(crate) fn shown(&mut self, cx: &mut Context<Self>) {
        self.shown_in_window(None, cx);
    }

    /// Like [`Self::shown`], updating the composer placeholder directly when
    /// `window` is at hand so callers see it without waiting for a deferred
    /// pass.
    pub(crate) fn shown_in_window(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let to = match self.model.as_ref().and_then(|m| m.selected().cloned()) {
            // In the row of a user a name of a linked yard is trusted as,
            // that is the name when it wrote last.
            // Before all of such a row is read, who wrote last is not
            // known, and the line names nobody.
            Some(Selected::Conversation(name)) => {
                let model = self.model.as_ref();
                composer_words(
                    Thread::Pane,
                    &name,
                    model.and_then(|m| m.target()).as_ref(),
                    model.is_some_and(Model::reading),
                    model.is_some_and(|m| m.me() == name),
                )
            }
            // The yardmaster's conversation beside Build's line asks what to
            // change.
            Some(Selected::Flow(_, _, _)) if self.model.as_ref().is_some_and(Model::beside) => {
                composer_words(Thread::Column, model::YARDMASTER, None, false, false)
            }
            Some(Selected::Decision(_) | Selected::Decided(_, _)) if self.declining().is_some() => {
                why_decline(MAC)
            }
            Some(Selected::Decision(_)) => {
                if self.current_options_empty() {
                    let sends = keys::name("enter", MAC);
                    format!("Words wanted: {sends} sends the answer")
                } else if self.current_foreign() || self.current_recommends() {
                    // The yard refuses a plain note on another yard's
                    // bead: words go with a pick, and talking to the asker
                    // is "ask about this" below. Words alone on a question
                    // that recommends an answer go with that answer.
                    "Words with the pick".to_string()
                } else {
                    "Words with the pick, or alone as a note".to_string()
                }
            }
            Some(Selected::Decided(_, _)) => "Words with the pick".to_string(),
            Some(Selected::Waiting(_)) => "Note with the move".to_string(),
            Some(Selected::Bead(_)) if self.waiting_card().is_some() => {
                "Note with the move".to_string()
            }
            _ => String::new(),
        };
        if self.line.read(cx).presentation().placeholder().as_ref() != to.as_str() {
            match window {
                Some(window) => self
                    .line
                    .update(cx, |line, cx| line.set_placeholder(to, window, cx)),
                None => set_textarea_placeholder(self.handle, &self.line, to, cx),
            }
        }
        // What is typed of a secret is for the ask it was typed on, and is
        // kept for no other and for no return to this one. The toggle
        // stands as the ask says: shown where the yard marks its value
        // no secret, hidden elsewhere.
        let ask = self.open_ask();
        let shown = ask.as_ref().is_some_and(|(bead, ask)| {
            self.model
                .as_ref()
                .is_some_and(|m| !m.concealed(bead, *ask))
        });
        let wants = ask.as_ref().and_then(|(bead, ask)| {
            let model = self.model.as_ref()?;
            model.secret(bead, *ask)?;
            Some(Weighed::of(model, bead, *ask))
        });
        // One that takes no value any more, and not because of what this window
        // sent, has what was typed for it dropped.
        let gone =
            (self.secret_for.as_ref().zip(self.model.as_ref())).is_some_and(|((bead, ask), m)| {
                let closed = || m.secret(bead, *ask).is_some() && m.giving(bead, *ask).is_none();
                !m.unsettled(bead, *ask)
                    && match self.secret_open {
                        Some(true) => !m.asks_still(bead, *ask),
                        Some(false) => closed(),
                        None => false,
                    }
            });
        if gone && self.secret_begun(cx) {
            self.cut_secret(cx);
            self.notice(VALUE_GONE.to_string(), cx);
        }
        if ask == self.secret_for {
            // What was typed for one name or source goes under no other that
            // the same ask wants instead.
            let another = (self.secret_wants.as_ref().zip(wants.as_ref()))
                .is_some_and(|(typed_for, now)| typed_for.for_another(now));
            if another {
                let typed = self.secret_begun(cx);
                self.cut_secret(cx);
                self.set_secret_shown(shown, cx);
                if let Some(at) = ask.clone().filter(|_| typed) {
                    let waits = (self.model.as_ref()).is_some_and(|m| m.listed_open(&at.0, at.1));
                    match waits {
                        true => self.refused_in(self.session, at, VALUE_CHANGED.to_string(), cx),
                        false => self.notice(VALUE_GONE.to_string(), cx),
                    }
                }
            }
            self.secret_wants = wants.or(self.secret_wants.take());
        } else {
            self.forget_secret(cx);
            self.secret_for = ask.clone();
            self.secret_wants = wants;
            self.secret_left += 1;
            self.set_secret_shown(shown, cx);
            // The secret shots pose a value in the field, hidden and
            // shown: a debug build's alone, as the settings and the
            // draft of Footplate::opened. The harness-empty shot poses
            // none, so that the field says what it takes.
            #[cfg(debug_assertions)]
            if matches!(
                std::env::var("FOOTPLATE_SHOT").as_deref(),
                Ok("secret" | "secret-shown" | "secret-harness")
            ) {
                set_input_value(
                    self.handle,
                    &self.secret,
                    "bk-live-3f9a-7Qx".to_string(),
                    cx,
                );
            }
            // The refused shot poses the yard's refusal of the answer
            // on the card, the field empty as a refused giving leaves
            // it: a debug build's alone, as above.
            #[cfg(debug_assertions)]
            if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("secret-refused") {
                let refused = api::Error::Refused {
                    code: "error".to_string(),
                    message: "ask 7 asks for BOOKS_TOKEN: BOOKS_TOKEN was not given".to_string(),
                };
                self.refused.insert(
                    ("bead-s".to_string(), 7),
                    model::not_given(&refused, "bead-s", 7),
                );
            }
        }
        // After the field was emptied, which forgets it.
        self.secret_open = (ask.as_ref().zip(self.model.as_ref())).and_then(|((bead, ask), m)| {
            let takes = !m.unsettled(bead, *ask) && m.giving(bead, *ask).is_some();
            takes.then(|| m.asks_still(bead, *ask))
        });
        // The refused run shot poses the yard's refusal of its approval: a
        // debug build's alone, as above.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("decide-run-refused") {
            let refused = api::Error::Refused {
                code: "error".to_string(),
                message: "the pack contributors changed since the card was filed: apply it again to see what it does now".to_string(),
            };
            (self.refused).insert(("yardr-qbhp".into(), 31081), model::not_approved(&refused));
        }
        // A bead ID and ask number can recur in another yard. Keep the
        // typed number only for the session and ask it was typed on.
        let typeback_for = ask
            .as_ref()
            .map(|(bead, ask)| (self.session, bead.clone(), *ask));
        if typeback_for != self.typeback_for {
            set_input_value(self.handle, &self.typeback, String::new(), cx);
            self.typeback_for = typeback_for;
        }
        // A pairing approval's sitting is for the card it was approved
        // on, and is kept for no other and for no return to this one:
        // leaving the screen drops the transient, and the ended state
        // with it.
        let pairing_card = self.approval_pairing.as_ref().map(ApprovalPairing::card);
        if pairing_card.is_some() && pairing_card != ask {
            self.approval_pairing = None;
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
        }
        // A secret ask's card draws no line for words, nor does the card
        // of an ask taken back. A focus left in
        // the line by the conversation before it would hold the keys where
        // nothing is drawn to take them: the window has them, and `i` or a
        // click types in the field. Never the field at once: what was being
        // typed for a conversation must not go on as a secret.
        // Nor does a run ask's, but for the words of a decline, or an
        // answered one's before another pick stands.
        let no_line = ask.as_ref().is_some_and(|(bead, ask)| {
            let model = self.model.as_ref();
            model.is_some_and(|m| {
                m.secret(bead, *ask).is_some()
                    || m.taken_back(bead, *ask)
                    || self.words_want_pick(bead, *ask, cx)
                    || (m.run(bead, *ask).is_some() && !m.declines(bead, *ask))
            })
        });
        if no_line && !self.sheet_open() {
            self.keys_from_line(cx);
        }
        // The number field stands on a weighty card with no gate alone. A
        // focus left in it by a card that approved since, or by another
        // card, would hold the keys where nothing is drawn to take them:
        // the window has them.
        let typebacked = !self.sheet_open()
            && ask.as_ref().is_some_and(|(bead, ask)| {
                matches!(self.card_approval(bead, *ask), Approval::TypeBack)
            });
        if !typebacked {
            let (handle, typeback, focus) = (
                self.handle,
                self.typeback.focus_handle(cx),
                self.focus.clone(),
            );
            // Afterwards, as above.
            cx.defer(move |cx| {
                // A window that is closed has no focus to move.
                let _ = handle.update(cx, |_, window, cx| {
                    if typeback.is_focused(window) {
                        window.focus(&focus, cx);
                    }
                });
            });
        }
        let wanted = self.giving().map(|secret| {
            let at = self.secret_at(secret.env.len());
            let name = secret.env.get(at).cloned().unwrap_or_default();
            let of = match secret.env.len() {
                0 | 1 => String::new(),
                n => format!(" ({} of {n})", at + 1),
            };
            // What the value is for, in the order `secret_goes` tests
            // the kinds. The yard sends no source on a harness key's
            // ask, a group's or a waiting login's input, so each names
            // its own: the harness as the yard writes it, since the
            // card's line above has its label and a table of labels
            // here would fall behind every kind the yard adds.
            if !secret.harness.is_empty() {
                format!("{name} for the {} key{of}", secret.harness)
            } else if !secret.group.is_empty() {
                format!("{name} for the group {}{of}", secret.group)
            } else if !secret.login.is_empty() {
                format!("{name} for the waiting login {}{of}", secret.login)
            } else {
                format!("{name} for the source {}{of}", secret.source)
            }
        });
        set_input_placeholder(self.handle, &self.secret, wanted.unwrap_or_default(), cx);
    }

    /// What the open card's field takes, when its ask is a secret ask that
    /// can be given.
    pub(crate) fn giving(&self) -> Option<api::Secret> {
        let (bead, ask) = self.open_ask()?;
        self.model.as_ref()?.giving(&bead, ask).cloned()
    }

    /// The command the control on the open card approves, when its ask is
    /// a run ask that can be approved.
    #[cfg(test)]
    pub(crate) fn approvable(&self) -> Option<api::Run> {
        let (bead, ask) = self.open_ask()?;
        self.approvable_for(&bead, ask)
    }

    pub(crate) fn approvable_for(&self, bead: &str, ask: u64) -> Option<api::Run> {
        self.model.as_ref()?.approving(bead, ask).cloned()
    }

    /// Whether the open card is a run ask's, open or dealt with.
    pub(crate) fn run_card(&self) -> bool {
        self.open_ask().is_some_and(|(bead, ask)| {
            let model = self.model.as_ref();
            model.is_some_and(|m| m.run(&bead, ask).is_some())
        })
    }

    /// Nothing typed of a secret stays in the window: not in the field, and
    /// not among the values of an ask of several names.
    pub(crate) fn forget_secret(&mut self, cx: &mut Context<Self>) {
        self.secret_typed.clear();
        // The field is emptied after this change alone: none of it is dropped by
        // another's doing meanwhile, as where the next yard has no such ask.
        self.secret_open = None;
        set_input_value(self.handle, &self.secret, String::new(), cx);
        cx.notify();
    }

    /// The secret's field is for something else under the person's hands: what
    /// was typed is forgotten, the rest of it goes nowhere until it pauses
    /// ([`Footplate::typing_on`]), and the card takes no answer before.
    fn cut_secret(&mut self, cx: &mut Context<Self>) {
        self.card_shows(cx);
        self.secret_cut |= self.typing_secret && self.secret_begun(cx);
        self.forget_secret(cx);
    }

    /// Whether anything is typed for the ask the secret field is for.
    fn secret_begun(&self, cx: &gpui::App) -> bool {
        !self.secret_typed.is_empty() || !self.secret.read(cx).value().is_empty()
    }

    /// Which of the ask's `names` the field is for: the first that has no value
    /// typed. While the unlock is asked for all of them it is the last, which is
    /// the one that is typed anew then ([`Footplate::drop_changed_unlocks`]).
    fn secret_at(&self, names: usize) -> usize {
        let asked = |stands: &Unlocking| {
            let pressed = stands.pressed.as_ref();
            stands.session == self.session
                && stands.of.is_some()
                && stands.of == self.secret_for
                && pressed.is_some_and(|pressed| pressed.left == self.secret_left)
        };
        match self.unlocks.iter().any(asked) {
            true => names.saturating_sub(1),
            false => self.secret_typed.len(),
        }
    }

    /// Draws the secret as typed, for a look, or as marks again: the
    /// card's toggle, for the ask the field is for.
    pub(crate) fn set_secret_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.secret_shown = shown;
        set_input_masked(self.handle, &self.secret, !shown, cx);
        cx.notify();
    }

    /// Whether the open card's bead is another yard's question.
    pub(crate) fn current_foreign(&self) -> bool {
        self.model
            .as_ref()
            .and_then(|m| m.current_ask())
            .is_some_and(|(bead, _)| model::foreign_bead(&bead))
    }

    /// Whether the card of an answered ask draws no line for words: no
    /// changed pick stands for them to go with. What is typed or attached
    /// keeps the field it is taken out of.
    pub(crate) fn words_want_pick(&self, bead: &str, ask: u64, cx: &gpui::App) -> bool {
        (self.model.as_ref()).is_some_and(|m| m.unchanged(bead, ask))
            && self.line.read(cx).value().is_empty()
            && self.card_files(bead, ask).is_empty()
    }

    /// Whether the open card's current ask recommends an answer, which is
    /// what Return gives where nothing is picked.
    fn current_recommends(&self) -> bool {
        let model = self.model.as_ref();
        model
            .and_then(|m| {
                m.current_ask()
                    .and_then(|(bead, ask)| m.bead_ask(&bead, ask))
            })
            .is_some_and(|ask| ask.recommend != 0)
    }

    /// Whether the open card's current ask wants words: it has no options.
    pub(crate) fn current_options_empty(&self) -> bool {
        let Some(model) = self.model.as_ref() else {
            return false;
        };
        let now = chrono::Utc::now();
        match model.selected() {
            Some(Selected::Decision(bead)) => model
                .decision_detail(bead, &now)
                .and_then(|d| d.asks.into_iter().find(|a| a.current))
                .is_some_and(|a| a.options.is_empty()),
            Some(Selected::Decided(bead, ask)) => model
                .decided_detail(bead, *ask, &chrono::Local)
                .is_some_and(|d| d.options.is_empty()),
            _ => false,
        }
    }

    /// Whether the open yard's ask is a general card that ran out
    /// ([`Model::ran_out`]).
    pub(crate) fn ran_out(&self, bead: &str, ask: u64) -> bool {
        (self.model.as_ref()).is_some_and(|m| m.ran_out(bead, ask))
    }

    /// Waits until what is said of a general card's time changes: its next
    /// minute, and its end, which arrives with no event. One timer stands for
    /// the open yard and every held one, since a card that ran out in either
    /// counts no more; a queue read since replaces it.
    fn schedule_run_outs(&mut self, cx: &mut Context<Self>) {
        self.run_out_generation += 1;
        let generation = self.run_out_generation;
        let now = chrono::Utc::now();
        let held = self.held.values().filter_map(|held| held.model.as_ref());
        let next = (self.model.iter().chain(held))
            .filter_map(|m| m.next_run_out(now))
            .min();
        let Some(wait) = next else {
            return;
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| {
                if this.run_out_generation == generation {
                    this.run_outs_at(chrono::Utc::now(), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// It is `now`: each general card whose hour is over by then, in every
    /// yard that is followed, approves nothing any more. An unlock that was
    /// asked for one goes with it, and the open card takes no key for a
    /// moment, so that the press that meant to approve it asks for nothing.
    pub(crate) fn run_outs_at(
        &mut self,
        now: chrono::DateTime<chrono::Utc>,
        cx: &mut Context<Self>,
    ) {
        let open = self.open_ask();
        let ran_out =
            |this: &Self| (open.as_ref()).is_some_and(|(bead, ask)| this.ran_out(bead, *ask));
        let before = ran_out(self);
        let sessions: Vec<u64> = std::iter::once(self.session)
            .chain(self.held.values().map(|held| held.session))
            .collect();
        for session in sessions {
            if (self.model_in(session)).is_some_and(|m| m.run_outs(now)) {
                self.change_in(session, cx, |_| Vec::new());
            }
        }
        if !before && ran_out(self) {
            self.card_shows(cx);
        }
        self.drop_changed_unlocks(cx);
        self.schedule_run_outs(cx);
        // The minutes left are drawn anew.
        cx.notify();
    }

    /// Reads the open yard's queue again when its next put-aside ask comes
    /// back ([`Footplate::schedule_return_in`]).
    pub(crate) fn schedule_return(&mut self, cx: &mut Context<Self>) {
        self.schedule_return_in(self.session, cx);
    }

    /// Reads the queue of the following `session` again when the next
    /// put-aside ask comes back, which arrives with no event: of a yard
    /// that is held as of the open one, since what waits in it is told of
    /// and counted. One timer waits at a time for a yard; a queue read
    /// since replaces it. The return is found in the history the model
    /// holds (seeded by the read that follows the state), and read open
    /// alone: an ask that is back is open, so the history is not asked for
    /// again. The queue is read once for a return: a yard that
    /// still lists the ask as put aside after its time is not asked again
    /// for it, and what the stream brings says when it is back. The parked
    /// beads are read with it: an ask that is back takes its bead out of
    /// them, and tells no event of its own.
    pub(crate) fn schedule_return_in(&mut self, session: u64, cx: &mut Context<Self>) {
        // The queue was read, or changed here: so may what runs out next.
        self.schedule_run_outs(cx);
        let held = self.held.values_mut().find(|h| h.session == session);
        let (model, asked, read) = match held {
            _ if session == self.session => (
                self.model.as_ref(),
                &mut self.ask_generation,
                &mut self.returns_read,
            ),
            Some(held) => (
                held.model.as_ref(),
                &mut held.ask_generation,
                &mut held.returns_read,
            ),
            None => return,
        };
        *asked += 1;
        let generation = *asked;
        let Some(at) = model.and_then(|m| m.next_return(*read)) else {
            return;
        };
        let now = chrono::Utc::now();
        let wait = at.timestamp() - now.timestamp();
        if wait <= 0 {
            // Every return up to now is read by this one read.
            *read = Some(at.max(now));
            self.change_in(session, cx, |_| {
                vec![Effect::Asks(Width::Open), Effect::Waiting]
            });
            return;
        }
        let wait = std::time::Duration::from_secs(wait as u64);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| {
                let held = this.held.values_mut().find(|h| h.session == session);
                let (asked, read) = match held {
                    _ if session == this.session => (this.ask_generation, &mut this.returns_read),
                    Some(held) => (held.ask_generation, &mut held.returns_read),
                    None => return,
                };
                if asked == generation {
                    *read = Some(at);
                    this.change_in(session, cx, |_| {
                        vec![Effect::Asks(Width::Open), Effect::Waiting]
                    });
                }
            })
            .ok();
        })
        .detach();
    }

    /// Reads the pairing of the following `session` again when the open
    /// one's code runs out: the yard ends a pairing whose time ran out on
    /// whoever looks first, so the read flips the pane to no pairing with
    /// Open again. Nothing waits where none is open, where its time cannot
    /// be read, or where it ran out already. A timer whose pairing is gone
    /// by then, or is another's (ended, opened again), reads nothing: each
    /// read of a pairing waits its own, and only its own reads.
    pub(crate) fn schedule_pairing_end_in(&mut self, session: u64, cx: &mut Context<Self>) {
        let Some((code, wait)) = self.model_in(session).and_then(|m| {
            let pairing = m.pairing()?;
            let ends: chrono::DateTime<chrono::Utc> = pairing.expires.parse().ok()?;
            let wait = ends.timestamp() - chrono::Utc::now().timestamp();
            (wait > 0).then(|| (pairing.code.clone(), wait as u64 + 5))
        }) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(wait))
                .await;
            this.update(cx, |this, cx| {
                let held = this
                    .model_in(session)
                    .and_then(|m| m.pairing())
                    .is_some_and(|pairing| pairing.code == code);
                if held {
                    this.run_in(session, vec![Effect::Pairing], cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Says why the ask's answer did not go on its card, in the yard of
    /// the following `session`: on the open one's card at once, and on
    /// one that is held when the window shows it. A yard no longer
    /// followed has no card to say it on.
    pub(crate) fn refused_in(
        &mut self,
        session: u64,
        at: (String, u64),
        why: String,
        cx: &mut Context<Self>,
    ) {
        if session == self.session {
            // Under a sheet too: it is the open card once that is shut.
            if self.words_card().as_ref() == Some(&at) {
                self.show_answer_row();
            }
            self.refused.insert(at, why);
        } else if let Some(held) = self.held.values_mut().find(|h| h.session == session) {
            held.refused.insert(at, why);
        }
        cx.notify();
    }

    /// Words for the ask `at` of `yard` that the yard did not take are
    /// back with what was typed since: in the line where its card is still
    /// the open one, and else with the ask they were written for, in its own
    /// yard: another card's line would send them with its own answer. A yard
    /// that was left and is open again by now has its card's line for them as
    /// before: kept behind an empty one they would go with nothing, and be
    /// gone once that is left. The caller has seen that the yard of that name
    /// is the one they were written in. Why they are back is the caller's to
    /// say, which is answered whether that yard is the open one.
    pub(crate) fn words_back(
        &mut self,
        yard: &str,
        at: (String, u64),
        words: String,
        cx: &mut Context<Self>,
    ) -> bool {
        let here = yard == self.yard;
        if here && self.open_ask().as_ref() == Some(&at) {
            let back = draft::rejoin(words, self.line.read(cx).value().to_string());
            self.set_line(back, cx);
            return true;
        }
        let kept = match here {
            true => &mut self.ask_words,
            false => self.kept_words.entry(yard.to_string()).or_default(),
        };
        let typed = kept.remove(&at).unwrap_or_default();
        kept.insert(at, draft::rejoin(words, typed));
        here
    }

    /// The open card's ask: the current one of a decision, or the dealt
    /// with itself.
    pub(crate) fn card(&self) -> Option<(String, u64)> {
        // The settings and the Agents view stand where the card does,
        // and the Feedback form or what is asked for a yard over it: its keys
        // are not for a card that is not in view, and the arrows in the
        // form's rows are the form's.
        if self.row_covered() || self.form_over() {
            return None;
        }
        self.open_ask()
    }

    /// The ask of the card that is open, in view or under the settings.
    pub(crate) fn open_ask(&self) -> Option<(String, u64)> {
        match self.model.as_ref()?.selected()? {
            Selected::Decision(_) => self.model.as_ref()?.current_ask(),
            Selected::Decided(bead, ask) => Some((bead.clone(), *ask)),
            _ => None,
        }
    }

    /// Whether a card of the ask is in view: in Decide's pane, or in a letter or
    /// on a page.
    fn shows_card(&self, at: &(String, u64)) -> bool {
        self.card().as_ref() == Some(at) || (self.inline_card_drawn(at) && !self.cards_covered())
    }

    /// Whether the open row draws a card of the ask in place: a bead's page
    /// that was opened from Lines does so under its Description alone.
    fn inline_card_drawn(&self, at: &(String, u64)) -> bool {
        let page = (self.model.as_ref()).is_some_and(|model| model.bead_page().is_some());
        self.inline_cards.contains_key(at) && (!page || self.inspector.page_has_cards())
    }

    /// The card the answer keys act on now: an ask's, or a parked bead's
    /// under ask 0.
    pub(crate) fn answering(&self) -> Option<(String, u64)> {
        self.card().or_else(|| Some((self.waiting_card()?, 0)))
    }

    /// Another card than `before` may be open now, and the person did not
    /// open it: the yard took an answer, or took the card away. It is held
    /// ([`Footplate::card_held`]), and so is the key that is down. The
    /// person's own ways of opening a card let it go again at once.
    pub(crate) fn card_turns(&mut self, before: Option<(String, u64)>, cx: &mut Context<Self>) {
        if self.answering() != before {
            self.card_shows(cx);
        }
    }

    /// The open card shows what was not in view: it takes no answer for a moment
    /// ([`Footplate::card_held`]), as one that opened by itself, so that the press that asked for it, held or made
    /// twice, does not approve it.
    pub(crate) fn card_shows(&mut self, cx: &mut Context<Self>) {
        if !self.means.card_hold.is_zero() {
            // A value that was cut off is typed on under this card as well,
            // unless it paused before.
            self.secret_cut &= self.card_held();
            self.card_turned = Some((self.means.now)());
            self.hold_key(cx);
        }
    }

    /// The person opened the card that is open: it takes their answer at once,
    /// and the key that opened it goes on, so that an arrow kept down walks
    /// the cards. Not Return, which would answer the card it opened.
    pub(crate) fn card_opened(&mut self) {
        self.card_turned = None;
        self.secret_cut = false;
        self.key_held.take_if(|(held, _)| held.key != "enter");
    }

    /// Whether the open card takes no answer yet: it opened by itself a
    /// moment ago, so what comes now was meant for the card before it. The
    /// press is let go by, and the moment starts again, so that neither a
    /// second press nor a held key answers a question, runs a command or
    /// closes a bead nobody has read.
    pub(crate) fn card_held(&mut self) -> bool {
        let now = (self.means.now)();
        let hold = self.means.card_hold;
        self.card_turned = (self.card_turned)
            .filter(|turned| now.saturating_duration_since(*turned) < hold)
            .map(|_| now);
        self.card_turned.is_some()
    }

    /// `key` is pressed, before anything answers it. A sentence that was being
    /// typed for the card before goes on over the one that opened by itself:
    /// the hold lasts as long as the typing does, or its Return would answer
    /// this card, and a letter of it put this one aside where the card has no
    /// line for it. A digit alone is no sentence: it picks. The rest of a
    /// secret's value whose ask went, or wants another by now, goes nowhere at
    /// all until it pauses, wherever the keys are by then: half of it would be
    /// given for the next one, or stand in a mail. So does the rest of one whose
    /// field is gone under it, on a card that reads only until the queue is read,
    /// or that opened again since: its letters would act on the card, and the
    /// value be given without them. Says whether `key` is that.
    pub(crate) fn typing_on(
        &mut self,
        key: &gpui::Keystroke,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let chord = key.modifiers.platform || key.modifiers.control;
        let types = !chord && (key.key == "space" || key.key.chars().count() == 1);
        let pastes = chord && key.key == "v";
        if self.secret_cut && (types || pastes || matches!(key.key.as_str(), "enter" | "backspace"))
        {
            self.secret_cut = self.card_held();
            if self.secret_cut {
                return true;
            }
        }
        let types_secret = self.secret.focus_handle(cx).is_focused(window);
        if (types || pastes)
            && self.typing_secret
            && !types_secret
            && self.secret_begun(cx)
            && (self.card_turned.is_some() || self.reads_only())
        {
            self.cut_secret(cx);
            self.notice(VALUE_BROKEN.to_string(), cx);
            return true;
        }
        self.typing_secret = types_secret;
        let letter = types && !key.key.starts_with(|c: char| c.is_ascii_digit());
        if self.card_turned.is_some()
            && self.answering().is_some()
            && (letter || self.typing_secret || self.line.focus_handle(cx).is_focused(window))
        {
            self.card_held();
        }
        false
    }

    /// Gives the keys to the window where the line has them: what was typed
    /// there is sent, and a digit or a letter typed next is for the card that
    /// opens, where it picks or acts. Asked for where this window sends, and
    /// not as another card opens: where the yard took a card away the rest of
    /// a sentence would act on the next one.
    pub(crate) fn keys_from_line(&self, cx: &mut Context<Self>) {
        let (handle, line, focus) = (self.handle, self.line.focus_handle(cx), self.focus.clone());
        // Afterwards: the window is not to be had while a key or click that
        // came through it is still on its way.
        cx.defer(move |cx| {
            // A window that is closed has no focus to move.
            let _ = handle.update(cx, |_, window, cx| {
                if line.is_focused(window) {
                    window.focus(&focus, cx);
                }
            });
        });
    }

    /// Whether the system unlock stands in front of a weighty approval:
    /// where the system offers its gate, or where a test fixed it.
    pub(crate) fn unlock_available(&self) -> bool {
        self.test_unlock
            .map(|(offered, _)| offered)
            .unwrap_or_else(unlock::available)
    }

    /// What the system unlock answers where a test fixed it: the gate is
    /// then answered at once, with no prompt. None asks the system.
    fn unlock_answer(&self) -> Option<bool> {
        self.test_unlock.map(|(_, answer)| answer)
    }

    /// How the ask's card approves: straight to the yard, through the
    /// system unlock first, after the ask's number is typed back, or
    /// nowhere from this window. One that ran out approves nowhere at all.
    pub(crate) fn card_approval(&self, bead: &str, ask: u64) -> Approval {
        if self.ran_out(bead, ask) {
            return Approval::Nowhere;
        }
        let weighty = self
            .model
            .as_ref()
            .is_some_and(|m| !m.weight(bead, ask).is_empty());
        let elsewhere = self.approve_elsewhere.contains(&(bead.to_string(), ask));
        approval(weighty, self.unlock_available(), elsewhere)
    }

    /// What an open run card says of Enter, whether or not the window draws
    /// key hints: a promise is none. It stands under the card's acts and
    /// under their copy at the pane's foot, quiet, as a decided run card's
    /// does: Enter answers every other card, and must not be taken to run a
    /// command. None on another card, where this one cannot be approved from
    /// here, or while it is being declined, when Enter sends the words.
    pub(crate) fn run_promise(
        &self,
        bead: &str,
        ask: &DecisionAsk,
        selector: &'static str,
        palette: Palette,
    ) -> Option<Div> {
        let promises = run_promises(self.card_approval(bead, ask.ask), MAC);
        (ask.run.is_some() && !promises.is_empty() && !self.declines(bead, ask.ask))
            .then(|| promise_row(promises, selector, palette))
    }

    /// What the number typed back on the ask's card is for, where the card
    /// takes one: the pinned answer row has the field beside it. A decline
    /// takes none.
    pub(crate) fn card_gate(&self, bead: &str, ask: &DecisionAsk) -> Option<&'static str> {
        let gated = !ask.weight.is_empty()
            && !(ask.run.is_some()
                && self
                    .approve_elsewhere
                    .contains(&(bead.to_string(), ask.ask)));
        let takes = gated && !self.declines(bead, ask.ask);
        (takes && self.card_approval(bead, ask.ask) == Approval::TypeBack).then(|| gate_verb(ask))
    }

    /// Where the ask's card stands with the yard for a write, while it is
    /// with it: the card offers no second write of any kind (an answer, a
    /// note, Later, a decline, a give, an approval) until the yard says what
    /// came of it.
    pub(crate) fn write_sending(&self, bead: &str, ask: u64) -> Option<Sending> {
        self.model.as_ref()?.sending(bead, ask)
    }

    /// What the card says while a write of it is with the yard, faint:
    /// nothing in it is a failure, which stands in warn where the yard
    /// refused, or has not recorded what it was sent. None where no write
    /// is with it.
    pub(crate) fn sending_words(&self, bead: &str, ask: u64, palette: Palette) -> Option<Div> {
        self.sending_words_in("", bead, ask, palette)
    }

    /// The same in the pane's foot, where `prefix` tells its copy apart.
    pub(crate) fn sending_words_in(
        &self,
        prefix: &str,
        bead: &str,
        ask: u64,
        palette: Palette,
    ) -> Option<Div> {
        let (write, sending) = self.model.as_ref()?.writing(bead, ask)?;
        Some(
            div()
                .debug_selector(|| {
                    format!("{prefix}{} {} {bead} {ask}", write.name(), sending.name())
                })
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(begun(write.words(sending))),
        )
    }

    /// Only the field belonging to this card can pass its gate. Two
    /// different beads can have the same ask number.
    fn number_field(&self, bead: &str, ask: u64) -> Option<&Entity<InputState>> {
        if self
            .typeback_for
            .as_ref()
            .is_some_and(|(session, b, n)| *session == self.session && b == bead && *n == ask)
        {
            Some(&self.typeback)
        } else {
            self.inline_cards
                .get(&(bead.to_string(), ask))?
                .number
                .as_ref()
        }
    }

    fn typeback_ok(&self, bead: &str, ask: u64, cx: &gpui::App) -> bool {
        self.number_field(bead, ask)
            .is_some_and(|f| f.read(cx).value().trim() == ask.to_string())
    }

    /// The typed-back number is used up: each weighty card asks again, as
    /// the system unlock does.
    fn clear_typeback(&self, bead: &str, ask: u64, cx: &mut Context<Self>) {
        if let Some(field) = self.number_field(bead, ask) {
            set_input_value(self.handle, field, String::new(), cx);
        }
    }

    /// The approval of the following `session` is no longer with the
    /// gate: its control sends again.
    fn clear_approving_in(&mut self, session: u64) {
        if session == self.session {
            self.approving = None;
        } else if let Some(held) = self.held.values_mut().find(|h| h.session == session) {
            held.approving = None;
        }
    }

    /// Opens the system unlock for a weighty approval or giving: `send`
    /// goes where the person passes it, with `weighed`, and `cancel` puts
    /// the card back where they do not, sending nothing. The approval is
    /// the yard's of `session`: what came of it is that yard's, and is
    /// said there, wherever the window is by then. `of` is the ask it is
    /// for: once the person turns from that ([`Footplate::let_unlock_go`])
    /// neither is called.
    pub(crate) fn unlock_then(
        &mut self,
        session: u64,
        of: Option<(String, u64)>,
        reason: String,
        cx: &mut Context<Self>,
        send: impl FnOnce(&mut Self, u64, &mut Context<Self>) + 'static,
        cancel: impl FnOnce(&mut Self, u64, &mut Context<Self>) + 'static,
    ) {
        // An ask has one prompt at a time: picked or typed anew it is the last
        // press that counts, and passing the first would send what it was
        // pressed with.
        if let Some((bead, ask)) = &of {
            for stands in self.unlocks_of(session, (bead, *ask)) {
                stands.prompt.close();
            }
        }
        let pressed = (of.as_ref()).and_then(|(bead, ask)| {
            let answer = self.answer_on(session, bead, *ask, cx).flatten();
            let files = self.card_files(bead, *ask).len();
            let left = self.secret_left;
            let model = self.model_in(session)?;
            Some(Pressed {
                about: Weighed::of(model, bead, *ask),
                answer,
                open: model.asks_still(bead, *ask),
                listed: model.listed_open(bead, *ask),
                files,
                left,
            })
        });
        let held = self.test_prompt.take();
        // A test fixed the gate: answered at once, with no prompt.
        if held.is_none()
            && let Some(passed) = self.unlock_answer()
        {
            return match passed {
                true => send(self, session, cx),
                false => cancel(self, session, cx),
            };
        }
        let prompt = held.unwrap_or_else(|| unlock::evaluate(&reason));
        let passes = prompt.answer.clone();
        let id = self.next_unlock;
        self.next_unlock += 1;
        self.unlocks.push(Unlocking {
            id,
            session,
            yard: self.yard_in(session).unwrap_or_default(),
            of,
            pressed,
            prompt,
            cancel: Box::new(cancel),
        });
        cx.spawn(async move |this, cx| {
            let passed = passes.recv().await.unwrap_or(false);
            this.update(cx, |this, cx| {
                // What it was asked for says another thing by now.
                this.drop_changed_unlocks(cx);
                // Let go of meanwhile: passed late, it is nobody's.
                let Some(at) = this.unlocks.iter().position(|stands| stands.id == id) else {
                    return;
                };
                let stood = this.unlocks.remove(at);
                match passed {
                    true => send(this, session, cx),
                    false => (stood.cancel)(this, session, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// A yard has another name: a prompt of it that ends says that one.
    pub(crate) fn rename_unlocks(&mut self, from: &str, to: &str) {
        for stands in (self.unlocks.iter_mut()).filter(|stands| stands.yard == from) {
            stands.yard = to.to_string();
        }
    }

    /// The yard that was followed as `session` is gone from the list, which has
    /// its own words: a prompt of one of its asks goes with none.
    pub(crate) fn forget_unlocks(&mut self, session: u64) {
        let (gone, stand) = std::mem::take(&mut self.unlocks)
            .into_iter()
            .partition::<Vec<_>, _>(|stands| stands.of.is_some() && stands.session == session);
        self.unlocks = stand;
        for stands in gone {
            stands.prompt.close();
        }
    }

    /// The unlocks of the ask that stand, taken off the list.
    fn unlocks_of(&mut self, session: u64, (bead, ask): (&str, u64)) -> Vec<Unlocking> {
        let of = |stands: &Unlocking| {
            let at = stands.of.as_ref();
            stands.session == session && at.is_some_and(|(b, a)| b == bead && *a == ask)
        };
        let (gone, stand) = std::mem::take(&mut self.unlocks)
            .into_iter()
            .partition::<Vec<_>, _>(of);
        self.unlocks = stand;
        gone
    }

    /// What the card of an ask would answer as it stands, by the options picked
    /// on it and the words typed there: with neither it is nothing. None where
    /// that is not known: of a command or a secret, which go by neither, where
    /// the card is not in view and nobody types in it, and until the yard was
    /// read as far as the card needs, its bead and what became of an ask that
    /// was put aside.
    fn answer_on(
        &self,
        session: u64,
        bead: &str,
        ask: u64,
        cx: &gpui::App,
    ) -> Option<Option<AnswerAction>> {
        let model = (self.model.as_ref()).filter(|_| session == self.session)?;
        if model.run(bead, ask).is_some() || model.secret(bead, ask).is_some() {
            return None;
        }
        model.bead_ask(bead, ask)?;
        if self.no_longer_aside(bead, ask) {
            return None;
        }
        let at = (bead.to_string(), ask);
        let words = match self.card().as_ref() == Some(&at) {
            true => self.line.read(cx).value(),
            false => (self.inline_cards.get(&at)?.words.as_ref())?
                .read(cx)
                .value(),
        };
        Some(model.answer_action(bead, ask, &words))
    }

    /// Ends each unlock whose card would send another thing than its prompt was
    /// asked for. Where the ask changed the yard would run the command it has
    /// now, which nobody has seen, or take a pick for another one's sender:
    /// nothing is sent, and the card says so. Where the person changed or took
    /// back their pick since, typed on, attached a file or began another value,
    /// it is what stands on the card now that counts, and takes a press of its
    /// own. One of an ask that was open and is no more would send nothing, and
    /// keeps every other command from being approved. A yard that is followed no
    /// more, or was opened anew, asks again as well. No prompt goes by itself
    /// without a word: on its card where that is in view, else over the window.
    pub(crate) fn drop_changed_unlocks(&mut self, cx: &mut Context<Self>) {
        let followed = |this: &Self, session: u64| {
            session == this.session || this.held.values().any(|held| held.session == session)
        };
        let standing = std::mem::take(&mut self.unlocks);
        let (gone, stand) = (standing.into_iter())
            .partition(|stands| stands.of.is_some() && !followed(self, stands.session));
        self.unlocks = stand;
        for Unlocking { prompt, yard, .. } in gone {
            prompt.close();
            self.notice(unlock_cut_off(&yard), cx);
        }
        let asked: Vec<_> = (self.unlocks.iter())
            .filter_map(|stands| {
                Some((stands.session, stands.of.clone()?, stands.pressed.clone()?))
            })
            .collect();
        for (session, at, pressed) in asked {
            let of = (at.0.as_str(), at.1);
            let Some(model) = self.model_in(session) else {
                continue;
            };
            let now = Weighed::of(model, of.0, of.1);
            let open = model.asks_still(of.0, of.1);
            let listed = model.listed_open(of.0, of.1);
            let secret = model.secret(of.0, of.1).is_some();
            if (pressed.open && !open) || (pressed.listed && !listed) {
                self.let_unlock_go(session, of, false, cx);
                // The prompt went by itself. The words of an answer have a
                // notice of their own.
                let worded = matches!(
                    &pressed.answer,
                    Some(
                        AnswerAction::Answer { words, .. }
                            | AnswerAction::Picks { words, .. }
                            | AnswerAction::Note { words }
                    ) if !words.trim().is_empty()
                );
                if !worded {
                    let why = match secret {
                        true => VALUE_GONE,
                        false => ASK_GONE,
                    };
                    self.notice_in(session, why.to_string(), cx);
                }
            } else if model.ran_out(of.0, of.1) {
                self.let_unlock_go(session, of, false, cx);
                // Its card says so where it is in view.
                if session != self.session || !self.shows_card(&at) {
                    let says = format!("ask {} on {}: {RAN_OUT_LINE}", at.1, at.0);
                    self.notice_in(session, says, cx);
                }
            } else if pressed.about.changed(&now) {
                // A value that was typed for this very name is back in its
                // field, and one for another goes nowhere.
                let kept = !pressed.about.for_another(&now)
                    && (!secret || self.takes_value_back(session, &at, pressed.left));
                self.let_unlock_go(session, of, kept, cx);
                let again = match secret && !kept {
                    true => " Then type the value anew.",
                    false => "",
                };
                let why = format!("{UNLOCK_CHANGED}{again}");
                if session != self.session || !self.shows_card(&at) {
                    let says = format!("ask {} on {}: {why}", at.1, at.0);
                    self.notice_in(session, says, cx);
                }
                self.refused_in(session, at, why, cx);
            } else if session == self.session
                && self.secret_for.as_ref() == Some(&at)
                && secret
                && self.secret_begun(cx)
            {
                // The field was empty as the prompt came: what stands there
                // now is the value they mean, the last one of several.
                self.let_unlock_go(session, of, true, cx);
                self.refused_in(session, at, UNLOCK_TYPED.to_string(), cx);
            } else if let Some(answer) = pressed.answer {
                let card = self.answer_on(session, of.0, of.1, cx);
                let other = card.is_some_and(|now| now != Some(answer));
                // An answer carries no file.
                let attached =
                    session == self.session && self.card_files(of.0, of.1).len() > pressed.files;
                if other || attached {
                    self.let_unlock_go(session, of, true, cx);
                }
            }
        }
    }

    /// The person turns from what the system's unlock was asked for while its
    /// prompt stands: they begin to decline the ask, put it aside or answer it
    /// another way. That unlock is over, and its prompt is taken away. Passed
    /// all the same it does nothing, not even once the decline was left again:
    /// what it was for takes a press of its own, which the card offers at once.
    /// `kept` is where the ask only waits: a secret's value is back in its
    /// field then, as after a cancelled prompt, since the yard may not take the
    /// putting aside. One that is declined goes nowhere, and is not kept, nor
    /// is one the ask wants for another name by now.
    pub(crate) fn let_unlock_go(
        &mut self,
        session: u64,
        (bead, ask): (&str, u64),
        kept: bool,
        cx: &mut Context<Self>,
    ) {
        let gone = self.unlocks_of(session, (bead, ask));
        if gone.is_empty() {
            return;
        }
        for stands in gone {
            stands.prompt.close();
            if kept {
                (stands.cancel)(self, session, cx);
            }
        }
        let approving = match session == self.session {
            true => self.approving.as_ref(),
            false => (self.held.values())
                .find(|held| held.session == session)
                .and_then(|held| held.approving.as_ref()),
        };
        // Another ask's approval may stand meanwhile: that one goes on.
        if approving.is_some_and(|(b, a)| b == bead && *a == ask) {
            self.clear_approving_in(session);
        }
        // A secret's field is for its first value again, where none came back.
        if (self.model_in(session)).is_some_and(|m| m.secret(bead, ask).is_some()) {
            self.shown(cx);
        }
    }

    /// Enter in the field of a secret ask: the value goes to the yard in
    /// its own call and in nothing else. The field is emptied here, before
    /// the yard is asked and whatever it answers, and what the window says
    /// afterwards is the yard's words or footplate's, on the card, never
    /// the value. An ask of several names takes them one after the other
    /// and sends them together.
    pub(crate) fn give(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Held as a conversation's sends are: the value stays in the
        // field, with the reason beside Give.
        if self.reconnecting() {
            return;
        }
        let Some((bead, ask)) = self.card() else {
            return;
        };
        if self.card_held() {
            return;
        }
        self.give_for(bead, ask, window, cx);
    }

    fn give_for(&mut self, bead: String, ask: u64, window: &mut Window, cx: &mut Context<Self>) {
        // A secret ask's names go in their own call.
        let Some(secret) = self
            .model
            .as_ref()
            .and_then(|m| m.giving(&bead, ask))
            .cloned()
        else {
            return;
        };
        // A value on its way to the yard, or not known to have reached it,
        // is given again only when the card says the yard has not recorded
        // it: what is typed stays where it is, in the field.
        if self.write_sending(&bead, ask).is_some() {
            return;
        }
        // Typed anew under its prompt, this may be the press that comes first.
        self.drop_changed_unlocks(cx);
        let names = secret.env.clone();
        // A weighty secret with no gate takes its number first, as a
        // terminal asks it before the values: with anything but the ask's
        // number the value stays where it is and nothing is sent.
        if matches!(self.card_approval(&bead, ask), Approval::TypeBack)
            && !self.typeback_ok(&bead, ask, cx)
        {
            return self.notice(typeback_mismatch(ask), cx);
        }
        // What is pasted often ends in a line break, which nobody sees
        // among the marks and which the yard refuses at either end.
        let value = self.secret.read(cx).value().trim().to_string();
        self.secret
            .update(cx, |field, cx| field.set_value("", window, cx));
        let Some(name) = names.get(self.secret_at(names.len())) else {
            return self.forget_secret(cx);
        };
        if value.is_empty() {
            return self.notice(format!("nothing is typed for {name}"), cx);
        }
        self.secret_typed.push(value);
        self.notice(String::new(), cx);
        self.refused.remove(&(bead.clone(), ask));
        if self.secret_typed.len() < names.len() {
            return self.shown(cx);
        }
        let reason = unlock::give_reason(&secret.env, &self.yard);
        let values: Vec<(String, String)> = secret
            .env
            .into_iter()
            .zip(std::mem::take(&mut self.secret_typed))
            .collect();
        self.shown(cx);
        let session = self.session;
        // Given now, after a decline of it that did not go: that is left. A
        // secret's card asks for no words and has nothing else to leave it by.
        if let Some(model) = self.model.as_mut() {
            model.leave_decline(&bead, ask);
        }
        match self.card_approval(&bead, ask) {
            // Nowhere: the card shows where to give instead, and offers
            // no control. What was typed is kept, as what was typed since.
            Approval::Nowhere => {
                self.secret_typed = values.into_iter().map(|(_, value)| value).collect();
                self.shown(cx);
            }
            // The number is typed back: the gate above asked it before
            // the values, so the giving sends weighed, and the number is
            // used up.
            Approval::TypeBack => {
                self.clear_typeback(&bead, ask, cx);
                self.send_give_in(session, bead, ask, values, true, cx);
            }
            // The system unlock first: its cancel sends nothing, and what
            // was typed is kept for another try: the last value back in
            // the field, the rest typed, so Enter tries again. Where the
            // card or its yard was left meanwhile, what was typed is dropped
            // instead: it is that card's, and is not restored into
            // another's field.
            Approval::Unlock => {
                let (back, left) = (values.clone(), self.secret_left);
                let at = (bead.clone(), ask);
                let (asked, open) = (self.asked_still(&bead, ask), self.asks_still(&bead, ask));
                let of = Some((bead.clone(), ask));
                self.unlock_then(
                    session,
                    of,
                    reason,
                    cx,
                    move |this, session, cx| {
                        // Declined meanwhile, or put aside: the values go
                        // nowhere, and none is kept.
                        if this.turned_from(session, &bead, ask, asked)
                            || this.put_aside_since(session, &bead, ask, open)
                        {
                            return this.shown(cx);
                        }
                        this.send_give_in(session, bead, ask, values, true, cx)
                    },
                    move |this, session, cx| {
                        this.give_kept(session, &at, left, back, true, cx);
                        this.shown(cx);
                    },
                );
                self.shown(cx);
            }
            Approval::Direct => self.send_give_in(session, bead, ask, values, false, cx),
        }
    }

    /// Gives the typed values to the yard in its own call and in nothing
    /// else. What the window says afterwards is the yard's words or
    /// footplate's, on the card, never the value. `weighed` goes where
    /// the person passed the system unlock for a weighty card, or typed
    /// its number back where no unlock is offered; it is this give's alone,
    /// and a give sent again passes the gate again. While the call is out
    /// the card says the value is with the yard, and offers no second give.
    /// A call that ended with no answer may have stored the value, so the
    /// card waits while the queue is read, and the values come back to the
    /// field they were typed in ([`Footplate::give_kept`]), never to the
    /// mail line and never sent again of themselves: the card ends as given
    /// where the queue says so, and says the yard has not recorded it where
    /// it still lists the ask open, which a yard that wrote the value to its
    /// file but not the note that records it also shows (a give sent again
    /// writes the same bytes).
    pub(crate) fn send_give_in(
        &mut self,
        session: u64,
        bead: String,
        ask: u64,
        values: Vec<(String, String)>,
        weighed: bool,
        cx: &mut Context<Self>,
    ) {
        let call_bead = bead.clone();
        let at = (bead.clone(), ask);
        let left = self.secret_left;
        let names: Vec<String> = values.iter().map(|(name, _)| name.clone()).collect();
        let wanted = self
            .model_in(session)
            .map(|model| Weighed::of(model, &bead, ask));
        let from = self.filed_here(session, &bead, ask);
        self.write_out_in(
            session,
            &at,
            Write::Give {
                names: names.clone(),
            },
            cx,
        );
        // What the yard answers is of the yard it was given in, and is
        // said there, wherever the window is by then.
        self.ask_in(
            session,
            cx,
            move |client, me| {
                client
                    .give_secret(&call_bead, ask, &values, me, weighed)
                    .map_err(|err| {
                        let lost = model::answer_lost(&err);
                        let why = model::not_given(&err, &call_bead, ask);
                        // The yard repeats no value in a refusal. Should
                        // anything on the way do so, it is not shown.
                        let why = if values.iter().any(|(_, value)| why.contains(value.as_str())) {
                            "not given: the yard refused it".to_string()
                        } else {
                            why
                        };
                        // The values are handed back only where the yard
                        // may have taken them: a refusal leaves the field
                        // empty, as it always did.
                        let values = if lost { values } else { Vec::new() };
                        GiveStopped { why, lost, values }
                    })
            },
            move |this, given, cx| match given {
                Ok(given) => {
                    this.change_in(session, cx, |m| m.gave(&bead, ask, &given.given));
                    this.schedule_return_in(session, cx);
                    let said = model::Notice::done(model::given_line(&given));
                    this.answered_in(session, from, (bead, ask), said, cx);
                }
                Err(stopped) => {
                    let now = this
                        .model_in(session)
                        .map(|model| Weighed::of(model, &at.0, at.1));
                    let another =
                        (wanted.zip(now)).is_some_and(|(then, now)| then.for_another(&now));
                    // What is typed for the one it wants now is not dropped.
                    let typed = session == this.session
                        && this.secret_for.as_ref() == Some(&at)
                        && this.secret_begun(cx);
                    if stopped.lost && another {
                        if !typed {
                            this.refused_in(session, at.clone(), VALUE_CHANGED.to_string(), cx);
                        }
                    } else if stopped.lost {
                        this.give_kept(session, &at, left, stopped.values, false, cx);
                    }
                    let write = Write::Give { names };
                    let (lost, why) = (stopped.lost, stopped.why);
                    this.write_failed_in(session, at, write, lost, String::new(), why, cx);
                }
            },
        );
    }

    /// The values of a give whose call got no answer come back to the field
    /// of the card they were typed on, as the system unlock's cancel puts
    /// them: the last in the field, the rest typed, so that Enter gives
    /// them again once the card says the yard has not recorded them. Only
    /// there, and only where the card is still the open one of the yard the
    /// value was given in, `left` being how many times a card was left when
    /// it went: leaving the card forgets a secret, and none is kept for a
    /// return, not even to a card opened again before the call ended. A
    /// field typed in since has the person's own words, which are not
    /// overwritten: the values are dropped instead. Typed under the `prompt`
    /// of these values, it stands for the last of them, and the others are kept
    /// ([`Footplate::secret_at`]). Under a sheet the field is not in view, and
    /// nothing of a secret waits there: after a `prompt` its card says so.
    fn give_kept(
        &mut self,
        session: u64,
        at: &(String, u64),
        left: u64,
        values: Vec<(String, String)>,
        prompt: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.takes_value_back(session, at, left) {
            if prompt && self.sheet_open() {
                self.refused_in(session, at.clone(), VALUE_UNSEEN.to_string(), cx);
            }
            return;
        }
        let typed = !self.secret.read(cx).value().is_empty();
        if !self.secret_typed.is_empty() || (typed && !prompt) {
            return;
        }
        let mut back: Vec<String> = values.into_iter().map(|(_, value)| value).collect();
        let last = back.pop();
        if let Some(last) = last.filter(|_| !typed) {
            set_input_value(self.handle, &self.secret, last, cx);
        }
        self.secret_typed = back;
        self.shown(cx);
    }

    /// Whether the card a value was typed on is the open one still, not `left`
    /// since and with no sheet over it: its field is where the value goes back.
    fn takes_value_back(&self, session: u64, at: &(String, u64), left: u64) -> bool {
        session == self.session
            && self.secret_left == left
            && self.secret_for.as_ref() == Some(at)
            && !self.sheet_open()
    }

    /// `block`, a part of what a run card's approval runs, measured for the
    /// place its card stands in ([`Footplate::measured`]).
    fn card_measured(
        &self,
        of: (&str, u64),
        inline: bool,
        part: Part,
        block: impl IntoElement,
    ) -> Div {
        if !inline {
            let foot = Some(self.decide_foot_top.clone());
            return self.measured(self.decide_command.clone(), foot, of, part, block);
        }
        match self.inline_cards.get(&(of.0.to_string(), of.1)) {
            Some(card) => self.measured(card.command.clone(), None, of, part, block),
            None => div().child(block),
        }
    }

    /// Approves the open card's run ask: its key and its button.
    /// A run ask's approval names the ask and nothing of the command,
    /// which the yard runs as it stored it. A weighty card's approval passes the
    /// system unlock first, or the typed-back number where no unlock is
    /// offered, and a card that approves nowhere has no control: its card
    /// says where to approve instead.
    pub(crate) fn approve(&mut self, cx: &mut Context<Self>) {
        let Some((bead, ask)) = self.card() else {
            return;
        };
        if self.card_held() || self.no_longer_aside(&bead, ask) || self.declines(&bead, ask) {
            return;
        }
        if self.ran_out(&bead, ask) {
            return self.ask_again(bead, ask, cx);
        }
        // Not a command nobody has seen: its key shows it, as the button in
        // the approval's place does.
        if !self.show_unread((&bead, ask), false, cx) {
            self.approve_for(bead, ask, cx);
        }
    }

    /// Whether the open card reads only, as its ask is put aside no longer.
    pub(crate) fn reads_only(&self) -> bool {
        (self.open_ask()).is_some_and(|(bead, ask)| self.no_longer_aside(&bead, ask))
    }

    /// Whether the history has the ask put aside and its bead says it is no
    /// longer: its card reads only, with no button and no option drawn, and
    /// no key answers what is not there.
    fn no_longer_aside(&self, bead: &str, ask: u64) -> bool {
        (self.model.as_ref())
            .and_then(|m| m.decided_detail(bead, ask, &chrono::Utc))
            .is_some_and(|detail| detail.no_longer_aside)
    }

    /// Whether a decline of the ask waits for its words ([`Model::declines`]),
    /// whichever card is open. The card then offers that and the way back out
    /// of it, and nothing else of it goes: neither its approval by a key or a
    /// menu nor what a system unlock lets by.
    pub(crate) fn declines(&self, bead: &str, ask: u64) -> bool {
        (self.model.as_ref()).is_some_and(|m| m.declines(bead, ask))
    }

    /// The open card's ask, while a decline of it waits for its words.
    pub(crate) fn declining(&self) -> Option<(String, u64)> {
        (self.open_ask()).filter(|(bead, ask)| self.declines(bead, *ask))
    }

    fn approve_for(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        let at = (bead.clone(), ask);
        if self.cards_covered()
            || self.form_over()
            || self.declines(&bead, ask)
            || self.approve_elsewhere.contains(&at)
            || self.approving.is_some()
            || self.write_sending(&bead, ask).is_some()
            || self.client.is_none()
            || self.reconnecting()
            || matches!(self.card_approval(&bead, ask), Approval::Nowhere)
        {
            return;
        }
        if let Some(run) = self.approvable_for(&bead, ask) {
            // The follow-ons the card draws as it is pressed: what the
            // approval says it showed, through the unlock and after.
            let shown = self.follows_drawn(&bead, ask);
            match self.card_approval(&bead, ask) {
                Approval::Direct => self.send_approve(bead, ask, shown, cx),
                // The number field holds the ask's number or the approval
                // sends nothing: the card stays as it is, and says so.
                Approval::TypeBack => {
                    if !self.typeback_ok(&bead, ask, cx) {
                        if self.card().as_ref() == Some(&at) {
                            self.show_answer_row();
                        }
                        return self.notice(typeback_mismatch(ask), cx);
                    }
                    self.clear_typeback(&bead, ask, cx);
                    self.send_approve_in(self.session, bead, ask, true, shown, cx);
                }
                // The system unlock first: its cancel sends nothing, and
                // the control sends again. Nowhere is turned away above.
                Approval::Unlock => {
                    let reason = unlock::approve_reason(&approval_words(&run, shown), &self.yard);
                    let session = self.session;
                    let open = self.asks_still(&bead, ask);
                    self.approving = Some(at.clone());
                    self.shown(cx);
                    self.notice(String::new(), cx);
                    self.refused.remove(&at);
                    self.unlock_then(
                        session,
                        Some(at),
                        reason,
                        cx,
                        move |this, session, cx| {
                            if this.put_aside_since(session, &bead, ask, open) {
                                this.clear_approving_in(session);
                                return this.shown(cx);
                            }
                            this.approve_unlocked(session, bead, ask, shown, cx)
                        },
                        move |this, session, cx| {
                            this.clear_approving_in(session);
                            this.shown(cx);
                        },
                    );
                }
                Approval::Nowhere => {}
            }
        }
    }

    /// The person passed the system unlock of an approval: it goes to the
    /// yard, unless they turned from it while its prompt stood.
    pub(crate) fn approve_unlocked(
        &mut self,
        session: u64,
        bead: String,
        ask: u64,
        shown: usize,
        cx: &mut Context<Self>,
    ) {
        if self.turned_from(session, &bead, ask, true) {
            self.clear_approving_in(session);
            return self.shown(cx);
        }
        self.send_approve_in(session, bead, ask, true, shown, cx);
    }

    /// Whether what the system unlock was asked for is wanted no more: with
    /// its prompt standing the person began to decline the ask, another write
    /// of it went, or it was dealt with, where it was `open` at the press.
    /// The yard of the following `session` says so, whichever card or yard
    /// the window shows by now, and one that is followed no more is asked for
    /// nothing.
    fn turned_from(&mut self, session: u64, bead: &str, ask: u64, open: bool) -> bool {
        self.model_in(session).is_none_or(|m| {
            m.decline_begun(bead, ask)
                || m.ran_out(bead, ask)
                || m.sending(bead, ask).is_some()
                || (open && !m.listed_open(bead, ask))
        })
    }

    /// Whether the ask was put aside while the prompt of the system unlock
    /// stood, where it was among the `open` ones at the press: what the unlock
    /// was asked for waits with it. One that was put aside already is approved
    /// early from its card.
    fn put_aside_since(&mut self, session: u64, bead: &str, ask: u64, open: bool) -> bool {
        open && (self.model_in(session)).is_some_and(|m| !m.asks_still(bead, ask))
    }

    /// Whether the open yard asks the person for the ask still, or has it put
    /// aside.
    fn asked_still(&self, bead: &str, ask: u64) -> bool {
        (self.model.as_ref()).is_some_and(|m| m.listed_open(bead, ask))
    }

    /// Whether the ask is among the open ones of the open yard.
    fn asks_still(&self, bead: &str, ask: u64) -> bool {
        (self.model.as_ref()).is_some_and(|m| m.asks_still(bead, ask))
    }

    /// Approves the open card's run ask. What the window says afterwards
    /// is the yard's: the command as it ran with what it printed, or the
    /// refusal whole, on the card. While the call is out the card says it
    /// is with the yard. A call that ended without an answer is never said
    /// to be approved or refused: the card waits while the queue is read
    /// for what the yard did, and ends as approved, or says the yard has
    /// not recorded it ([`Footplate::write_failed_in`]). A yard without
    /// the call for this window has its card say where to approve.
    /// `shown` is how many follow-ons the card drew as it was pressed.
    pub(crate) fn send_approve(
        &mut self,
        bead: String,
        ask: u64,
        shown: usize,
        cx: &mut Context<Self>,
    ) {
        self.send_approve_in(self.session, bead, ask, false, shown, cx);
    }

    /// How many follow-on commands the ask's card draws now: read at the
    /// press, and sent as `shown`, so that one the yard filed after the
    /// card was drawn makes the count short and the yard runs nothing.
    pub(crate) fn follows_drawn(&self, bead: &str, ask: u64) -> usize {
        self.model
            .as_ref()
            .map_or(0, |m| m.follows(bead, ask).len())
    }

    /// Approves a run ask of the following `session`. `weighed` goes
    /// where the person passed the system unlock for a weighty card, or
    /// typed its number back where no unlock is offered; `shown` is how
    /// many follow-ons the card drew when it was pressed.
    fn send_approve_in(
        &mut self,
        session: u64,
        bead: String,
        ask: u64,
        weighed: bool,
        shown: usize,
        cx: &mut Context<Self>,
    ) {
        let at = (bead.clone(), ask);
        if session == self.session {
            self.approving = Some(at.clone());
            self.shown(cx);
            self.notice(String::new(), cx);
            self.refused.remove(&at);
        } else {
            let Some(held) = self.held.values_mut().find(|h| h.session == session) else {
                return;
            };
            held.approving = Some(at.clone());
            held.refused.remove(&at);
            self.notice_in(session, String::new(), cx);
        }
        // The card says the approval is with the yard, and takes no second
        // one, until the yard says what came of it.
        let from = self.filed_here(session, &bead, ask);
        self.write_out_in(session, &at, Write::Approval, cx);
        // The approval is the yard's it was pressed in: what came of it is
        // that yard's, and is said there, wherever the window is by then.
        self.ask_in(
            session,
            cx,
            move |client, me| client.approve_ask(&bead, ask, me, weighed, shown),
            move |this, approved, cx| {
                let held = this.held.values_mut().find(|h| h.session == session);
                let (approving, elsewhere) = match held {
                    _ if session == this.session => {
                        (&mut this.approving, &mut this.approve_elsewhere)
                    }
                    Some(held) => (&mut held.approving, &mut held.approve_elsewhere),
                    None => return,
                };
                *approving = None;
                let (bead, ask) = at.clone();
                match approved {
                    Ok(mut approved) => {
                        this.change_in(session, cx, |m| m.approved(&bead, ask, &approved));
                        // What ran cannot be taken back: its notice leads to
                        // it, or to the pane the card was filed from.
                        let act = answer_act(from.as_ref(), None, &bead, ask);
                        let ran = model::approved_parts(&approved).with(act);
                        this.schedule_return_in(session, cx);
                        // A pairing approval shows its QR screen in that
                        // sitting alone, instead of the notice line.
                        match approved.pairing.take() {
                            Some(pairing) => this.show_approval_pairing_in(
                                session,
                                bead.clone(),
                                ask,
                                pairing,
                                ran,
                                cx,
                            ),
                            None => this.say_in(session, ran, cx),
                        }
                    }
                    Err(err) if model::approves_elsewhere(&err) => {
                        elsewhere.insert(at);
                        this.change_in(session, cx, |m| {
                            m.write_ended(&bead, ask);
                            Vec::new()
                        });
                        this.notice_in(session, String::new(), cx);
                    }
                    Err(err) => {
                        let why = model::not_approved(&err);
                        let lost = model::answer_lost(&err);
                        let at = (bead.clone(), ask);
                        this.write_failed_in(
                            session,
                            at,
                            Write::Approval,
                            lost,
                            String::new(),
                            why,
                            cx,
                        )
                    }
                }
            },
        );
    }

    /// The pane the ask's card was filed from, where it is the open yard's
    /// and still the open card: its answer leads back there.
    fn filed_here(&self, session: u64, bead: &str, ask: u64) -> Option<model::Show> {
        (session == self.session && self.card() == Some((bead.to_string(), ask)))
            .then(|| self.filed_from.clone())
            .flatten()
    }

    /// Says that the yard took this window's answer `at`, with what can be
    /// done about it now ([`answer_act`]).
    fn answered_in(
        &mut self,
        session: u64,
        from: Option<model::Show>,
        at: (String, u64),
        said: model::Notice,
        cx: &mut Context<Self>,
    ) {
        let (bead, ask) = at;
        let decided =
            (self.model_in(session)).and_then(|m| m.decided_detail(&bead, ask, &chrono::Local));
        let act = answer_act(from.as_ref(), decided.as_ref(), &bead, ask);
        self.say_in(session, said.with(act), cx);
    }

    /// The write of the ask's card goes out to the yard of the following
    /// `session`: the card says so, and takes no second write of any kind,
    /// until the yard says what came of it.
    fn write_out_in(
        &mut self,
        session: u64,
        at: &(String, u64),
        write: Write,
        cx: &mut Context<Self>,
    ) {
        // A note leaves the ask as it is, and what is asked of it.
        if !matches!(write, Write::Note { .. }) {
            let kept = matches!(write, Write::Later);
            self.let_unlock_go(session, (&at.0, at.1), kept, cx);
        }
        self.change_in(session, cx, |m| {
            m.write_out(&at.0, at.1, write);
            Vec::new()
        });
    }

    /// A write of the following `session`'s yard ended with no answer to
    /// say what came of it ([`model::answer_lost`]). It may have been taken
    /// all the same (a command run, an answer written, a value stored), so
    /// the card says nothing of the sort: it waits, and the queue is read
    /// for what the yard did (the bead's notes, for a note), at once where
    /// the yard answers and else when it is back ([`Model::resumed`] settles
    /// it from the state it reads). Never a failure for a write the yard
    /// took: the read says it was, or that the yard has not recorded it
    /// ([`Footplate::settled_in`]), and the card offers no second write
    /// meanwhile, so that none goes on a guess; never the same one sent
    /// again of itself, since the yard may hold it already. `words` went
    /// with it, and are back where they were typed
    /// ([`Footplate::words_back`]): a read that says the yard took them
    /// takes them out again.
    fn write_lost_in(
        &mut self,
        session: u64,
        at: (String, u64),
        write: Write,
        words: String,
        cx: &mut Context<Self>,
    ) {
        // A yard known to be away is read when it is back, which settles
        // the card from the state read.
        let up = self.up_in(session);
        self.change_in(session, cx, |m| {
            let read = m.write_unanswered(&at.0, at.1, write, words);
            match up {
                true => read,
                false => Vec::new(),
            }
        });
    }

    /// The yard of the following `session` said what came of the write of
    /// the ask's card, or it never went: the card has nothing more to wait
    /// for, and offers its writes again.
    fn write_over_in(&mut self, session: u64, at: &(String, u64), cx: &mut Context<Self>) {
        self.change_in(session, cx, |m| {
            m.write_ended(&at.0, at.1);
            Vec::new()
        });
    }

    /// A write of the following `session`'s yard ended in a refusal, a
    /// connect that gave up, or with no answer (`lost`). The first two the
    /// card says as `refusal`: the yard's words, whole, or that nothing was
    /// sent; where the person has gone on to another card, the window says it
    /// too, with the ask it is of. A call with no answer is waited for
    /// ([`Footplate::write_lost_in`]).
    #[allow(clippy::too_many_arguments)]
    fn write_failed_in(
        &mut self,
        session: u64,
        at: (String, u64),
        write: Write,
        lost: bool,
        words: String,
        refusal: String,
        cx: &mut Context<Self>,
    ) {
        if lost {
            return self.write_lost_in(session, at, write, words, cx);
        }
        self.write_over_in(session, &at, cx);
        let in_view = self.open_ask().as_ref() == Some(&at) || self.inline_card_drawn(&at);
        if session == self.session && !in_view {
            self.notice(format!("ask {} on {}: {refusal}", at.1, at.0), cx);
        }
        self.refused_in(session, at, refusal, cx);
    }

    /// The queue of the following `session`'s yard was read whole, stamped
    /// `stamp`: the writes whose call ended without an answer are settled
    /// by it ([`Model::settle_writes`]), and each the yard still lists as
    /// it was says so on its card.
    pub(crate) fn settled_in(&mut self, session: u64, stamp: u64, cx: &mut Context<Self>) {
        let not_recorded = match self.model_in(session) {
            Some(model) => model.settle_writes(stamp),
            None => Vec::new(),
        };
        self.settled(session, not_recorded, cx);
    }

    /// The bead of the following `session`'s yard was read, stamped
    /// `stamp`: the notes whose call ended without an answer are settled
    /// by what its notes say ([`Model::settle_notes`]).
    pub(crate) fn settled_notes_in(
        &mut self,
        session: u64,
        bead: &str,
        stamp: u64,
        cx: &mut Context<Self>,
    ) {
        let not_recorded = match self.model_in(session) {
            Some(model) => model.settle_notes(bead, stamp),
            None => Vec::new(),
        };
        self.settled(session, not_recorded, cx);
    }

    /// The bead of the following `session` could not be read, and a note
    /// whose call got no answer waits for that read, which only the bead's
    /// notes can answer: it is read again after the window's retry, while
    /// the note waits and the yard answers. A yard that is away is read
    /// when it is back ([`Model::resumed`]).
    pub(crate) fn reread_notes_in(&mut self, session: u64, bead: &str, cx: &mut Context<Self>) {
        if !self
            .model_in(session)
            .is_some_and(|model| model.note_unsure(bead))
        {
            return;
        }
        let (bead, again_in) = (bead.to_string(), self.retry);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(again_in).await;
            this.update(cx, |this, cx| {
                let waiting = this
                    .model_in(session)
                    .is_some_and(|model| model.note_unsure(&bead));
                if waiting && this.up_in(session) {
                    this.run_in(session, vec![Effect::Bead { bead }], cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// What a read of the yard of the following `session` said of the
    /// writes that got no answer: those it took have what the window kept
    /// of them taken out ([`Footplate::taken_in`]), and each that it did
    /// not record says so on its card. Where the question was dealt with
    /// another way that card is open no more, so the window says that the
    /// words did not go ([`Footplate::kept_words_said`]).
    pub(crate) fn settled(
        &mut self,
        session: u64,
        not_recorded: Vec<(String, u64, Write)>,
        cx: &mut Context<Self>,
    ) {
        let (taken, mut not_sent) = match self.model_in(session) {
            Some(model) => (model.take_taken(), model.take_elsewhere()),
            None => (Vec::new(), Vec::new()),
        };
        for taken in taken {
            self.taken_in(session, taken, cx);
        }
        not_sent.extend(
            not_recorded
                .iter()
                .map(|(bead, ask, _)| (bead.clone(), *ask)),
        );
        for (bead, ask, write) in not_recorded {
            let at = (bead, ask);
            // No card asks for a value again that is wanted no more.
            let said = match session == self.session {
                true => self.refused.get(&at),
                false => (self.held.values())
                    .find(|held| held.session == session)
                    .and_then(|held| held.refused.get(&at)),
            };
            if said.is_none_or(|why| why != VALUE_CHANGED) {
                self.refused_in(session, at, write.not_taken().to_string(), cx);
            }
        }
        // A later queue read may close an ask another way after this card
        // said it was still open. That warning describes only the queue
        // read that made it: do not leave it under a decided card. Nor is one
        // to be answered again, or given a value.
        let warnings: Vec<(String, u64)> = if session == self.session {
            self.refused
                .iter()
                .filter(|(_, why)| is_of_waiting(why))
                .map(|(at, _)| at.clone())
                .collect()
        } else {
            self.held
                .values()
                .find(|held| held.session == session)
                .map(|held| {
                    held.refused
                        .iter()
                        .filter(|(_, why)| is_of_waiting(why))
                        .map(|(at, _)| at.clone())
                        .collect()
                })
                .unwrap_or_default()
        };
        for at in warnings {
            let still_open = self
                .model_in(session)
                .is_some_and(|model| model.listed_open(&at.0, at.1));
            if !still_open {
                if session == self.session {
                    self.refused.remove(&at);
                } else if let Some(held) = self.held.values_mut().find(|h| h.session == session) {
                    held.refused.remove(&at);
                }
            }
        }
        if session == self.session {
            self.kept_words_said(not_sent, cx);
        } else if !not_sent.is_empty()
            && let Some(yard) = self.yard_in(session)
        {
            self.typed_on.entry(yard).or_default().extend(not_sent);
        }
        cx.notify();
    }

    /// The yard of the following `session` took a write whose call got no
    /// answer: nothing is left to say of it, and what the window kept of
    /// it goes. The words that came back to the line (or to the ask's own
    /// words) are taken out again, as what was typed since stays; a note's
    /// files with them; and the value of a give, which only the card it was
    /// typed on ever held, is forgotten, never shown again.
    pub(crate) fn taken_in(&mut self, session: u64, taken: Taken, cx: &mut Context<Self>) {
        let at = (taken.bead.clone(), taken.ask);
        if session == self.session {
            self.refused.remove(&at);
        } else if let Some(held) = self.held.values_mut().find(|h| h.session == session) {
            held.refused.remove(&at);
        }
        // The yard has no words of an ask it put aside: they are with it since
        // its card gave way, and what was typed after them too.
        if taken.write == Write::Later {
            if let Some(yard) = self.yard_in(session) {
                self.put_aside_here(&yard, &at);
            }
        } else if !taken.words.is_empty() {
            self.words_gone(session, &at, &taken.words, cx);
        }
        match taken.write {
            Write::Note { files } => self.files_gone(session, &at, &files),
            Write::Give { .. }
                if session == self.session && self.secret_for.as_ref() == Some(&at) =>
            {
                self.forget_secret(cx)
            }
            _ => {}
        }
        cx.notify();
    }

    /// The yard called `yard` put aside the ask `at` as the person asked it to
    /// from here: it is no news to them there.
    fn put_aside_here(&mut self, yard: &str, at: &(String, u64)) {
        if let Some(typed_on) = self.typed_on.get_mut(yard) {
            typed_on.retain(|on| on != at);
        }
    }

    /// The words for the ask `at` of the following `session`, which came
    /// back to where they were typed when the call that carried them got
    /// no answer, are gone: the yard took them. They went back as any
    /// failure's do ([`Footplate::words_back`]): into the line of the yard
    /// that is open, whatever card it is on by now (the queue that says the
    /// yard took them also moves the ask on), or with the ask's own words
    /// of the open yard or of the held one. What follows them there, typed
    /// since, stays; words that were edited since stay as they are.
    fn words_gone(
        &mut self,
        session: u64,
        at: &(String, u64),
        words: &str,
        cx: &mut Context<Self>,
    ) {
        if session != self.session {
            let yard = self
                .held
                .iter()
                .find(|(_, held)| held.session == session)
                .map(|(yard, _)| yard.clone());
            if let Some(kept) = yard.and_then(|yard| self.kept_words.get_mut(&yard)) {
                gone_from(kept, at, words);
            }
            return;
        }
        // On its card in a letter or on its page, or kept with the ask: they
        // are there or in the line, never in both.
        if let Some(field) = (self.inline_cards.get(at)).and_then(|card| card.words.clone()) {
            let typed = field.read(cx).value().to_string();
            if let Some(rest) = draft::without_sent(typed.trim_start(), words) {
                return set_textarea_value(self.handle, &field, rest, cx);
            }
        }
        if gone_from(&mut self.ask_words, at, words) {
            return;
        }
        let typed = self.line.read(cx).value().to_string();
        if let Some(rest) = draft::without_sent(&typed, words) {
            self.set_line(rest, cx);
        }
    }

    /// The files that went with a note the yard took, by id, are gone from
    /// where they were put back.
    fn files_gone(&mut self, session: u64, at: &(String, u64), files: &[u64]) {
        let kept = if session == self.session {
            Some(&mut self.note_files)
        } else {
            let yard = self
                .held
                .iter()
                .find(|(_, held)| held.session == session)
                .map(|(yard, _)| yard.clone());
            yard.and_then(|yard| self.kept_note_files.get_mut(&yard))
        };
        if let Some(kept) = kept
            && let Some(attached) = kept.get_mut(at)
        {
            attached.retain(|file| !files.contains(&file.id));
            if attached.is_empty() {
                kept.remove(at);
            }
        }
    }

    /// A pairing approval's transient goes on its decided card: the QR
    /// screen in that sitting alone, instead of the notice line. The
    /// history unfolds to the card and the card opens, so the screen
    /// shows where the approval was. The transient drops again when the
    /// screen is left or the code runs out. An ask with no decided card
    /// keeps the notice line instead: the screen has no card to stand
    /// on.
    pub(crate) fn show_approval_pairing_in(
        &mut self,
        session: u64,
        bead: String,
        ask: u64,
        pairing: api::AskPairing,
        notice: model::Notice,
        cx: &mut Context<Self>,
    ) {
        // A result that arrives after its yard was switched away from is
        // no longer on the screen that authorized showing its transient.
        // Keep only the ordinary approval notice with that held yard.
        if session != self.session {
            return self.say_in(session, notice, cx);
        }
        let dealt = self
            .model_in(session)
            .is_some_and(|m| m.decided_detail(&bead, ask, &chrono::Utc).is_some());
        if !dealt {
            return self.say_in(session, notice, cx);
        }
        if pairing
            .expires
            .parse::<chrono::DateTime<chrono::Utc>>()
            .is_err()
        {
            self.approval_pairing = None;
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
            return self.notice_in(
                session,
                "the yard's pairing expiry could not be read; the code was not shown".into(),
                cx,
            );
        }
        let shown = ApprovalPairing::Shown {
            bead: bead.clone(),
            ask,
            pairing,
            ending: false,
            end_refused: String::new(),
        };
        self.approval_pairing = Some(shown);
        self.change_in(session, cx, |m| {
            let mut effects = m.show_decided(&bead, ask);
            effects.extend(m.select(Selected::Decided(bead.clone(), ask)));
            effects
        });
        self.row_to.set(true);
        self.schedule_approval_pairing_end_in(session, cx);
    }

    /// Drops a pairing approval's transient when its code runs out: the
    /// screen shows its ended state, with no code and no QR in it.
    /// Nothing waits where none is shown. A timer carries the card and
    /// expiry, never the code or QR; a sitting gone by then, or another's
    /// (left, ended, approved again), drops nothing.
    pub(crate) fn schedule_approval_pairing_end_in(
        &mut self,
        session: u64,
        cx: &mut Context<Self>,
    ) {
        if session != self.session {
            return;
        }
        let Some((bead, ask, expires, wait)) = self.approval_pairing.as_ref().and_then(|sitting| {
            let ApprovalPairing::Shown {
                bead, ask, pairing, ..
            } = sitting
            else {
                return None;
            };
            let expires = pairing.expires.clone();
            let wait = expires
                .parse::<chrono::DateTime<chrono::Utc>>()
                .ok()
                .map(|ends| ends.timestamp() - chrono::Utc::now().timestamp())
                .filter(|wait| *wait > 0)
                .map(|wait| wait as u64);
            Some((bead.clone(), *ask, expires, wait))
        }) else {
            return;
        };
        let Some(wait) = wait else {
            return self.expire_approval_pairing_in(session, &bead, ask, &expires, cx);
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(wait))
                .await;
            this.update(cx, |this, cx| {
                this.expire_approval_pairing_in(session, &bead, ask, &expires, cx);
            })
            .ok();
        })
        .detach();
    }

    /// The code the sitting's screen shows ran out: its transient drops
    /// and the screen shows the ended state. A sitting that is gone, or
    /// is another's, is left: only its own drops.
    pub(crate) fn expire_approval_pairing_in(
        &mut self,
        session: u64,
        bead: &str,
        ask: u64,
        expires: &str,
        cx: &mut Context<Self>,
    ) {
        if session != self.session {
            return;
        }
        let sitting = &mut self.approval_pairing;
        let own = matches!(
            sitting,
            Some(ApprovalPairing::Shown {
                bead: shown_bead,
                ask: shown_ask,
                pairing,
                ..
            }) if shown_bead.as_str() == bead
                && *shown_ask == ask
                && pairing.expires.as_str() == expires
        );
        if own {
            if let Some(ApprovalPairing::Shown {
                bead, ask, pairing, ..
            }) = sitting.take()
            {
                *sitting = Some(ApprovalPairing::Ended {
                    bead,
                    ask,
                    device: pairing.device,
                    user: pairing.user,
                    expired: true,
                });
            }
            self.selection
                .update(cx, |selection, cx| selection.clear(cx));
            cx.notify();
        }
    }

    /// Ends the pairing a pairing approval's screen shows: nothing is
    /// added, and the code is good for nothing then. The screen shows
    /// its ended state. A refusal stands as the screen's line, and the
    /// pairing is kept: the yard reads an approval's pairing back to no
    /// one, so ending again is the way. A call that ended without an
    /// answer is never said to have ended or not. Nothing is ended where
    /// none is shown, or while one is away.
    pub(crate) fn end_approval_pairing(&mut self, cx: &mut Context<Self>) {
        let away = match self.approval_pairing.as_mut() {
            Some(ApprovalPairing::Shown {
                ending,
                end_refused,
                ..
            }) if !*ending => {
                *ending = true;
                end_refused.clear();
                true
            }
            _ => false,
        };
        if !away {
            return;
        }
        cx.notify();
        // The ending is the yard's it was pressed in: what came of it is
        // that yard's, and is said there, wherever the window is by then.
        let session = self.session;
        self.ask_in(
            session,
            cx,
            |client, me| client.device_pair_close_self(me),
            move |this, ended, cx| {
                if session != this.session {
                    return;
                }
                let sitting = &mut this.approval_pairing;
                match ended {
                    // The secrets drop with the sitting: the ended
                    // state holds no code and no QR.
                    Ok(()) => {
                        if let Some(ApprovalPairing::Shown {
                            bead, ask, pairing, ..
                        }) = sitting.take()
                        {
                            *sitting = Some(ApprovalPairing::Ended {
                                bead,
                                ask,
                                device: pairing.device,
                                user: pairing.user,
                                expired: false,
                            });
                        }
                        this.selection
                            .update(cx, |selection, cx| selection.clear(cx));
                    }
                    Err(err) => {
                        if let Some(ApprovalPairing::Shown {
                            ending,
                            end_refused,
                            ..
                        }) = sitting
                        {
                            *ending = false;
                            *end_refused = model::approval_not_ended(&err);
                        }
                    }
                }
                cx.notify();
            },
        );
    }

    /// Files a teammate's removal: the run ask `user uninvite <user>` on
    /// a new bead, addressed to the yard's operator. What the window says
    /// afterwards is the yard's: the bead and the ask it filed on, or the
    /// refusal whole, on the pane's line. A call that ended without an
    /// answer is never said to be filed or not: the queue is read again,
    /// and the card says which. Nothing underway is filed twice.
    pub(crate) fn remove_teammate(&mut self, user: String, cx: &mut Context<Self>) {
        let session = self.session;
        if !self.removing.insert((session, user.clone())) {
            return;
        }
        cx.notify();
        // The filing is the yard's it was pressed in: what came of it is
        // that yard's, and is said there, wherever the window is by then.
        let call = user.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| client.uninvite_teammate(&call, me),
            move |this, filed, cx| {
                this.removing.remove(&(session, user.clone()));
                match filed {
                    Ok(filed) => {
                        let line = model::uninvited_line(&user, &filed);
                        this.done_in(session, line, cx);
                    }
                    Err(err) => {
                        let reread = model::filing_unknown(&err);
                        this.notice_in(session, model::not_filed(&err), cx);
                        if reread {
                            this.run_in(session, vec![Effect::Asks(Width::Open)], cx);
                        }
                    }
                }
            },
        );
    }

    /// Opens a pairing for the device the pane's field names, for the
    /// window's own user: the terminal's `yardr user device pair` in the
    /// window. The opening answers the code and its expiry; the state is
    /// read for the QR string, and the pane shows all three. A refusal,
    /// a second opening while one lives or a name the yard will not
    /// pair, stands as the pane's line. A call that ended without an
    /// answer is never said to be open or not: the state is read again,
    /// and the pane says which. Nothing is opened where the pane is not
    /// offered, while one is away, or with no name typed.
    pub(crate) fn open_phone_pairing(&mut self, cx: &mut Context<Self>) {
        let session = self.session;
        if self.pairing_opening || self.pairing_ending {
            return;
        }
        let offered = self
            .model
            .as_ref()
            .is_some_and(|m| m.pair_offered() && !m.pairing_too_old() && m.pairing().is_none());
        if !offered {
            return;
        }
        let name = self.device_name.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        self.pairing_opening = true;
        cx.notify();
        // The opening is the yard's it was pressed in: what came of it is
        // that yard's, and is said there, wherever the window is by then.
        self.ask_in(
            session,
            cx,
            move |client, me| client.device_pair_open(me, &name, me),
            move |this, opened, cx| {
                this.pairing_opening = false;
                match opened {
                    Ok(pairing) => {
                        set_input_value(this.handle, &this.device_name, String::new(), cx);
                        this.change_in(session, cx, |m| m.pairing_opened(pairing));
                        this.schedule_pairing_end_in(session, cx);
                    }
                    Err(err) => {
                        this.change_in(session, cx, |m| m.pairing_open_failed(&err));
                    }
                }
            },
        );
    }

    /// Ends the yard's open pairing: nothing is added, and the code is
    /// good for nothing then. The pane offers Open again. A refusal
    /// stands as the pane's line. A call that ended without an answer is
    /// never said to be ended or not: the state is read again, and the
    /// pane says which. Nothing is ended where none is open, or while
    /// one is away.
    pub(crate) fn close_phone_pairing(&mut self, cx: &mut Context<Self>) {
        let session = self.session;
        if self.pairing_opening || self.pairing_ending {
            return;
        }
        let open = self
            .model
            .as_ref()
            .is_some_and(|m| m.pair_offered() && m.pairing().is_some());
        if !open {
            return;
        }
        self.pairing_ending = true;
        cx.notify();
        // The ending is the yard's it was pressed in, as an opening is.
        self.ask_in(
            session,
            cx,
            |client, me| client.device_pair_close(me),
            move |this, ended, cx| {
                this.pairing_ending = false;
                match ended {
                    Ok(()) => {
                        this.change_in(session, cx, |m| {
                            m.pairing_closed();
                            Vec::new()
                        });
                    }
                    Err(err) => {
                        this.change_in(session, cx, |m| m.pairing_close_failed(&err));
                    }
                }
            },
        );
    }

    /// Opens the Change of a card the yard took by default: its options to
    /// pick again, the standing pick chosen ([`Model::open_change`]).
    pub(crate) fn open_change(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.open_change(&bead, ask);
            Vec::new()
        });
    }

    /// Enter on a card: the pick with the line's words in the one answer,
    /// or the words alone. Enter with nothing chosen and a recommendation
    /// picks the recommended option.
    pub(crate) fn decide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Answers on a card are held as a conversation's sends are.
        if self.reconnecting() {
            return;
        }
        // On a parked bead's card Enter makes the move its button names.
        if let Some(bead) = self.waiting_card() {
            return self.make_picked_move(bead, cx);
        }
        let Some((bead, ask)) = self.card() else {
            return;
        };
        if self.card_held() || self.no_longer_aside(&bead, ask) {
            return;
        }
        // A card with a write out, or not known to have reached the yard,
        // offers no second one: the words stay in the line, and the card
        // says what it waits for.
        if self.write_sending(&bead, ask).is_some() {
            return;
        }
        // On a card the yard took by default Enter opens Change, as its
        // button does; what it sends after is the pick chosen there.
        if self
            .model
            .as_ref()
            .and_then(|m| m.decided_detail(&bead, ask, &chrono::Utc))
            .is_some_and(|d| !d.taken_line.is_empty() && !d.changing)
        {
            return self.open_change(bead, ask, cx);
        }
        // A secret ask has its own field and its own call, and no words.
        if self.giving().is_some() {
            return self.give(window, cx);
        }
        // A decline asked for words: they go now.
        if self.declines(&bead, ask) {
            let words = self.line.read(cx).value().trim().to_string();
            if words.is_empty() {
                return self.notice("decline needs words: why you will not decide it".into(), cx);
            }
            if !self.card_files(&bead, ask).is_empty() {
                return self.notice("a decline carries no file: remove it, then send".into(), cx);
            }
            return self.send_decline(bead, ask, words, cx);
        }
        let words = self.line.read(cx).value().to_string();
        let action = self
            .model
            .as_ref()
            .and_then(|m| m.answer_action(&bead, ask, &words));
        // A file attached to the card's note goes with words alone: an
        // answer carries none, and where the words go nowhere as a note,
        // the file stays until it is removed.
        if !self.card_files(&bead, ask).is_empty() {
            return match action {
                Some(AnswerAction::Note { words }) => {
                    match draft::note_unsendable(&words, self.card_files(&bead, ask)) {
                        Some(why) => self.notice(why, cx),
                        None => self.send_note(bead, ask, words, cx),
                    }
                }
                Some(AnswerAction::Answer { .. } | AnswerAction::Picks { .. }) => {
                    self.notice("an answer carries no file: remove it, then send".into(), cx)
                }
                None => match draft::note_unsendable(&words, self.card_files(&bead, ask)) {
                    Some(why) => self.notice(why, cx),
                    None => self.notice(
                        "words alone go nowhere on this ask: remove the file, then send".into(),
                        cx,
                    ),
                },
            };
        }
        // A pick that needs words waits for them, and stays picked.
        if let Some(label) = self
            .model
            .as_ref()
            .and_then(|m| m.words_wanted(&bead, ask, &words))
        {
            return self.notice(words_wanted(&label, "in the line"), cx);
        }
        match action {
            // Option 0 is the words that answer an ask with no options:
            // no pick.
            Some(AnswerAction::Answer { option, words }) => {
                let picks = (option != 0).then_some(option).into_iter().collect();
                self.send_answer(bead, ask, picks, words, cx);
            }
            Some(AnswerAction::Picks { picks, words }) => {
                self.send_answer(bead, ask, picks, words, cx);
            }
            Some(AnswerAction::Note { words }) => self.send_note(bead, ask, words, cx),
            None => {}
        }
    }

    /// Picks an option with words alongside, or every box ticked of an ask
    /// that takes several (`picks`, none for words alone): the ask moves to
    /// "Decided" at once, and the queue and the bead are read again for what the yard
    /// says. What the yard refuses is back in the line, with its words,
    /// and why is on the card. A mapping pick writes a user's identity, so
    /// it passes the weighty gate like any other weighty approval: the
    /// Mac's unlock where one is offered, the ask's number typed back
    /// where none is, and `weighed` with the pick. Words alone, later and
    /// decline stay ungated.
    pub(crate) fn send_answer(
        &mut self,
        bead: String,
        ask: u64,
        picks: Vec<u64>,
        words: String,
        cx: &mut Context<Self>,
    ) {
        // What ⌘Z opens again.
        if let Some(model) = self.model.as_mut() {
            model.last_answered = Some((bead.clone(), ask));
        }
        // A pick on a mapping ask writes by definition, and one on a card
        // with follow-ons runs their commands; words alone write nothing
        // and go straight. The follow-ons are counted as the card draws
        // them at the press: what the pick says it showed.
        let shown = match picks.is_empty() {
            true => 0,
            false => self.follows_drawn(&bead, ask),
        };
        let gated = !picks.is_empty()
            && self.model.as_ref().is_some_and(|m| {
                shown > 0 || m.identity(&bead, ask).is_some() || !m.weight(&bead, ask).is_empty()
            });
        // The yard the pick was pressed in: what came of it is that
        // yard's, and is said there, wherever the window is by then. Its words
        // are the line's in Decide alone.
        let (yard, lined, session) = (self.yard.clone(), self.card().is_some(), self.session);
        if !gated {
            return self.send_answer_in(
                session, bead, ask, picks, words, false, shown, yard, lined, cx,
            );
        }
        match self.card_approval(&bead, ask) {
            Approval::Direct => self.send_answer_in(
                session, bead, ask, picks, words, false, shown, yard, lined, cx,
            ),
            // The number field holds the ask's number or the pick sends
            // nothing: the card stays as it is, and says so.
            Approval::TypeBack => {
                if !self.typeback_ok(&bead, ask, cx) {
                    return self.notice(typeback_mismatch(ask), cx);
                }
                self.clear_typeback(&bead, ask, cx);
                self.send_answer_in(
                    session, bead, ask, picks, words, true, shown, yard, lined, cx,
                );
            }
            // The Mac's unlock first: its cancel sends nothing, and the
            // words stay in the line for another try. Nowhere is no card
            // an answer sends from: `AnswerAsk` serves every window.
            Approval::Unlock => {
                let reason = self.mapping_reason(&bead, ask);
                let (asked, open) = (self.asked_still(&bead, ask), self.asks_still(&bead, ask));
                let of = Some((bead.clone(), ask));
                self.unlock_then(
                    session,
                    of,
                    reason,
                    cx,
                    move |this, session, cx| {
                        // The words wait with the ask, for the decline or for
                        // the day it comes back.
                        if this.turned_from(session, &bead, ask, asked)
                            || this.put_aside_since(session, &bead, ask, open)
                        {
                            return;
                        }
                        this.send_answer_in(
                            session, bead, ask, picks, words, true, shown, yard, lined, cx,
                        )
                    },
                    move |_, _, _| {},
                );
            }
            Approval::Nowhere => {}
        }
    }

    /// What the Mac's unlock shows with its prompt for a gated pick: who
    /// a mapping pick says the sender is, or the follow-on commands a pick
    /// may run, and in which yard. Never empty: the call throws on an
    /// empty reason.
    fn mapping_reason(&self, bead: &str, ask: u64) -> String {
        let Some(model) = self.model.as_ref() else {
            return unlock::approve_reason("", &self.yard);
        };
        let what = match model.identity(bead, ask) {
            Some(id) => format!("who {} in {} is", id.sender, id.source),
            None if model.follows(bead, ask).is_empty() => format!("ask {ask} on {bead}"),
            None => model
                .follows(bead, ask)
                .iter()
                .map(|f| model::plain(&f.line()))
                .collect::<Vec<_>>()
                .join("; "),
        };
        unlock::approve_reason(&what, &self.yard)
    }

    /// Picks an option of the following `session` with words alongside.
    /// `weighed` goes where the person passed the Mac's unlock for a
    /// weighty mapping pick, or typed its number back where no unlock is
    /// offered. `shown` is how many follow-ons the card drew when the pick
    /// was pressed. `yard` is where it was pressed, and `lined` whether that
    /// was in Decide, whose line had the words: what the yard refuses is back
    /// there.
    #[allow(clippy::too_many_arguments)]
    fn send_answer_in(
        &mut self,
        session: u64,
        bead: String,
        ask: u64,
        picks: Vec<u64>,
        words: String,
        weighed: bool,
        shown: usize,
        yard: String,
        lined: bool,
        cx: &mut Context<Self>,
    ) {
        // The line is cleared only where this yard is still open and this ask's
        // Decide card owns the line: an inline pick in a conversation leaves
        // the conversation's composer draft untouched.
        if session == self.session {
            if lined && self.card().as_ref() == Some(&(bead.clone(), ask)) {
                self.set_line(String::new(), cx);
                self.keys_from_line(cx);
            }
            if lined {
                self.ask_words.remove(&(bead.clone(), ask));
            }
            self.notice(String::new(), cx);
            self.refused.remove(&(bead.clone(), ask));
        } else {
            let Some(held) = self.held.values_mut().find(|h| h.session == session) else {
                return;
            };
            held.refused.remove(&(bead.clone(), ask));
            self.notice_in(session, String::new(), cx);
        }
        let (call_bead, call_words, call_picks) = (bead.clone(), words.clone(), picks.clone());
        let identity = self.yard_identity(&yard);
        let from = self.filed_here(session, &bead, ask);
        // Keep every pick: after a lost reply, the queue must distinguish
        // this answer from one that shares only its first pick.
        let option = picks.first().copied().unwrap_or(0);
        let write = Write::Answer {
            option,
            picks: picks.clone(),
        };
        // The card says the answer is with the yard, and takes no second
        // write, until the yard says what came of it.
        self.write_out_in(session, &(bead.clone(), ask), write.clone(), cx);
        self.ask_in(
            session,
            cx,
            move |client, me| {
                client.answer_ask(&call_bead, ask, &call_picks, &call_words, me, weighed, shown)
            },
            move |this, answered, cx| match answered {
                // The yard it was answered in has it, wherever the window
                // is by now.
                Ok(()) => {
                    // A card in a letter or on its page kept its words while
                    // they were sent, for a yard that would refuse them.
                    if !lined && !words.is_empty() {
                        this.words_gone(session, &(bead.clone(), ask), &words, cx);
                    }
                    this.change_in(session, cx, |m| m.picked(&bead, ask, &picks, &words));
                    this.schedule_return_in(session, cx);
                    let said = (this.model_in(session))
                        .map_or_else(String::new, |m| m.answered_line(&bead, ask, &picks));
                    this.answered_in(session, from, (bead, ask), model::Notice::done(said), cx);
                }
                Err(err) => {
                    let Some(yard) = this.written_in(session, &yard, &identity) else {
                        return this.notice(
                            format!(
                                "not answered in {yard}: that yard entry was removed or changed, so its words were not restored"
                            ),
                            cx,
                        );
                    };
                    // The words are back in the line as they are for any
                    // failure; where the call got no answer they stay while
                    // the queue is read, and go again if it says the yard
                    // took them.
                    let at = (bead, ask);
                    let lost = model::answer_lost(&err);
                    // A pick on an ask that names a default may be stale:
                    // the yard took it, or the bead closed, since the card
                    // was drawn. Its card is read again and drawn as the
                    // yard has it. Only where the yard said no: a pick that
                    // never reached it stands with its words, or the next
                    // Return would give another answer than the one picked.
                    let said_no = matches!(err, api::Error::Refused { .. })
                        && !err.edge_link()
                        && !err.too_large();
                    if said_no {
                        this.change_in(session, cx, |m| m.write_refused(&at.0, at.1));
                    }
                    // The inline field still holds its words, or they are
                    // kept with the ask. A refusal must never put them in
                    // the conversation composer.
                    if lined && !words.is_empty() {
                        this.words_back(&yard, at.clone(), words.clone(), cx);
                    }
                    let why = format!("not answered: {err}");
                    this.write_failed_in(session, at, write, lost, words, why, cx);
                }
            },
        );
    }

    /// Words with no option chosen go as a plain note, with the card's
    /// files; the ask stays open. What the yard refuses is back in the
    /// line with its files, and the file that kept it is marked. While the
    /// call is out the card says the note is with the yard; one that ended
    /// with no answer waits while the bead is read for the note, which only
    /// its notes say ([`Model::settle_notes`]): the words and files come
    /// back as for a refusal and stay, never sent again of themselves, and
    /// go again where the bead has the note.
    pub(crate) fn send_note(
        &mut self,
        bead: String,
        ask: u64,
        words: String,
        cx: &mut Context<Self>,
    ) {
        let at = (bead.clone(), ask);
        let files = self.note_files.remove(&at).unwrap_or_default();
        self.set_line(String::new(), cx);
        self.ask_words.remove(&at);
        self.refused.remove(&at);
        self.notice(String::new(), cx);
        let (call_bead, call_words) = (bead.clone(), words.clone());
        let (yard, session) = (self.yard.clone(), self.session);
        let identity = self.yard_identity(&yard);
        let attached: Vec<u64> = files.iter().map(|file| file.id).collect();
        self.write_out_in(
            session,
            &at,
            Write::Note {
                files: attached.clone(),
            },
            cx,
        );
        self.ask_through(
            cx,
            move |client, me| match post_note(client, me, &call_bead, &call_words, &files) {
                Ok(()) => Ok(()),
                Err((at, why, lost)) => Err(UnsentNote {
                    words: call_words,
                    files,
                    at,
                    why,
                    lost,
                }),
            },
            move |this, noted, cx| match noted {
                Ok(()) => {
                    // The note arrives as a `noted` event, which reads the
                    // queue and the bead again.
                    this.write_over_in(session, &(bead, ask), cx);
                }
                Err(unsent) => {
                    let Some(yard) = this.written_in(session, &yard, &identity) else {
                        return this.notice(
                            format!(
                                "not noted in {yard}: that yard entry was removed or changed, so its words were not restored"
                            ),
                            cx,
                        );
                    };
                    let write = Write::Note { files: attached };
                    this.note_back(session, &yard, (bead, ask), write, unsent, cx)
                }
            },
        );
    }

    /// The files attached to the ask's note, in the order they came.
    pub(crate) fn card_files(&self, bead: &str, ask: u64) -> &[Attachment] {
        self.note_files
            .get(&(bead.to_string(), ask))
            .map_or(&[], Vec::as_slice)
    }

    /// Words for the ask `at` of `yard` that the yard did not take are
    /// back with what was typed since, and their files before what was
    /// attached since, the file that kept them marked: where
    /// [`Footplate::words_back`] puts an answer's. A note whose
    /// call got no answer has them back the same, and the card waits for
    /// what the bead says of it ([`Footplate::write_lost_in`]) where a
    /// refusal says why, as `notice`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn note_back(
        &mut self,
        session: u64,
        yard: &str,
        at: (String, u64),
        write: Write,
        unsent: UnsentNote,
        cx: &mut Context<Self>,
    ) {
        let kept = match yard == self.yard {
            true => &mut self.note_files,
            false => self.kept_note_files.entry(yard.to_string()).or_default(),
        };
        let files = kept.entry(at.clone()).or_default();
        let mut back = unsent.files;
        back.append(files);
        *files = back;
        if let Some(id) = unsent.at {
            for file in files.iter_mut().filter(|a| a.id == id) {
                file.refused = Some(unsent.why.clone());
            }
        }
        let words = unsent.words.clone();
        let in_line = self.words_back(yard, at.clone(), unsent.words, cx);
        if unsent.lost {
            return self.write_lost_in(session, at, write, words, cx);
        }
        self.write_over_in(session, &at, cx);
        match in_line {
            true => self.notice(format!("not noted: {}", unsent.why), cx),
            false => self.notice(format!("not noted in {yard}: {}", unsent.why), cx),
        }
    }

    /// Puts the ask aside with `x`: it leaves the list and returns as the
    /// yard says. While the call is out the card says so; one that ended
    /// with no answer waits while the queue is read, and the card ends as
    /// put aside or says the yard still lists it open
    /// ([`Footplate::write_lost_in`]). The words typed on the card do not go
    /// with it: they stay with the ask, for the day it comes back, and are
    /// back in the line where it was not put aside. A decline that was begun
    /// stays one: its words answer nothing then either. A row's menu puts aside
    /// what is not open: the line has the open card's words then, and keeps
    /// them.
    pub(crate) fn send_later(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        // Held with the card's answers: the words stay where they are.
        if self.reconnecting() {
            return;
        }
        let at = (bead.clone(), ask);
        let mut words = String::new();
        if self.open_ask().as_ref() == Some(&at) {
            words = self.line.read(cx).value().trim().to_string();
            self.set_line(String::new(), cx);
            self.keys_from_line(cx);
            self.ask_words.remove(&at);
        }
        self.refused.remove(&at);
        self.notice(String::new(), cx);
        let call_bead = bead.clone();
        let (yard, session) = (self.yard.clone(), self.session);
        let identity = self.yard_identity(&yard);
        let from = self.filed_here(session, &bead, ask);
        self.write_out_in(session, &at, Write::Later, cx);
        self.ask_through(
            cx,
            move |client, me| client.defer_ask(&call_bead, ask, me),
            move |this, deferred, cx| match deferred {
                Ok(()) => {
                    this.change_in(session, cx, |m| m.deferred(&bead, ask));
                    // The words stay with the ask now that it is put aside,
                    // in a yard that was opened anew meanwhile too.
                    if let Some(yard) = this.written_in(session, &yard, &identity) {
                        this.put_aside_here(&yard, &at);
                        if !words.is_empty() {
                            this.words_back(&yard, at.clone(), words, cx);
                        }
                    }
                    this.schedule_return_in(session, cx);
                    let said = model::Notice::done("Put aside".to_string());
                    this.answered_in(session, from, (bead, ask), said, cx);
                }
                Err(err) => {
                    // Words are put back only into the yard they were
                    // typed in.
                    let yard = this.written_in(session, &yard, &identity);
                    let words = match yard {
                        Some(_) => words,
                        None => String::new(),
                    };
                    if let Some(yard) = yard.filter(|_| !words.is_empty()) {
                        this.words_back(&yard, at.clone(), words.clone(), cx);
                    }
                    if model::answer_lost(&err) {
                        return this.write_lost_in(session, at, Write::Later, words, cx);
                    }
                    this.write_over_in(session, &at, cx);
                    this.notice_in(session, format!("not put aside: {err}"), cx);
                }
            },
        );
    }

    /// Declines the ask with words: not a pick and not "you decide". While
    /// the call is out the card says so; one that ended with no answer
    /// waits while the queue is read, the words back in the line and sent
    /// again by nobody, and the card ends as declined or says the yard
    /// still lists it open ([`Footplate::write_lost_in`]).
    pub(crate) fn send_decline(
        &mut self,
        bead: String,
        ask: u64,
        words: String,
        cx: &mut Context<Self>,
    ) {
        // Held with the card's answers.
        if self.reconnecting() {
            return;
        }
        let at = (bead.clone(), ask);
        self.set_line(String::new(), cx);
        self.keys_from_line(cx);
        self.ask_words.remove(&at);
        self.refused.remove(&at);
        // It is a decline until the queue says that it went, wherever the
        // window is by then: with it forgotten the words that come back would
        // go with the recommended answer, and a command would offer its
        // approval again.
        if let Some(model) = self.model.as_mut() {
            model.begin_decline(&bead, ask);
        }
        self.notice(String::new(), cx);
        let (call_bead, call_words) = (bead.clone(), words.clone());
        let (yard, session) = (self.yard.clone(), self.session);
        let identity = self.yard_identity(&yard);
        let from = self.filed_here(session, &bead, ask);
        self.write_out_in(session, &at, Write::Decline, cx);
        self.ask_through(
            cx,
            move |client, me| client.decline_ask(&call_bead, ask, &call_words, me),
            move |this, declined, cx| match declined {
                Ok(()) => {
                    this.change_in(session, cx, |m| m.declined(&bead, ask, &words));
                    this.schedule_return_in(session, cx);
                    let said = model::Notice::done("Declined".to_string());
                    this.answered_in(session, from, (bead, ask), said, cx);
                }
                Err(err) => {
                    let Some(yard) = this.written_in(session, &yard, &identity) else {
                        return this.notice(
                            format!(
                                "not declined in {yard}: that yard entry was removed or changed, so its words were not restored"
                            ),
                            cx,
                        );
                    };
                    let in_line = this.words_back(&yard, at.clone(), words.clone(), cx);
                    if model::answer_lost(&err) {
                        return this.write_lost_in(session, at, Write::Decline, words, cx);
                    }
                    this.write_over_in(session, &at, cx);
                    match in_line {
                        true => this.notice(format!("not declined: {err}"), cx),
                        false => this.notice(format!("not declined in {yard}: {err}"), cx),
                    }
                }
            },
        );
    }

    /// Whether a card that ran out can be asked for again now.
    pub(crate) fn asks_again(&self, bead: &str, ask: u64) -> bool {
        self.ran_out(bead, ask)
            && self.asked_still(bead, ask)
            && !self.declines(bead, ask)
            && self.write_sending(bead, ask).is_none()
            && self.client.is_some()
            && !self.reconnecting()
    }

    /// Asks for a new card in place of one that ran out: it is declined with
    /// [`ASK_AGAIN_WORDS`], which its asker reads. Only by a press, since a
    /// decline is the person's own word to the yard. What was typed for a
    /// decline of it is not sent, and stays with the ask.
    pub(crate) fn ask_again(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        if self.cards_covered() || self.form_over() || !self.asks_again(&bead, ask) {
            return;
        }
        let at = (bead.clone(), ask);
        self.refused.remove(&at);
        self.notice(String::new(), cx);
        let (call_bead, session) = (bead.clone(), self.session);
        let from = self.filed_here(session, &bead, ask);
        self.write_out_in(session, &at, Write::Decline, cx);
        self.ask_through(
            cx,
            move |client, me| client.decline_ask(&call_bead, ask, ASK_AGAIN_WORDS, me),
            move |this, declined, cx| match declined {
                Ok(()) => {
                    this.change_in(session, cx, |m| m.declined(&bead, ask, ASK_AGAIN_WORDS));
                    this.schedule_return_in(session, cx);
                    let said = model::Notice::done("Asked again".to_string());
                    this.answered_in(session, from, (bead, ask), said, cx);
                }
                Err(err) => {
                    let lost = model::answer_lost(&err);
                    let refusal = format!("not asked again: {err}");
                    let none = String::new();
                    this.write_failed_in(session, at, Write::Decline, lost, none, refusal, cx);
                }
            },
        );
    }

    /// Puts the open card's current ask aside: the `x` key and the Later
    /// button. What is typed stays with the ask and is not sent: only an open
    /// ask, never one dealt with, nor one that ran out, which would come back
    /// as dead as it went.
    pub(crate) fn later_now(&mut self, cx: &mut Context<Self>) {
        let current = self.model.as_ref().and_then(|m| m.current_ask());
        if let Some((bead, ask)) = current
            && !self.card_held()
            && self.write_sending(&bead, ask).is_none()
            && !self.ran_out(&bead, ask)
        {
            self.send_later(bead, ask, cx);
        }
    }

    /// ⌘Z where no sheet has an undo of its own. While a notice offers
    /// Undo this is it: the notice is a second door to the same undo, and
    /// words Esc cleared come back by either. Else it opens the last ask
    /// this window answered again.
    pub(crate) fn answer_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let undo = self
            .model
            .as_ref()
            .is_some_and(|m| matches!(m.notice.act, Some(NoticeAct::Undo(_))));
        if undo {
            return self.press_notice_act(window, cx);
        }
        let Some((bead, ask)) = self.model.as_ref().and_then(|m| m.last_answered.clone()) else {
            return;
        };
        // Until the history that was read holds it the menu's row is dim,
        // and the key does as little.
        if !(self.model.as_ref()).is_some_and(|m| m.last_answer_held()) {
            return;
        }
        self.open_answer(bead, ask, window, cx);
    }

    /// Opens an ask that was dealt with, as the history opens one, where it
    /// can be picked again (a newer pick replaces the older). The yard
    /// reopens no answered ask, so the card stands read-only with its
    /// options, in the Answered section. An ask the history does not hold
    /// yet is opened when a read of the whole queue brings it.
    pub(crate) fn open_answer(
        &mut self,
        bead: String,
        ask: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.is_none() {
            return;
        }
        if !self.answer_known(&bead, ask) {
            let stamp = self.stamp_in(self.session);
            self.answer_wanted = Some(AnswerWanted {
                session: self.session,
                stamp,
                bead,
                ask,
                from: (self.mode(), self.sheet_open()),
            });
            return;
        }
        self.answer_wanted = None;
        // An approval from a conversation opens its history in Decide too,
        // and one under a sheet shuts it.
        self.set_mode(Mode::Decisions, window, cx);
        // A look at what was put aside is under Put Aside, where it waits.
        let aside = (self.model.as_ref())
            .and_then(|m| m.decided_detail(&bead, ask, &chrono::Local))
            .is_some_and(|d| d.state == "put aside");
        self.decide_section = match aside {
            true => super::decide::DecideSection::Aside,
            false => super::decide::DecideSection::Answered,
        };
        self.row_to.set(true);
        self.change(cx, |m| {
            let mut effects = Vec::new();
            if !m.decided_expanded() {
                effects.extend(m.toggle_decided());
            }
            effects.extend(m.select(Selected::Decided(bead, ask)));
            effects
        });
        self.card_opened();
    }

    /// Whether the history holds the ask.
    fn answer_known(&self, bead: &str, ask: u64) -> bool {
        self.model.as_ref().is_some_and(|m| {
            m.decided_rows()
                .iter()
                .any(|a| a.bead == bead && a.ask == ask)
        })
    }

    /// A read of the whole queue of the yard of the following `session`,
    /// stamped `stamp`, is in: an answered ask asked for before it is opened
    /// now. A person who went to another place meanwhile is not taken from
    /// it. An ask the read does not hold is let go of where the read was
    /// made after it was asked for; an older read may have been made before
    /// that answer, so the next is waited for.
    pub(crate) fn open_wanted_in(&mut self, session: u64, stamp: u64, cx: &mut Context<Self>) {
        let Some(wanted) = self.answer_wanted.take_if(|w| w.session == session) else {
            return;
        };
        if session != self.session || wanted.from != (self.mode(), self.sheet_open()) {
            return;
        }
        if !self.answer_known(&wanted.bead, wanted.ask) {
            self.answer_wanted = (stamp < wanted.stamp).then_some(wanted);
            return;
        }
        let (view, handle) = (cx.entity().downgrade(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                view.update(cx, |this, cx| {
                    this.open_answer(wanted.bead, wanted.ask, window, cx);
                    // It opens as the read comes in, whatever is pressed then.
                    this.card_shows(cx);
                })
            });
        });
    }

    /// `typed` was being written on the ask `at` when it was dealt with
    /// elsewhere. It is kept with the ask: the notice says so and leads
    /// there, for which the history is read where it lacks the ask. What became
    /// of the words of a write that is not settled yet is not known: they are
    /// told of once it is ([`Footplate::settled`]). Says whether there was
    /// anything to tell.
    pub(crate) fn words_left(
        &mut self,
        at: &(String, u64),
        typed: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(model) = self.model.as_ref() else {
            return false;
        };
        if typed.trim().is_empty() || model.asks_still(&at.0, at.1) || model.unsettled(&at.0, at.1)
        {
            return false;
        }
        let show = NoticeAct::Show(model::Show::Answer {
            bead: at.0.clone(),
            ask: at.1,
        });
        self.say_in(
            self.session,
            model::Notice::done(WORDS_KEPT.to_string()).with(show),
            cx,
        );
        // A yard that is away is asked for nothing: it is read when it is
        // back.
        if !self.answer_known(&at.0, at.1) && self.down.is_none() {
            self.run(vec![Effect::Asks(Width::Whole)], cx);
        }
        // Said now, it is not said again where it waited to be.
        if let Some(typed_on) = self.typed_on.get_mut(&self.yard) {
            typed_on.retain(|on| on != at);
        }
        true
    }

    /// Says of each ask of `at` that was dealt with another way, and has words
    /// kept with it, where they are ([`Footplate::words_left`]). For what
    /// became of an ask while nothing could be said of it: a write of it was
    /// with the yard as its card gave way, or another yard was shown. Each has
    /// a notice of its own, which leads to it: the others wait for that to go.
    pub(crate) fn kept_words_said(&mut self, at: Vec<(String, u64)>, cx: &mut Context<Self>) {
        let mut at = at.into_iter();
        while let Some(on) = at.next() {
            let kept = self.ask_words.get(&on).cloned().unwrap_or_default();
            if self.words_left(&on, &kept, cx) {
                let typed_on = self.typed_on.entry(self.yard.clone()).or_default();
                typed_on.extend(at.filter(|other| *other != on));
                break;
            }
        }
    }

    /// Says what became of the words that were typed in the yard that shows
    /// before it was left or opened anew. What the yard had to say meanwhile
    /// stands first, since nobody saw it: this waits until that is gone. A yard
    /// that is away is read again before, which says how the questions stand.
    pub(crate) fn sync_typed_on(&mut self, cx: &mut Context<Self>) {
        let quiet = self
            .model
            .as_ref()
            .is_some_and(|m| m.notice.text.is_empty());
        if self.down.is_none()
            && quiet
            && let Some(typed_on) = self.typed_on.remove(&self.yard)
        {
            self.kept_words_said(typed_on, cx);
        }
    }

    /// The asks the person can be typing on: the open card's, and those with
    /// a card of their own in the conversation or on the page that shows.
    pub(crate) fn asks_on_screen(&self) -> Vec<(String, u64)> {
        let inline = self.inline_cards.keys().cloned();
        self.open_ask().into_iter().chain(inline).collect()
    }

    /// The card the words in the line belong to: the open ask, in view or
    /// under a sheet, or a parked bead's moves, whose words are kept under
    /// ask 0.
    fn words_card(&self) -> Option<(String, u64)> {
        let model = self.model.as_ref()?;
        match model.selected()? {
            Selected::Waiting(bead) => Some((bead.clone(), 0)),
            Selected::Bead(bead) if model.has_moves(bead) => Some((bead.clone(), 0)),
            _ => self.open_ask(),
        }
    }

    /// Puts back the words Esc cleared from the card of `ask`: in the line
    /// where that card is still the open one, before what was typed there
    /// since, and else with the card, for when it is opened again. No other
    /// card is opened for it.
    pub(crate) fn draft_back(
        &mut self,
        bead: String,
        ask: u64,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = (bead, ask);
        if self.words_card().as_ref() == Some(&at) {
            let all = draft::rejoin(text, self.line.read(cx).value().to_string());
            self.set_line_in_window(all, Some(window), cx);
        } else {
            let since = self.ask_words.remove(&at).unwrap_or_default();
            self.ask_words.insert(at, draft::rejoin(text, since));
        }
        cx.notify();
    }

    /// A number key chooses an option of the open card.
    pub(crate) fn pick(&mut self, option: u64, cx: &mut Context<Self>) {
        // On a parked bead's card the number is a move's place.
        if let Some(bead) = self.waiting_card() {
            let folded = (self.model.as_ref()).is_some_and(|m| m.moves_folded(&bead));
            self.change(cx, |m| {
                m.choose_move(&bead, option);
                Vec::new()
            });
            // Where no foot is pinned, the moves stand at the card's end. A
            // number that is no move's leads nowhere.
            let picked = |m: &Model| m.picked_move(&bead).is_some();
            if folded || self.model.as_ref().is_some_and(picked) {
                self.show_answer_row();
            }
            return;
        }
        let Some((bead, ask)) = self.card() else {
            return;
        };
        self.change(cx, |m| {
            m.choose(&bead, ask, option);
            Vec::new()
        });
    }

    /// The arrows choose an option of the open card, around the ends.
    pub(crate) fn choice(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.going.is_some() {
            return self.step_go_to(by, cx);
        }
        // In the switcher's list the arrows move among the yards, and stop
        // at its ends.
        if let Some(at) = self.switching {
            return self.step_switcher(at, by, cx);
        }
        // In All Yards they walk its beads.
        if self.all_yards_shown() {
            return self.step_all_yards(by, cx);
        }
        // On the Yard view's Routing the arrows walk the stage's routes, and
        // on Depots its depots.
        if self.routes_walked() || self.depots_shown() {
            return self.step_rows(by, cx);
        }
        // On the Pages sheet the arrows walk the list of pages.
        if self.pages_shown() {
            return self.step_pages(by, cx);
        }
        // In Decide the arrows open the next card and the one before it,
        // from anywhere in a long card: they never scroll inside it.
        if self.decide_steps() {
            return self.step_decide(by, cx);
        }
        // On a parked bead's card the arrows move the pick among its moves.
        if let Some(bead) = self.waiting_card() {
            self.change(cx, |m| {
                m.step_move(&bead, by);
                Vec::new()
            });
            self.show_answer_row();
            return;
        }
        let Some((bead, ask)) = self.card() else {
            return;
        };
        self.change(cx, |m| {
            m.move_choice(&bead, ask, by);
            Vec::new()
        });
    }

    /// Decline asks for words and sends them: not a pick and not
    /// "you decide". With words already typed, and in view, they go at once;
    /// else the next Enter sends what is typed, and esc leaves it.
    pub(crate) fn decline(&mut self, _: &Decline, window: &mut Window, cx: &mut Context<Self>) {
        self.decline_now(window, cx);
    }

    /// Declines the open card's current ask: the `d` key and the Decline
    /// button.
    pub(crate) fn decline_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The open card's ask, or a put-aside one answering early from
        // among the decided.
        let current = self.model.as_ref().and_then(|m| {
            m.current_ask().or_else(|| {
                let (bead, ask) = self.card()?;
                m.aside_open(&bead, ask).then_some((bead, ask))
            })
        });
        let Some((bead, ask)) = current else {
            return;
        };
        if self.card_held() {
            return;
        }
        // As Enter: no second write while one is with the yard.
        if self.write_sending(&bead, ask).is_some() {
            return;
        }
        // A secret ask is declined with no words: the yard takes none on
        // it, since words there could be the value.
        if self.giving().is_some() {
            // Held with the card's answers: the value stays in the
            // field.
            if self.reconnecting() {
                return;
            }
            self.forget_secret(cx);
            return self.send_decline(bead, ask, String::new(), cx);
        }
        // Words in view go at once. A command's card draws its field for a
        // decline alone: what was typed there before is shown again first,
        // since nothing on the card says that it is kept.
        let words = self.line.read(cx).value().trim().to_string();
        let seen = !self.run_card() || self.declines(&bead, ask);
        if !words.is_empty() && seen {
            return self.send_decline(bead, ask, words, cx);
        }
        self.let_unlock_go(self.session, (&bead, ask), false, cx);
        if let Some(model) = self.model.as_mut() {
            model.begin_decline(&bead, ask);
        }
        self.shown_in_window(Some(window), cx);
        self.show_words_field(window, cx);
        window.focus(&self.line.focus_handle(cx), cx);
        cx.notify();
    }

    /// Leaves a decline that waits for its words, as Esc does: the card is
    /// answered with its pick again, and what was typed stays.
    pub(crate) fn leave_decline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let (Some((bead, ask)), Some(model)) = (self.open_ask(), self.model.as_mut()) {
            model.leave_decline(&bead, ask);
        }
        self.shown(cx);
        window.focus(&self.focus.clone(), cx);
        cx.notify();
    }

    /// The `a` key asks about the open card: the conversation with its
    /// asker, with the card's reference in the draft.
    pub(crate) fn ask_about(&mut self, _: &AskAbout, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_about_now(window, cx);
    }

    /// Opens the conversation with the open card's asker, with the card's
    /// reference first in its draft: `re <bead> "<question>"`, then an
    /// empty line with the caret on it. Nothing is sent; what the draft
    /// held is kept after the reference, which is put once. The ask stays
    /// open among the decisions: its row is one step back. An asker with
    /// no conversation says so instead.
    pub(crate) fn ask_about_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.row_covered() {
            return;
        }
        let open = self.model.as_ref().and_then(|m| {
            let (bead, ask) = m.current_ask()?;
            let now = chrono::Utc::now();
            let card = m
                .decision_detail(&bead, &now)?
                .asks
                .into_iter()
                .find(|a| a.ask == ask)?;
            let why = m.unwritable(&card.asker);
            // One trusted as a user of this yard is written to in that
            // user's row.
            let with = m
                .conversation_with(&card.asker)
                .unwrap_or(&card.asker)
                .to_string();
            Some((bead, with, card.question, why))
        });
        let Some((bead, asker, question, why)) = open else {
            return;
        };
        if let Some(why) = why {
            return self.notice(why, cx);
        }
        let reference = draft::ask_reference(&bead, &question);
        let existing = self.drafts.take_text(&asker);
        let (text, caret) = draft::prepend_reference(&existing, &reference);
        self.drafts.put_text(&asker, text);
        // The asker is a chat row. Save the decision row in its own mode
        // and move the rail with the conversation before opening it.
        self.set_mode(Mode::Chat, window, cx);
        self.select(Selected::Conversation(asker), window, cx);
        self.line.update(cx, |line, cx| {
            let pos = line.text().offset_to_position(caret);
            line.set_cursor_position(pos, window, cx);
        });
    }

    /// One key expands the card in place to the bead's body, notes and
    /// about-beads, or folds it again.
    pub(crate) fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        let Some((bead, ask)) = self.card() else {
            return;
        };
        self.change(cx, |m| {
            m.toggle_expand(&bead, ask);
            Vec::new()
        });
    }

    /// The line has the words: `i` types them in, where a number key picks.
    pub(crate) fn focus_words(
        &mut self,
        _: &FocusWords,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A parked bead's card has the line for its move's note, where it
        // offers a move.
        if let Some(bead) = self.waiting_card() {
            if self.waiting_moves() > 0 {
                match self.mode() == model::Mode::Decisions {
                    true => self.show_card_foot(window, cx),
                    // A bead's page ends with its moves and their line.
                    false => self.decision.scroll_to_bottom(),
                }
                self.decide_note = Some(bead);
                window.focus(&self.line.focus_handle(cx), cx);
                cx.notify();
            }
            return;
        }
        let Some((bead, ask)) = self.card() else {
            return;
        };
        // A taken-back ask's card draws no field to type in.
        if self
            .model
            .as_ref()
            .is_some_and(|m| m.taken_back(&bead, ask))
        {
            return;
        }
        // A weighty card with no gate takes its number first: `i` types
        // it until the field holds the ask's number, then what the card
        // otherwise takes. A decline's words take the line as ever.
        let declining = self.declines(&bead, ask);
        if !declining
            && matches!(self.card_approval(&bead, ask), Approval::TypeBack)
            && !self.typeback_ok(&bead, ask, cx)
        {
            self.show_answer_row();
            window.focus(&self.typeback.focus_handle(cx), cx);
            return;
        }
        // A run ask's card has a line only for the words of a decline, and
        // an answered one's once another pick stands.
        if !declining && (self.run_card() || self.words_want_pick(&bead, ask, cx)) {
            return;
        }
        // A card that approves nowhere draws no field to type in: its
        // approval goes in a terminal, and a decline's words take the
        // line.
        if !declining && matches!(self.card_approval(&bead, ask), Approval::Nowhere) {
            return;
        }
        // A secret ask's card has the secret field for its value.
        let focus = match self.giving().is_some() {
            true => self.secret.focus_handle(cx),
            false => self.line.focus_handle(cx),
        };
        self.show_words_field(window, cx);
        window.focus(&focus, cx);
    }

    /// The field that has just taken the keys is brought into view where a
    /// tall card has it below the fold: nothing is typed where no one sees
    /// it. Decide alone has its cards in a pane of their own.
    fn show_words_field(&self, window: &Window, cx: &mut Context<Self>) {
        let open = self.model.as_ref().and_then(|m| m.selected());
        if matches!(open, Some(Selected::Decided(_, _))) {
            self.show_answer_row();
        } else if self.mode() == Mode::Decisions {
            self.show_card_foot(window, cx);
        }
    }

    /// The same for a card that has no row pinned, as one under Put Aside or
    /// Answered never has and a run's in a low pane: what it is answered by is
    /// brought into view, with why the yard refused it, once it is laid out
    /// ([`Footplate::recheck_dealt`], `recheck_foot`).
    fn show_answer_row(&self) {
        let open = self.model.as_ref().and_then(|m| m.selected());
        match open {
            Some(Selected::Decided(_, _)) => self.dealt_shows.set(true),
            // Its page ends with its moves ([`Footplate::recheck_page`]).
            Some(Selected::Bead(_)) => self.card_foot_shows.set(true),
            _ if self.mode() == Mode::Decisions => self.card_foot_shows.set(true),
            _ => {}
        }
    }

    /// `/` types in the history's filter: the folded history stands open
    /// for it. Elsewhere than decisions the key is nothing.
    pub(crate) fn focus_filter(
        &mut self,
        _: &FocusFilter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode() != Mode::Decisions
            || self
                .model
                .as_ref()
                .is_none_or(|model| model.decided_count() == 0)
        {
            return;
        }
        self.change(cx, |m| match m.decided_expanded() {
            false => m.toggle_decided(),
            true => Vec::new(),
        });
        window.focus(&self.filter.focus_handle(cx), cx);
    }

    /// Makes the ask the bead's current one: the keys act on it. What is
    /// typed stays with the ask it was typed in.
    pub(crate) fn select_ask(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        let old = self.model.as_ref().and_then(|m| m.current_for(&bead));
        if old == Some(ask) {
            return;
        }
        // Another card than the one filed from a view.
        self.filed_from = None;
        self.change(cx, |m| {
            m.select_ask(&bead, ask);
            Vec::new()
        });
        self.card_opened();
    }

    /// Clicks an option of any card of the open bead: it becomes current,
    /// and the option is chosen.
    pub(crate) fn pick_for(&mut self, bead: String, ask: u64, option: u64, cx: &mut Context<Self>) {
        if self.model.as_ref().and_then(|m| m.current_for(&bead)) != Some(ask) {
            self.select_ask(bead.clone(), ask, cx);
        }
        self.pick(option, cx);
    }

    /// Clicks an option of an ask drawn inline in a conversation: updates the
    /// shared pick state without disturbing Decide's open selection.
    pub(crate) fn choose_for(
        &mut self,
        bead: String,
        ask: u64,
        option: u64,
        cx: &mut Context<Self>,
    ) {
        self.change(cx, |m| {
            m.choose(&bead, ask, option);
            Vec::new()
        });
    }

    /// Always read the pressed card's own words, never the mail draft.
    pub(crate) fn answer_inline(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        if self.cards_covered()
            || self.form_over()
            || self.reconnecting()
            || self.write_sending(&bead, ask).is_some()
            || self.declines(&bead, ask)
        {
            return;
        }
        let Some(model) = &self.model else { return };
        if !model.listed_open(&bead, ask) {
            return;
        }
        let words = self
            .inline_cards
            .get(&(bead.clone(), ask))
            .and_then(|card| card.words.as_ref())
            .map(|field| field.read(cx).value().to_string())
            .unwrap_or_default();
        if let Some(label) = model.words_wanted(&bead, ask, &words) {
            return self.notice(words_wanted(&label, "on the card"), cx);
        }
        let (picks, words) = match model.answer_action(&bead, ask, &words) {
            Some(AnswerAction::Answer { option, words }) => {
                (if option == 0 { vec![] } else { vec![option] }, words)
            }
            Some(AnswerAction::Picks { picks, words }) => (picks, words),
            _ => return,
        };
        self.send_answer(bead, ask, picks, words, cx);
    }

    /// Clicks a card's expand: the bead's body, notes and about-beads.
    pub(crate) fn expand_for(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.toggle_expand(&bead, ask);
            Vec::new()
        });
    }

    pub(crate) fn toggle_decided(&mut self, cx: &mut Context<Self>) {
        self.change(cx, |m| m.toggle_decided());
    }

    pub(crate) fn show_more_decided(&mut self, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.show_more_decided();
            Vec::new()
        });
    }

    /// Decide's list: the asks, the beads parked for the person's move and
    /// what is done, each under its head ([`Footplate::decide_column`]), and
    /// the Decided toggle at the list's end: decided asks are unbounded
    /// history, and without the toggle they would push open decisions
    /// off a short list. Open, the history has its filter with its chips,
    /// and its days with their rows, look-alikes folded, a page of them
    /// and a row for the rest.
    pub(crate) fn list_decisions(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut body = self.list_body();
        let decided = model.decided_count();
        // Decide's heads and their rows: the asks, the parked beads, and
        // what is done.
        body = body.children(self.decide_column(model, palette, cx));
        if decided > 0 {
            let open = model.decided_expanded();
            body = body.child(
                fold_head(
                    "decided",
                    "Decided",
                    "Decided",
                    decided.to_string(),
                    open,
                    palette,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_decided(cx))),
            );
            if open {
                body = body.child(self.decided_filter(palette, cx));
                body = body.child(self.decided_chips(model, window, cx));
                let groups = model.decided_groups(&chrono::Local::now());
                if groups.iter().all(|group| group.rows.is_empty()) {
                    body = body.child(
                        div()
                            .px(px(HEAD_INSET))
                            .py_1()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child("Nothing decided matches."),
                    );
                }
                for group in groups {
                    if group.rows.is_empty() {
                        continue;
                    }
                    body = body.child(
                        div()
                            .debug_selector({
                                let day = group.day.clone();
                                move || format!("decided day {day}")
                            })
                            .px(px(HEAD_INSET))
                            .pt_1()
                            .text_size(rems(TYPE_META))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.faint)
                            .child(group.day),
                    );
                    for row in group.rows {
                        match row {
                            DecidedEntry::One(row) => {
                                body = body.child(self.decided_row(row, palette, cx));
                            }
                            DecidedEntry::Fold(fold) => {
                                body = body.child(self.decided_fold(fold.clone(), palette, cx));
                                if fold.open {
                                    for row in fold.rows {
                                        body = body.child(self.decided_row(row, palette, cx));
                                    }
                                }
                            }
                        }
                    }
                }
                let left = model.decided_left();
                if left > 0 {
                    body = body.child(self.decided_more(left, palette, cx));
                }
            }
        }
        // The list's own width, as Crew's and Lines' are: the card stands
        // centred in the pane at a width of its own, so the pane needs no
        // room the column would take.
        self.column(
            super::ui::scrolls(body, &self.rows),
            palette,
            top,
            window,
            cx,
        )
    }

    /// The history's last row while asks it finds are not drawn: a plain
    /// button that draws the next page, with how many are left quiet in it.
    /// It is no row of the keys' list, as the head is none.
    pub(crate) fn decided_more(
        &self,
        left: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        column_press(
            "decided more",
            "Show More".to_string(),
            Some(left_words(left)),
            palette,
        )
        .on_click(cx.listener(|this, _, _, cx| this.show_more_decided(cx)))
    }

    /// The history's filter field: `/` types in it, and every word typed
    /// matches a row's question, asker or outcome.
    pub(crate) fn decided_filter(
        &self,
        palette: Palette,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = "decided filter";
        let field = div()
            .id(id)
            .debug_selector(move || id.to_string())
            .mx(px(HEAD_INSET))
            .mt_1()
            .child(
                kit_input(&self.filter).small().prefix(
                    Icon::new(IconName::Search)
                        .small()
                        .text_color(palette.faint),
                ),
            );
        tipped_row(field, id, tip_of("Filter Decided", Some(spell("/", MAC))))
    }

    /// The history's outcomes as one choice, All first: which of them the
    /// rows show. It stands on as many lines as the column needs, and each
    /// segment says under the pointer how many rows choosing it would show.
    pub(crate) fn decided_chips(
        &self,
        model: &Model,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chips: Vec<_> = model
            .decided_chip_counts()
            .into_iter()
            .map(|(chip, count)| {
                let (code, label) = match chip {
                    None => ("decided chip all".to_string(), "All"),
                    Some(outcome) => (format!("decided chip {}", outcome.word()), outcome.chip()),
                };
                (chip, code, label, decided_words(count))
            })
            .collect();
        let rem = f32::from(window.rem_size());
        let lines = segment_lines(
            &chips
                .iter()
                .map(|(_, _, label, _)| *label)
                .collect::<Vec<_>>(),
            (LIST - 2. * HEAD_INSET) / rem,
        );
        let mut at = 0;
        let mut rows = div()
            .mx(px(HEAD_INSET))
            .pt_2()
            .pb_1()
            .flex()
            .flex_col()
            .items_start()
            .gap_1();
        for line in lines {
            let part = &chips[at..at + line];
            at += line;
            let segments: Vec<_> = part
                .iter()
                .map(|(_, code, label, says)| {
                    (code.as_str(), *label, Some(tip_words(says.clone())))
                })
                .collect();
            let chosen = part
                .iter()
                .position(|(chip, ..)| *chip == model.decided_chip())
                .unwrap_or(usize::MAX);
            let of: Vec<_> = part.iter().map(|(chip, ..)| *chip).collect();
            rows = rows.child(segmented(
                &format!("decided outcomes {at}"),
                &segments,
                chosen,
                cx.listener(move |this, picked: &usize, _, cx| {
                    let Some(chip) = of.get(*picked).copied() else {
                        return;
                    };
                    this.change(cx, |m| {
                        m.set_decided_chip(chip);
                        Vec::new()
                    })
                }),
            ));
        }
        rows
    }

    /// One dealt with, in the open rows' shape (`decided_lines`), with the
    /// bead's short id at the right of its outcome's line.
    pub(crate) fn decided_row(
        &self,
        row: DecidedRow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sel = Selected::Decided(row.bead.clone(), row.ask);
        let mut short = div()
            .flex_none()
            .text_size(rems(TYPE_CODE))
            .text_color(palette.faint)
            .debug_selector(|| format!("decided id {} {}", row.bead, row.ask))
            .child(row.short.clone());
        if let Some(mono) = select::mono(cx) {
            short = short.font_family(mono);
        }
        let lines = decided_lines(
            row.mark,
            &row.outcome,
            &row.head,
            &row.detail,
            format!("{} {}", row.bead, row.ask),
            "decided",
            short,
            palette,
        );
        lines
            .id(SharedString::from(format!(
                "decided {} {}",
                row.bead, row.ask
            )))
            .role(gpui::Role::Button)
            .aria_label(decided_name(&row.head, &row.outcome))
            .when(row.selected, |el| el.bg(palette.open))
            .when(!row.selected, |el| {
                el.hover(|style| style.border_color(palette.line))
            })
            .children(self.row_in_view(row.selected, false))
            .on_click(
                cx.listener(move |this, _, window, cx| this.row_pressed(sel.clone(), window, cx)),
            )
    }

    /// Several look-alikes folded into one row, in a dealt with row's
    /// shape: the first's question with the shared outcome and asker. A
    /// click opens the fold to show them, or folds it shut again; the
    /// count with the fold's chevron stands where one row's bead id does.
    pub(crate) fn decided_fold(
        &self,
        fold: DecidedFold,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bead = fold.bead.clone();
        let ask = fold.ask;
        let count = div()
            .flex_none()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .flex()
            .items_center()
            .gap_1()
            .child(format!("×{}", fold.rows.len()))
            .child(fold_chevron(fold.open, palette.faint));
        decided_lines(
            fold.mark,
            &fold.outcome,
            &fold.head,
            &fold.detail,
            format!("{} {}", fold.bead, fold.ask),
            "decided fold",
            count,
            palette,
        )
        .id(SharedString::from(format!(
            "decided fold {} {}",
            fold.bead, fold.ask
        )))
        .role(gpui::Role::Button)
        .aria_label(decided_name(&fold.head, &fold.outcome))
        .debug_selector(|| format!("decided fold {} {}", fold.bead, fold.ask))
        .hover(|style| style.border_color(palette.line))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.change(cx, |m| {
                m.toggle_decided_fold(&bead, ask);
                Vec::new()
            })
        }))
    }

    /// The bead's activity under an ask's card: its notes newest first by
    /// when they were written, whatever order the yard served them in, at
    /// most `shown` of them, as a feed. Each note stands on one timeline: its
    /// day in a column at the left, on the first note of that day (Today,
    /// Yesterday, 21 Nov), its dot on the line that runs on to the next
    /// note's, who wrote it and when, then its words, its pages and files as
    /// their own rows under them and its pictures beside them in their
    /// frames, or under them where the pane has no room for both. A narrow
    /// pane has no day column either ([`feed_has_days`]): each note's head
    /// says its day. A note's words select and copy as a card's do, under
    /// their own keys.
    pub(crate) fn activity_feed(
        &self,
        detail: &DecisionDetail,
        shown: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let bead = detail.bead.clone();
        let bead_key = select::key(("thread", bead.as_str()));
        let mut feed = div()
            .debug_selector(|| format!("thread {bead}"))
            .flex()
            .flex_col();
        let now = chrono::Local::now();
        let today = now.date_naive();
        let order = feed_order(&detail.notes);
        let count = order.len().min(shown);
        let days = feed_has_days(f32::from(self.decision.bounds().size.width));
        let mut last_day: Option<Option<chrono::NaiveDate>> = None;
        // Each keeps its own index, so its keys do not move.
        for (n, ix) in order.into_iter().take(shown).enumerate() {
            let note = &detail.notes[ix];
            let day = chrono::DateTime::parse_from_rfc3339(&note.at)
                .ok()
                .map(|at| at.with_timezone(&chrono::Local).date_naive());
            let first_of_day = last_day != Some(day);
            let day_label = match days && !first_of_day {
                true => String::new(),
                false => model::decided_day(day, today),
            };
            last_day = Some(day);
            let clock = model::clock_time(&note.at, &chrono::Local);
            let images: Vec<_> = note
                .files
                .iter()
                .filter(|file| model::is_image(file) && file.not_taken.is_empty())
                .collect();
            let mut words = div().flex().flex_col().gap_1().child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .debug_selector(|| format!("thread note {bead} {ix}"))
                    .child(select::text(
                        expanded_text_key(bead_key, "note", ix, &note.text),
                        note.text.clone(),
                        &self.selection,
                    )),
            );
            // Its pages and files as their own rows (Open, run, Save), as
            // the bead whole draws them, with the one sentence for a view
            // not reached under them.
            let once = self.note_sentence_once(&note.files);
            for file in note
                .files
                .iter()
                .filter(|file| !model::is_image(file) || !file.not_taken.is_empty())
            {
                words = words.child(self.picture(file, true, once, palette, cx));
            }
            if once {
                words = words.child(self.note_view_sentence(ix, palette, cx));
            }
            // The words keep a readable measure: a picture that leaves them
            // less stands under them.
            let mut row = div().flex().flex_wrap().gap_x_4().gap_y_2().child(
                words
                    .flex_grow(1.)
                    .flex_shrink(1.)
                    .flex_basis(rems(14.))
                    .min_w_0()
                    .max_w_full(),
            );
            if !images.is_empty() {
                let mut pics = div()
                    .flex_none()
                    .w(px(THREAD_PIC_W))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .gap_2();
                for file in images {
                    pics = pics.child(self.thread_file(file, palette, cx));
                }
                row = row.child(pics);
            }
            // The day, on the first note of it, in the column at the left; in
            // a narrow pane on each note, before its time.
            let day_said = div()
                .flex_none()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .when(first_of_day, |el| {
                    let label = day_label.clone();
                    el.debug_selector(move || format!("thread day {label}"))
                })
                .child(day_label);
            let (day_cell, day_said) = match days {
                true => (Some(day_said.w(px(FEED_DAY)).pt(px(1.))), None),
                false => (None, Some(day_said)),
            };
            // The timeline: one line down the rail, broken by nothing, the
            // note's dot on its head's line. It starts at the first dot and
            // ends at the last.
            let first = n == 0;
            let last = n + 1 == count;
            let rail = div()
                .flex_none()
                .w(px(ROW_LAMP))
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .h(px(LAMP_LINE_OFFSET))
                        .w(px(1.))
                        .when(!first, |el| el.bg(palette.line)),
                )
                .child(
                    div()
                        .flex_none()
                        .size(px(ROW_LAMP))
                        .rounded_full()
                        .bg(palette.strong),
                )
                .child(
                    div()
                        .w(px(1.))
                        .flex_1()
                        .when(!last, |el| el.bg(palette.line)),
                );
            let head = div()
                .debug_selector(|| format!("thread head {bead} {ix}"))
                .flex()
                .items_baseline()
                .gap_2()
                .text_size(rems(TYPE_META))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(note.author.clone()),
                )
                .children(day_said)
                .child(div().text_color(palette.faint).child(clock));
            feed = feed.child(
                div().flex().children(day_cell).child(rail).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(px(ROW_LAMP_GAP + 4.))
                        .pb_5()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(head)
                        .child(row),
                ),
            );
        }
        feed
    }

    /// One image of a thread note, in its frame, where
    /// [`Footplate::picture`] stands it at its reading height; a page or a
    /// file is drawn by the thread as its own row, and here as one quiet
    /// line of its name and size. A click opens an image
    /// full size as there, a right press saves it; while its bytes are
    /// not there the frame says so and a click opens it all the same.
    pub(crate) fn thread_file(
        &self,
        file: &crate::api::BlobRef,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if !model::is_image(file) || !file.not_taken.is_empty() {
            if !file.not_taken.is_empty() {
                return self
                    .picture(file, false, false, palette, cx)
                    .into_any_element();
            }
            let label = match file.name.is_empty() {
                false => format!("{}, {}", file.name, model::size(file.bytes)),
                true => match model::is_page(file) {
                    true => format!("page, {}", model::size(file.bytes)),
                    false => format!("file, {}", model::size(file.bytes)),
                },
            };
            let hash = file.hash.clone();
            return div()
                .debug_selector(move || format!("thread file {hash}"))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(label)
                .into_any_element();
        }
        // The frame the thread's picture stands in, with its border and
        // ground: the image scaled inside it, or the words for why no
        // image stands there.
        let frame = div()
            .w(px(THREAD_PIC_W))
            .max_w_full()
            .h(px(THREAD_PIC_H))
            .flex_none()
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(palette.strong)
            .bg(palette.side)
            .p_2()
            .flex()
            .items_center()
            .justify_center()
            .id(SharedString::from(format!("thread image {}", file.hash)))
            .debug_selector({
                let hash = file.hash.clone();
                move || format!("thread image {hash}")
            })
            .active(|style| style.bg(palette.open))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
        let line = |text: String| {
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(text)
                .into_any_element()
        };
        match self.images.get(&file.hash) {
            Some(Picture::Here(image)) => {
                let hash = file.hash.clone();
                let bytes = file.bytes;
                let name = file.name.clone();
                frame
                    .on_mouse_down(MouseButton::Right, {
                        let (hash, name) = (hash.clone(), name.clone());
                        cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            window.prevent_default();
                            this.open_picture_menu(hash.clone(), name.clone(), event.position, cx)
                        })
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_image(hash.clone(), bytes, name.clone(), window, cx)
                    }))
                    .child(
                        img(image.clone())
                            .max_w_full()
                            .max_h_full()
                            .object_fit(ObjectFit::ScaleDown),
                    )
                    .into_any_element()
            }
            Some(Picture::Not { why, .. }) => frame.child(line(why.clone())).into_any_element(),
            Some(Picture::Asked) | None => {
                let hash = file.hash.clone();
                let bytes = file.bytes;
                let name = file.name.clone();
                let text = format!("image, {}…", model::size(file.bytes));
                frame
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_image(hash.clone(), bytes, name.clone(), window, cx)
                    }))
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(text),
                    )
                    .into_any_element()
            }
        }
    }

    /// An ask's context files, above its options: pictures and texts side
    /// by side, each its share of the card and no narrower than
    /// [`ASK_TILE_MIN`], and any other file a row of its own.
    fn ask_context_files(
        &self,
        bead: &str,
        ask: u64,
        files: &[BlobRef],
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut block = div()
            .debug_selector({
                let at = format!("ask files {bead} {ask}");
                move || at.clone()
            })
            .flex()
            .flex_wrap()
            .gap_2();
        for file in files {
            let shown = self.ask_file(file, true, palette, cx);
            block = block.child(match model::ask_file_kind(file) {
                AskFileKind::Link => div().w_full().child(shown),
                _ => div()
                    .flex_1()
                    .min_w(px(ASK_TILE_MIN))
                    .flex()
                    .flex_col()
                    .child(shown),
            });
        }
        block
    }

    /// One file of an ask, by what it is ([`model::ask_file_kind`]): a
    /// picture in its frame, the full width of a tile where `wide` and
    /// the thread's size under a row's label where not; a text as
    /// letters, with a row to open the whole where it was cut; any other
    /// file the row that opens it, and one whose hash names no blob only
    /// its name, which opens nothing.
    pub(crate) fn ask_file(
        &self,
        file: &BlobRef,
        wide: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hash = file.hash.clone();
        let name = ask_file_name(file);
        match model::ask_file_kind(file) {
            AskFileKind::Picture => self.ask_picture(file, wide, palette, cx),
            AskFileKind::Text => match self.ask_texts.get(&file.hash) {
                Some(AskText::Here { text, cut }) => div()
                    .debug_selector(move || format!("ask text {hash}"))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .truncate()
                            .child(name),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("ask text box {}", file.hash)))
                            .max_h(px(ASK_TEXT_H))
                            .overflow_y_scroll()
                            .rounded(px(RADIUS_CONTROL))
                            .border_1()
                            .border_color(palette.line)
                            .bg(palette.side)
                            .p_2()
                            .text_size(rems(TYPE_CODE))
                            .when_some(select::mono(cx), |el, mono| el.font_family(mono))
                            .child(text.clone()),
                    )
                    .when(*cut, |el| {
                        let hash = file.hash.clone();
                        el.child(
                            div()
                                .debug_selector(move || format!("ask text cut {hash}"))
                                .flex()
                                .flex_col()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(ASK_TEXT_CUT)
                                .child(self.picture(file, false, false, palette, cx)),
                        )
                    })
                    .into_any_element(),
                Some(AskText::Not) => self
                    .picture(file, false, false, palette, cx)
                    .into_any_element(),
                Some(AskText::Asked) | None => div()
                    .debug_selector(move || format!("ask text reading {hash}"))
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(format!("{name}, {}…", model::size(file.bytes)))
                    .into_any_element(),
            },
            // A hash that names no blob is asked for nothing, and opened
            // nowhere: its name alone.
            AskFileKind::Link if !model::blob_hash_ok(&file.hash) => div()
                .debug_selector(move || format!("ask file unnamed {hash}"))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(format!("{name}, {}", model::size(file.bytes)))
                .into_any_element(),
            AskFileKind::Link => self
                .picture(file, false, false, palette, cx)
                .into_any_element(),
        }
    }

    /// An ask's picture in its frame with its name under it. A click opens
    /// it full size and goes no further: inside a lever it picks nothing,
    /// and the lever's own click around it still does.
    fn ask_picture(
        &self,
        file: &BlobRef,
        wide: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (hash, bytes, name) = (file.hash.clone(), file.bytes, file.name.clone());
        let frame = div()
            .id(SharedString::from(format!("ask image {hash}")))
            .debug_selector({
                let hash = hash.clone();
                move || format!("ask image {hash}")
            })
            .map(|el| match wide {
                true => el.w_full().h(px(ASK_PIC_H)),
                false => el.w(px(THREAD_PIC_W)).h(px(THREAD_PIC_H)),
            })
            .flex_none()
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(palette.strong)
            .bg(palette.side)
            .p_2()
            .flex()
            .items_center()
            .justify_center()
            .active(|style| style.bg(palette.open))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.open_image(hash.clone(), bytes, name.clone(), window, cx)
            }));
        let line = |text: String| {
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(text)
        };
        let frame = match self.images.get(&file.hash) {
            Some(Picture::Here(image)) => frame
                .on_mouse_down(MouseButton::Right, {
                    let (hash, name) = (file.hash.clone(), file.name.clone());
                    cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        this.open_picture_menu(hash.clone(), name.clone(), event.position, cx)
                    })
                })
                .child(
                    img(image.clone())
                        .max_w_full()
                        .max_h_full()
                        .object_fit(ObjectFit::ScaleDown),
                ),
            Some(Picture::Not { why, .. }) => frame.child(line(why.clone())),
            Some(Picture::Asked) | None => {
                frame.child(line(format!("image, {}…", model::size(file.bytes))))
            }
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .child(frame)
            .child(line(ask_file_name(file)).truncate())
            .into_any_element()
    }

    /// One card of an open bead: the question, the largest text; the asker
    /// and how long it waits; the context with the bead whole one
    /// disclosure away; the numbered options, the recommended one
    /// preselected and marked with its why under it; a line for words; the
    /// answer button with Later, ask-about-this and Decline beside it, each
    /// key on its control. Only the current one takes the keys, the line
    /// and the buttons.
    pub(crate) fn decision_card(
        &self,
        detail: &DecisionDetail,
        ask: &DecisionAsk,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.decision_card_in(detail, ask, None, palette, cx)
    }

    fn decision_card_in(
        &self,
        detail: &DecisionDetail,
        ask: &DecisionAsk,
        mail_seq: Option<u64>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let bead_id = detail.bead.clone();
        let ask_seq = ask.ask;
        let (place, card_key) = match mail_seq {
            Some(seq) => (CardPlace::Inline, select::key((seq, &bead_id, ask_seq))),
            None => (CardPlace::Decide, select::key((&bead_id, ask_seq))),
        };
        let inline = place == CardPlace::Inline;
        let current = ask.current && !inline;
        let pinned = !inline && self.model.as_ref().is_some_and(|m| self.decide_pinned(m));
        // The option Enter and the button answer: the pick, else the
        // recommendation, which stands preselected. An ask that takes
        // several answers with its boxes instead.
        let answered = match (ask.several, ask.chosen) {
            (true, _) => 0,
            (false, 0) => ask.recommend,
            (false, chosen) => chosen,
        };
        // The card stands flat on the pane, a column to read; under a letter
        // it is one block of the conversation.
        let mut card = div()
            .when(inline, |el| {
                el.debug_selector(|| format!("inline card {bead_id} {ask_seq}"))
                    .mt_2()
                    .p_4()
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(palette.line)
                    .bg(palette.raised)
            })
            .when(!inline, |el| {
                el.debug_selector(|| format!("card {bead_id} {ask_seq}"))
            })
            .flex()
            .flex_col()
            .gap_3();
        // How the card approves: nowhere where the yard takes no approval
        // from this window, after the ask's number is typed back where a
        // weighty card has no gate.
        let elsewhere = self.approve_elsewhere.contains(&(bead_id.clone(), ask_seq));
        let approval = match ask.ran_out {
            true => Approval::Nowhere,
            false => approval(!ask.weight.is_empty(), self.unlock_available(), elsewhere),
        };
        let sends = !matches!(approval, Approval::Nowhere);
        // What the approval weighs and the door it crosses come before
        // everything else: both are read before the approval goes.
        card = card.children(self.weight_lines(&bead_id, ask_seq, card_key, &ask.weight));
        let pairs = sends && ask.run.as_ref().is_some_and(is_device_pair_run);
        if pairs {
            card = card.children(self.door_line(&bead_id, ask_seq, card_key));
        }
        // Then one quiet line: who asks, what kind of card it is, its depot,
        // the bead and the ask, and how long it waits, or how long it is good
        // for. The card's menu stands at its end, and under a letter the way
        // into Decide.
        let mut end = match ask.left.is_empty() || ask.ran_out {
            true => ask.waits.clone(),
            false => ask.left.clone(),
        };
        if !inline && let Some(from) = &self.filed_from {
            end = match end.is_empty() {
                true => from_words(from).to_string(),
                false => format!("{end} · {}", from_words(from)),
            };
        }
        let trail = match inline {
            true => {
                let open = format!("inline open {bead_id} {ask_seq}");
                let bead_open = bead_id.clone();
                let tip = tip_of(OPEN_IN_DECIDE, Some(spell("o", MAC)));
                let link = tipped(card_plain(open.clone(), OPEN_IN_DECIDE), &open, tip).on_click(
                    cx.listener(move |this, _, window, cx| {
                        this.open_inline(&bead_open, ask_seq, window, cx)
                    }),
                );
                link.into_any_element()
            }
            false => self.card_menu(cx).into_any_element(),
        };
        let trail = self.past_toast(trail, &self.toast_links).flex_none();
        // On its bead's own page the head and the title name both already.
        let depot = if self.on_page(&bead_id) { "" } else { &bead_id };
        let asked = asked_line(&ask.asker, ask.run.is_some(), depot);
        card = card.child(self.quiet_line(
            (&bead_id, ask_seq),
            card_key,
            asked,
            end,
            Some(trail.into_any_element()),
            palette,
        ));
        let asker_marked = ask.run.is_some();
        let question = if asker_marked {
            self.marked_question(
                card_key,
                format!("run question {bead_id} {ask_seq}"),
                &ask.question,
                &ask.asker,
            )
            .into_any_element()
        } else {
            select::text(
                expanded_text_key(card_key, "question", 0, &ask.question),
                ask.question.clone(),
                &self.selection,
            )
            .into_any_element()
        };
        // The question at its own size on the card the pane is for, and at
        // the title's under a letter. It keeps its least width, but inside
        // the asker's frame, whose bar and inset take some of the card's:
        // there the frame holds it, and its words wrap within.
        let size = match current {
            true => TYPE_QUESTION,
            false => TYPE_TITLE,
        };
        let question = div()
            .map(|el| match asker_marked {
                true => el.min_w_0(),
                false => el.min_w(px(ASK_QUESTION_MIN)),
            })
            .debug_selector(|| format!("question {bead_id} {ask_seq}"))
            .text_size(rems(size))
            .line_height(rems(size * LINE_QUESTION))
            .font_weight(FontWeight::SEMIBOLD)
            .child(question);
        // A run ask's question and supplied context are marked as the
        // asker's. Signed lines follow outside the frame under their author.
        let framed = ask.asker_context_lines;
        if asker_marked {
            card = card.child(self.asker_frame(
                card_key,
                &format!("run context {bead_id} {ask_seq}"),
                Some(question),
                &ask.context[..framed],
                &ask.asker,
                palette,
            ));
        } else {
            card = card.child(question);
        }
        // The context lines of any other ask, and those signed onto a run
        // ask: text as it was written.
        for (line, text) in ask.context.iter().enumerate().skip(framed) {
            card = card.child(
                div()
                    .debug_selector(|| format!("context {bead_id} {ask_seq} {line}"))
                    .text_size(rems(TYPE_READ))
                    .line_height(rems(TYPE_READ * LINE_READ))
                    .child(select::text(
                        expanded_text_key(card_key, "context", line, text),
                        text.clone(),
                        &self.selection,
                    )),
            );
        }
        // The ask's own files, a before and an after, under its context
        // and above the options: what every option is weighed against.
        if !ask.files.is_empty() {
            card = card.child(self.ask_context_files(&bead_id, ask_seq, &ask.files, palette, cx));
        }
        // A mapping card's held messages, a stranger's words, between the
        // context and the options: the operator reads who wrote them
        // before a pick.
        if ask.identity.is_some() {
            card = card.children(self.held_lines(&bead_id, ask_seq, palette, cx));
        }
        // A code card's sign-in code, under its question and the page it
        // names, over its one option: what the person types there.
        if ask.shows_code {
            card = card.child(self.code_lines(&bead_id, ask_seq, palette, cx));
        }
        // The options numbered, each with its consequence, `you decide`
        // last as the yard lists it. A secret ask has none and wants no
        // words: what it asks for is said in the yard's line, as it is.
        // Nor has a run ask: the yard's block is the last of its card, with
        // the control that approves directly under it.
        if let Some(secret) = &ask.secret {
            card = card.child(self.secret_lines(&bead_id, ask_seq, secret, palette));
        } else if let Some(run) = &ask.run {
            let block = self.run_block(&bead_id, ask_seq, run, !ask.ran_out, palette, cx);
            let part = Part {
                first: true,
                last: ask.follows.is_empty(),
            };
            card = card.child(self.card_measured((&bead_id, ask_seq), inline, part, block));
        } else if ask.options.is_empty() {
            card = card.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child("Words wanted"),
            );
        } else {
            card = card.child(self.ask_options(&bead_id, ask, answered, place, palette, cx));
        }
        // The commands the yard runs after the card's own, or after the
        // option each names is picked: under the run's block or the
        // options, over the answer row, so that all of what the approval
        // runs is read before it.
        if !ask.follows.is_empty() {
            let block = self.follows_block(&bead_id, ask_seq, &ask.follows, palette, cx);
            card = card.child(match ask.run.is_some() {
                true => {
                    let part = Part {
                        first: false,
                        last: true,
                    };
                    self.card_measured((&bead_id, ask_seq), inline, part, block)
                }
                false => block,
            });
        }
        // What the yard takes if nobody answers, and when: under the
        // options, over the answer row, quiet, since the person answers and
        // the yard only stands in.
        if !ask.default_line.is_empty() {
            card = card.child(
                div()
                    .debug_selector(|| format!("default line {bead_id} {ask_seq}"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(select::text(
                        expanded_text_key(card_key, "default", 0, &ask.default_line),
                        ask.default_line.clone(),
                        &self.selection,
                    )),
            );
        }
        // That its hour is over, in the place where another card has what
        // approves it.
        if ask.ran_out {
            card = card.child(ran_out_line(&bead_id, ask_seq, palette));
        }
        if current || inline {
            // A run ask takes words only with a decline: its card has the
            // line while one is asked for.
            let declining = self.declines(&bead_id, ask_seq);
            // A line for words, or the field of a secret in its place. A
            // card that sends nowhere draws no field: its approval goes in
            // a terminal, and a decline's words take the line.
            let secret_field = ask.secret.is_some() && !declining && sends;
            // Where this yard takes no approval from this window, the
            // card says where it does, in place of the control. Where a
            // weighty card has no gate, the card takes the ask's number
            // back instead, before its value field.
            if ask.run.is_some() && elsewhere && !ask.ran_out {
                let command = model::approve_command(&bead_id, ask_seq);
                card =
                    card.child(self.approve_elsewhere_lines(&bead_id, ask_seq, command, palette));
            } else if matches!(approval, Approval::TypeBack) && !declining {
                let verb = gate_verb(ask);
                // While the answer row is pinned the field stands there, and
                // its room is kept here, so that nothing moves by it.
                let number = self.typeback_lines(&bead_id, ask_seq, verb, !pinned, palette, cx);
                card = card.child(match inline {
                    true => number,
                    false => self.foot_part(number),
                });
            } else if !sends && ask.secret.is_some() {
                card = card.child(self.approve_elsewhere_lines(
                    &bead_id,
                    ask_seq,
                    format!("yardr bead answer {bead_id} {ask_seq} --secret"),
                    palette,
                ));
            }
            if inline
                && let Some(field) = self
                    .inline_cards
                    .get(&(bead_id.clone(), ask_seq))
                    .and_then(|card| card.words.as_ref())
            {
                card = card.child(
                    div()
                        .debug_selector(|| format!("words {bead_id} {ask_seq}"))
                        .flex()
                        .flex_col()
                        .on_action(|_: &Enter, _, _| {})
                        .child(kit_textarea(field).bg(palette.raised)),
                );
            }
            card = card.when(
                !inline && (ask.run.is_none() || declining) && (sends || declining),
                |card| {
                    if secret_field {
                        // A secret's field stands beside its toggle: Show draws
                        // what is typed as typed, for a look, Hide draws marks
                        // again.
                        let boxed = self.secret_box(format!("secret {bead_id} {ask_seq}"), palette);
                        let toggle =
                            show_button(format!("show {bead_id} {ask_seq}"), self.secret_shown, cx);
                        card.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(boxed.flex_1().min_w_0())
                                .child(toggle),
                        )
                    } else {
                        card.child(self.note_field(
                            format!("words {bead_id} {ask_seq}"),
                            palette,
                            cx,
                        ))
                    }
                },
            );
            // Under the line the files attached to the ask's note, with
            // why a marked one cannot go: what Enter sends with the
            // words. A file is drawn by its name: footplate shows no
            // preview of one, and an image small.
            let files = self.card_files(&bead_id, ask_seq);
            if !inline && !files.is_empty() {
                card = card
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .children(files.iter().map(|a| self.attachment(a, palette, cx))),
                    )
                    .children(
                        draft::reasons(files)
                            .into_iter()
                            .map(|why| fault_line("note file refused", begun(&why), palette)),
                    );
            }
            // Why the yard did not take the card's answer, in place: its
            // refusal or footplate's words for what else went wrong, as
            // other refusals are said. A new answer clears it.
            if let Some(why) = self.refused.get(&(bead_id.clone(), ask_seq)) {
                let line = format!("refused {bead_id} {ask_seq}");
                let why = div().child(fault_line(&line, begun(why), palette));
                card = card.child(match inline {
                    true => why,
                    false => self.foot_part(why),
                });
            }
            // Under it the answer row, drawn again pinned to the pane's foot
            // while the band's foot is below the fold.
            card = card.child(self.card_answers_in(detail, ask, "", place, palette, cx));
            if inline {
                return card;
            }
            let unwritable = self.model.as_ref().and_then(|m| m.unwritable(&ask.asker));
            let held = self.reconnecting();
            let moves_row = ask.run.is_some();
            // Under the row of any card: why the asker cannot be asked. The
            // yard asks some itself, a harness's sign-in among them, and
            // nobody expects to write to it: there the line would read as a
            // fault. The key says it to whoever asks.
            if let Some(why) = unwritable.as_ref().filter(|_| ask.asker != model::YARD) {
                card = card.child(
                    div()
                        .debug_selector(|| format!("ask unreachable {bead_id} {ask_seq}"))
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(why.clone()),
                );
            }
            if moves_row {
                // Under the moves, as under the buttons: where the
                // write stands with the yard, until it says.
                card = card
                    .when(held, |el| el.child(send_held(palette)))
                    .when_some(
                        self.sending_words(&bead_id, ask_seq, palette),
                        |el, words| el.child(words),
                    );
            }
            // The keys of a secret or run ask's card: an ordinary card
            // carries each key on its control, and lists none. Every card
            // carries the cheatsheet's hint. A secret card's own keys
            // stand under it: the pane's key bar says a pick's and a run's.
            // Where the window draws no key hints, what the line promises
            // of the value stays, quiet, where the line stood.
            if ask.secret.is_some() && self.hints() {
                card = card.child(keys_row(
                    secret_keys(&bead_id, ask_seq, approval, unwritable.is_none(), MAC),
                    "keys text card",
                    "keys hint card",
                    palette,
                    cx,
                ));
            } else if ask.secret.is_some() {
                card = card.child(promise_row(
                    secret_promises(&bead_id, ask_seq, approval, MAC),
                    "promise card",
                    palette,
                ));
            }
            card = card.children(self.run_promise(&bead_id, ask, "promise card", palette));
        } else {
            let bead_click = bead_id.clone();
            card = card.child(div().flex().child(
                card_plain(format!("current {bead_id} {ask_seq}"), "Decide This One").on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.select_ask(bead_click.clone(), ask_seq, cx)
                    }),
                ),
            ));
        }
        card
    }

    /// The yard's weight, each class's line as the terminal prints it, over
    /// everything the card says: a weighty card reads apart from a routine
    /// one by its first line, in the text's colour and never in red.
    fn weight_lines(
        &self,
        bead: &str,
        ask: u64,
        card_key: u64,
        weight: &[api::AskWeight],
    ) -> Vec<Div> {
        (weight.iter().enumerate())
            .map(|(n, weight)| {
                let line = model::weight_line(&weight.class, &weight.line);
                consequence_line(format!("weight {bead} {ask} {n}")).child(select::text(
                    expanded_text_key(card_key, "weight", n, &line),
                    line,
                    &self.selection,
                ))
            })
            .collect()
    }

    /// The door a pairing card's approval crosses, with the yard's weight:
    /// the approver reads it before the approval goes.
    fn door_line(&self, bead: &str, ask: u64, card_key: u64) -> Option<Div> {
        let client = self.client.as_ref()?;
        let line = pair_door(client.sealed(), client.is_remote());
        Some(
            consequence_line(format!("door {bead} {ask}")).child(select::text(
                expanded_text_key(card_key, "door", 0, line),
                line.to_string(),
                &self.selection,
            )),
        )
    }

    /// A card's one quiet line: `asked` (who asks, the kind, the depot), the
    /// bead and the ask as one text to select and copy, and `end` after it.
    /// On the bead's own page, which names the bead, it is the ask alone.
    /// It wraps where the card is narrower, and `trail` keeps its place at
    /// the line's end.
    fn quiet_line(
        &self,
        at: (&str, u64),
        card_key: u64,
        asked: String,
        end: String,
        trail: Option<AnyElement>,
        palette: Palette,
    ) -> Div {
        let (bead, ask) = at;
        let line = match self.on_page(bead) {
            true => format!("ask {ask}"),
            false => ask_line(bead, ask),
        };
        let key = expanded_text_key(card_key, "ask", 0, &line);
        div()
            .flex()
            .items_center()
            .gap_3()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x(px(3.))
                    .child(
                        div()
                            .debug_selector(|| format!("asked {bead} {ask}"))
                            .min_w_0()
                            .child(format!("{asked} ·")),
                    )
                    .child(
                        div()
                            .debug_selector(|| format!("ask line {bead} {ask}"))
                            .min_w_0()
                            .child(select::verbatim(key, line, &self.selection)),
                    )
                    .when(!end.is_empty(), |el| {
                        el.child(
                            div()
                                .debug_selector(|| format!("asked end {bead} {ask}"))
                                .min_w_0()
                                .child(format!("· {end}")),
                        )
                    }),
            )
            .children(trail)
    }

    /// The ⋯ at the end of the open card's quiet line, which its menu hangs
    /// from by a click or by its key.
    pub(crate) fn card_menu(&self, cx: &mut Context<Self>) -> Div {
        let key = self.open_card_menu_key();
        let open = key.as_deref().is_some_and(|key| self.menu_at_dots(key));
        let menu = (key.as_deref())
            .and_then(|key| self.open_menu_for(key))
            .map(|menu| menu_frame(format!("{CARD_MENU} list"), menu, cx));
        let control = dots_control(
            CARD_MENU.to_string(),
            open,
            cx.listener(|this, _, _, cx| this.toggle_card_menu(cx)),
        );
        kit_hang(control, CARD_MENU.to_string(), &self.panel_spots, menu)
    }

    /// The field for what is typed on a card, in a quiet frame: the caret
    /// says that it has the keys.
    pub(crate) fn note_frame(&self, selector: String, palette: Palette, cx: &Context<Self>) -> Div {
        let (at, scroll) = (self.words_scrolled.clone(), self.decision.clone());
        let measure = gpui::canvas(
            move |_, _, _| at.set(Some(scroll.offset().y)),
            |_, _, _, _| {},
        );
        self.clear_of_toast(self.composer_box_with(false, cx))
            .relative()
            .child(measure.absolute().inset_0())
            .debug_selector(move || selector)
            .mx_0()
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(palette.strong)
            .bg(palette.raised)
    }

    /// The same for the words of an ask's card: a file held over the card's
    /// pane lights it, since that is where it lands. A parked bead's note
    /// takes none.
    pub(crate) fn note_field(&self, selector: String, palette: Palette, cx: &Context<Self>) -> Div {
        let ring = palette.accent;
        self.note_frame(selector, palette, cx)
            .group_drag_over::<ExternalPaths>(CARD_DROP, move |style| {
                style.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), ring.into()).spread_radius(px(2.)),
                ])
            })
    }

    /// One option of a card: its number on a plate, its label, what it leads
    /// to under it, and why it is the recommended one. The picked one stands
    /// on the ground of what is open, its plate filled as the button that
    /// answers with it is.
    fn option_row(&self, row: OptionRow, palette: Palette) -> gpui::Stateful<Div> {
        let OptionRow {
            bead,
            ask,
            n,
            label,
            consequence,
            chosen,
            boxed,
            marks,
            marks_under,
            why,
            under,
            first,
            last,
            alone,
        } = row;
        let pick_id = format!("pick {bead} {ask} {n}");
        let words_id = format!("pick words {bead} {ask} {n}");
        let plate_id = format!("pick plate {bead} {ask} {n}");
        let why_id = format!("recommended why {bead} {ask}");
        let base = match alone {
            // Beside others a tile is a card of its own.
            true => {
                let selector = pick_id.clone();
                div()
                    .id(SharedString::from(pick_id))
                    .debug_selector(move || selector)
                    .flex_1()
                    .px_3()
                    .py(px(10.))
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(palette.line)
                    .bg(palette.raised)
                    .flex()
                    .gap_3()
            }
            false => group_row(pick_id, first, palette).py(px(10.)),
        };
        base.items_start()
            // A group clips its rows to a square, so the ones at its ends
            // round their own fill.
            .when(!alone && first, |el| el.rounded_t(px(RADIUS_CARD - 1.)))
            .when(!alone && last, |el| el.rounded_b(px(RADIUS_CARD - 1.)))
            .when(chosen, |el| el.bg(palette.open))
            .hover(|style| style.bg(palette.under_pointer(chosen)))
            .active(|style| style.bg(palette.open))
            // The box takes no click of its own: a press on it is the
            // row's, which ticks it.
            .when(boxed, |el| {
                let tick = format!("tick {bead} {ask} {n}");
                el.child(
                    div().flex_none().py(px(1.)).child(
                        Checkbox::new(SharedString::from(tick.clone()))
                            .checked(chosen)
                            .tab_stop(false)
                            .debug_selector(move || tick.clone()),
                    ),
                )
            })
            .child(number_plate(n, chosen, palette).debug_selector(move || plate_id))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        // The marks stand at the row's end where the name
                        // keeps a readable measure beside them, else under it.
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap_x_3()
                            .gap_y_0p5()
                            .child(
                                div()
                                    .debug_selector(move || words_id)
                                    .flex_1()
                                    .flex_basis(rems(10.))
                                    .min_w_0()
                                    .text_size(rems(TYPE_LABEL))
                                    .line_height(px(PLATE))
                                    .child(label),
                            )
                            .when(!marks_under && !marks.is_empty(), |el| {
                                el.child(option_marks(&bead, ask, n, &marks, palette))
                            }),
                    )
                    .when(!consequence.is_empty(), |el| {
                        let leads = format!("pick leads {bead} {ask} {n}");
                        el.child(
                            div()
                                .debug_selector(move || leads)
                                .text_size(rems(TYPE_BODY))
                                .text_color(palette.faint)
                                .child(consequence),
                        )
                    })
                    .when(marks_under && !marks.is_empty(), |el| {
                        el.child(option_marks(&bead, ask, n, &marks, palette))
                    })
                    .children(why.map(|why| {
                        div()
                            .debug_selector(move || why_id)
                            .text_size(rems(TYPE_BODY))
                            .child(why_text(&why, palette))
                    }))
                    .children(under),
            )
    }

    /// The shared options block of an open ask card, drawn identically by
    /// Decide and by an inline card under a conversation letter: levers,
    /// several-pick boxes, picture tiles, side-by-side texts, recommended
    /// mark and why, and default marks. Inline cards fold past
    /// [`INLINE_FOLD_OPTIONS`] behind a link that opens the ask in Decide.
    pub(crate) fn ask_options(
        &self,
        bead_id: &str,
        ask: &DecisionAsk,
        answered: u64,
        place: CardPlace,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let ask_seq = ask.ask;
        let mut block = div().flex().flex_col().gap_2p5();
        let mut marked = false;
        // An ask that takes several says so over its boxes: one
        // or more of them, never all of them.
        if ask.several {
            block = block.child(
                div()
                    .debug_selector({
                        let id = format!("several {bead_id} {ask_seq}");
                        move || id.clone()
                    })
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(PICK_SEVERAL),
            );
        }
        let shown = match place {
            CardPlace::Decide => ask.options.len(),
            CardPlace::Inline => ask.options.len().min(INLINE_FOLD_OPTIONS),
        };
        let hidden = ask.options.len().saturating_sub(shown);
        // Each lever with whether it has a file: laid out after the loop, by
        // the layout the ask's full options choose so a folded inline card
        // keeps Decide's layout.
        let layout = model::option_layout(&ask.options);
        let marks_under = layout == OptionLayout::Tiles;
        let mut levers: Vec<(bool, AnyElement)> = Vec::new();
        for option in &ask.options[..shown] {
            // The recommended one is chosen until another is picked, and its
            // why stands under it: once, on an ask that takes several.
            let n = option.number;
            let recommended = match ask.several {
                true => ask.recommended.contains(&n),
                false => ask.recommend != 0 && n == ask.recommend,
            };
            let chosen = match ask.several {
                true => ask.ticked.contains(&n),
                false => n == answered,
            };
            marked |= recommended;
            let mut marks: Vec<Mark> = Vec::new();
            if recommended {
                marks.push(Mark::Recommended);
            }
            // The option the yard takes if nobody answers in time, which is
            // never chosen for the person.
            if ask.default.contains(&n) {
                marks.push(Mark::Default);
            }
            // The option's file, inside the row under its words: a tile's
            // picture takes the row's width.
            let file = option
                .file
                .as_ref()
                .map(|file| self.ask_file(file, layout == OptionLayout::Tiles, palette, cx));
            let filed = file.is_some();
            let bead_click = bead_id.to_string();
            let row = self
                .option_row(
                    OptionRow {
                        bead: bead_id.to_string(),
                        ask: ask_seq,
                        n,
                        label: option.label.clone(),
                        consequence: option.consequence.clone(),
                        chosen,
                        boxed: ask.several,
                        marks,
                        marks_under,
                        why: (recommended && n == ask.recommend && !ask.why.is_empty())
                            .then(|| ask.why.clone()),
                        under: file.map(IntoElement::into_any_element),
                        first: levers.is_empty(),
                        last: levers.len() + 1 == shown,
                        alone: layout != OptionLayout::Rows,
                    },
                    palette,
                )
                .on_click(cx.listener(move |this, _, _, cx| match place {
                    CardPlace::Decide => this.pick_for(bead_click.clone(), ask_seq, n, cx),
                    CardPlace::Inline => this.choose_for(bead_click.clone(), ask_seq, n, cx),
                }));
            levers.push((filed, row.into_any_element()));
        }
        // Rows stand in one group. Tiles and texts stand side
        // by side, each its share of the card and no narrower than a tile,
        // so a narrow pane stacks them; a lever with no file (`you decide`)
        // takes the whole width.
        if place == CardPlace::Decide {
            let top = self.decide_options_top.clone();
            block = block.relative().child(
                gpui::canvas(
                    move |bounds, _, _| top.set(Some(f32::from(bounds.top()))),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        }
        match layout {
            OptionLayout::Rows => {
                block = block.child(
                    group(&format!("options {bead_id} {ask_seq}"), palette)
                        .children(levers.into_iter().map(|(_, lever)| lever)),
                );
            }
            OptionLayout::Tiles | OptionLayout::Texts => {
                let named = match layout {
                    OptionLayout::Tiles => "tiles",
                    _ => "texts",
                };
                let grid_id = format!("options {named} {bead_id} {ask_seq}");
                let mut grid = div()
                    .debug_selector(move || grid_id.clone())
                    .flex()
                    .flex_wrap()
                    .gap_2();
                for (filed, lever) in levers {
                    grid = grid.child(match filed {
                        true => div()
                            .flex_1()
                            .min_w(px(ASK_TILE_MIN))
                            .flex()
                            .flex_col()
                            .child(lever),
                        false => div().w_full().child(lever),
                    });
                }
                block = block.child(grid);
            }
        }
        if hidden > 0 {
            let bead_open = bead_id.to_string();
            block = block.child(
                div().flex().child(
                    card_plain(
                        format!("inline fold {bead_id} {ask_seq}"),
                        inline_fold_label(hidden),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_reference(
                            select::RefTarget::Ask {
                                bead: bead_open.clone(),
                                ask: ask_seq,
                                open: true,
                            },
                            window,
                            cx,
                        )
                    })),
                ),
            );
        }
        // A recommendation the options do not hold (or that fell past an
        // inline fold) stands past them, as nothing else names it.
        if ask.recommend != 0 && !marked {
            block = block.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(recommended_line(&ask.why)),
            );
        }
        block
    }

    /// Approves an inline run card, by its button, by its number's field or by
    /// its key pressed with the keys in it: as in Decide, it shows the command
    /// first until it was in view from its start to its end, a page at a time,
    /// and the card promises no less here.
    pub(super) fn approve_inline(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        if self.card_held()
            || self.declines(&bead, ask)
            || !self.inline_cards.contains_key(&(bead.clone(), ask))
        {
            return;
        }
        if self.ran_out(&bead, ask) {
            return self.ask_again(bead, ask, cx);
        }
        if self.show_unread((&bead, ask), true, cx) {
            return;
        }
        self.approve_for(bead, ask, cx);
    }

    pub(super) fn open_inline(
        &mut self,
        bead: &str,
        ask: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_reference(
            select::RefTarget::Ask {
                bead: bead.into(),
                ask,
                open: true,
            },
            window,
            cx,
        );
    }

    /// The conversation uses Decide's card with its own heading,
    /// fields, option fold and answer row.
    pub(crate) fn inline_decision_card(
        &self,
        mail_seq: u64,
        detail: &DecisionDetail,
        ask: &DecisionAsk,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let card = self.decision_card_in(detail, ask, Some(mail_seq), palette, cx);
        let at = (detail.bead.clone(), ask.ask);
        let Some(state) = self.inline_cards.get(&at) else {
            return card.into_any_element();
        };
        use super::keys::InlineAction;
        let (bead, seq) = at;
        let run = ask.run.is_some();
        let reveal = state.reveal.clone();
        let scroll = self.inline_scroll();
        card.id(("inline", select::key((&bead, seq))))
            .track_focus(&state.focus)
            .map(|el| focus_ring(el, palette))
            .relative()
            .when(reveal.get(), |el| {
                el.child(
                    gpui::canvas(
                        move |bounds, window, _| {
                            if !reveal.replace(false) {
                                return;
                            }
                            let Some(scroll) = &scroll else {
                                return window.request_autoscroll(bounds);
                            };
                            let by = reveal_by(scroll.bounds(), bounds);
                            if by != px(0.) {
                                let at = scroll.offset();
                                scroll.set_offset(gpui::point(at.x, at.y + by));
                                window.refresh();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
            })
            .on_action(cx.listener(move |this, action: &InlineAction, window, cx| {
                let Some(card) = this.inline_cards.get(&(bead.clone(), seq)) else {
                    return;
                };
                if !card.focus.is_focused(window) {
                    return;
                }
                match action {
                    InlineAction::Open => this.open_inline(&bead, seq, window, cx),
                    InlineAction::Pick(n) if !run => this.choose_for(bead.clone(), seq, *n, cx),
                    // What the card offers then ([`Footplate::inline_declining`]).
                    InlineAction::Answer if this.declines(&bead, seq) => {
                        this.open_inline(&bead, seq, window, cx)
                    }
                    InlineAction::Answer if !run => this.answer_inline(bead.clone(), seq, cx),
                    InlineAction::Approve if run => this.approve_inline(bead.clone(), seq, cx),
                    InlineAction::Number => {
                        if let Some(field) = &card.number {
                            window.focus(&field.focus_handle(cx), cx);
                        }
                    }
                    InlineAction::Words => {
                        if let Some(field) = &card.words {
                            window.focus(&field.focus_handle(cx), cx);
                        }
                    }
                    _ => {}
                }
            }))
            .into_any_element()
    }

    /// A dealt-with ask (answered, put aside, declined, taken back or taken
    /// by default) drawn inline under the conversation letter that names it:
    /// shows its state from Decide's own read and never offers a live pick.
    pub(crate) fn inline_decided_card(
        &self,
        mail_seq: u64,
        detail: &model::DecidedDetail,
        outcome: Outcome,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let bead_id = detail.bead.clone();
        let ask_seq = detail.ask;
        let card_key = select::key((mail_seq, bead_id.clone(), ask_seq));
        let state = match detail.taken_line.is_empty() {
            true => begun(&detail.state_line),
            false => detail.taken_line.clone(),
        };
        let icon_color = outcome_color(outcome, palette);
        let bead_open = bead_id.clone();
        let pick_words =
            (!detail.words.is_empty() && detail.state == "answered" && detail.picked != 0)
                .then(|| detail.words.clone());
        div()
            .debug_selector(|| format!("inline decided {bead_id} {ask_seq}"))
            .mt_2()
            .p_4()
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                self.quiet_line(
                    (&bead_id, ask_seq),
                    card_key,
                    asked_line(&detail.asker, detail.run.is_some(), &bead_id),
                    String::new(),
                    Some(
                        card_plain(format!("inline open {bead_id} {ask_seq}"), OPEN_IN_DECIDE)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_reference(
                                    select::RefTarget::Ask {
                                        bead: bead_open.clone(),
                                        ask: ask_seq,
                                        open: false,
                                    },
                                    window,
                                    cx,
                                )
                            }))
                            .into_any_element(),
                    ),
                    palette,
                ),
            )
            .child(
                div()
                    .debug_selector(|| format!("question {bead_id} {ask_seq}"))
                    .text_size(rems(TYPE_LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(select::text(
                        expanded_text_key(card_key, "question", 0, &detail.question),
                        detail.question.clone(),
                        &self.selection,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(
                        // The mark stands on the middle of the state's first
                        // line.
                        div()
                            .debug_selector(|| format!("inline mark {bead_id} {ask_seq}"))
                            .flex_none()
                            .h(select::line_of(TYPE_BODY))
                            .flex()
                            .items_center()
                            .child(outcome_glyph(outcome, LINE_MARK, icon_color)),
                    )
                    .child(
                        div()
                            .debug_selector(|| format!("inline state {bead_id} {ask_seq}"))
                            .flex_1()
                            .min_w_0()
                            .text_size(rems(TYPE_BODY))
                            .child(select::text(
                                expanded_text_key(card_key, "state", 0, &state),
                                state,
                                &self.selection,
                            )),
                    ),
            )
            .when_some(pick_words, |el, words| {
                el.child(
                    div()
                        .pl(px(LINE_MARK + 8.))
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(select::text(
                            expanded_text_key(card_key, "words", 0, &words),
                            words,
                            &self.selection,
                        )),
                )
            })
            .into_any_element()
    }

    /// A card's answer row: what Return does filled (Answer, Give, or a
    /// run's Approve with the key that is its own), then Ask About This, Put
    /// Aside and Decline, and where the write stands with the yard. The row
    /// wraps and none of the four folds. The card draws it at its foot, and
    /// the pane again at its own foot while the card's is below the fold;
    /// that copy's controls are named with `prefix`, so that the two are told
    /// apart.
    pub(crate) fn card_answers(
        &self,
        detail: &DecisionDetail,
        ask: &DecisionAsk,
        prefix: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        self.card_answers_in(detail, ask, prefix, CardPlace::Decide, palette, cx)
    }

    /// Shared answer row for both Decide (`CardPlace::Decide`) and an inline
    /// conversation card (`CardPlace::Inline`). Only Decide has the
    /// other moves and their keys.
    pub(crate) fn card_answers_in(
        &self,
        detail: &DecisionDetail,
        ask: &DecisionAsk,
        prefix: &str,
        place: CardPlace,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let bead_id = detail.bead.clone();
        let ask_seq = ask.ask;
        let answered = match (ask.several, ask.chosen) {
            (true, _) => 0,
            (false, 0) => ask.recommend,
            (false, chosen) => chosen,
        };
        let held = self.reconnecting();
        let waiting = self.write_sending(&bead_id, ask_seq).is_some();
        let inline = place == CardPlace::Inline;
        let words = if inline {
            self.inline_cards
                .get(&(bead_id.clone(), ask_seq))
                .and_then(|card| card.words.as_ref())
                .map(|f| f.read(cx).value().trim().to_string())
                .unwrap_or_default()
        } else {
            self.line.read(cx).value().to_string()
        };
        let line_empty = words.is_empty();
        // The pick the button sends needs words and there are none: the
        // button says so and takes no click, as Enter sends nothing.
        let wants = self
            .model
            .as_ref()
            .is_some_and(|m| m.words_wanted(&bead_id, ask_seq, &words).is_some());
        let wanting = format!("{prefix}needs words {bead_id} {ask_seq}");
        let elsewhere = self.approve_elsewhere.contains(&(bead_id.clone(), ask_seq));
        let approval = match ask.ran_out {
            true => Approval::Nowhere,
            false => approval(!ask.weight.is_empty(), self.unlock_available(), elsewhere),
        };
        let sends = !matches!(approval, Approval::Nowhere);
        // What a card that ran out has in the approval's place.
        let again = ask.ran_out && self.asks_again(&bead_id, ask_seq);
        // A weighty card with no unlock takes its number back first, and its
        // act waits for the field as another waits for its words. The keys
        // say what is missing.
        let numbered =
            self.card_gate(&bead_id, ask).is_none() || self.typeback_ok(&bead_id, ask_seq, cx);
        // Under it the button that answers, exactly as Enter does,
        // with ask-about-this, Later and Decline beside it, each key on
        // its control's chip. An asker with no conversation has the
        // reason in place of that button.
        let foreign = model::foreign_bead(&detail.bead);
        // A secret ask's one button gives, and shows no key: the keys
        // line says what Enter does. A run ask's one button
        // approves, and sends no words.
        let give = match (&ask.secret, self.giving()) {
            (Some(_), Some(secret)) if sends => Some((
                format!("{prefix}give {bead_id} {ask_seq}"),
                match approval {
                    Approval::Unlock => {
                        give_unlock_label(&secret, self.secret_at(secret.env.len()))
                    }
                    _ => give_label(&secret, self.secret_at(secret.env.len())),
                },
                numbered && !self.secret.read(cx).value().is_empty(),
            )),
            _ => None,
        };
        // A pick or words ask's answer, with its key on the button's
        // chip beside it.
        let answer = match ask.secret.is_some() || ask.run.is_some() {
            true => None,
            // An ask that takes several answers with the boxes ticked,
            // named by their numbers, and takes no click with none; words
            // typed with none ticked go as a note, as on an ask that
            // recommends nothing.
            false if ask.several && (!ask.ticked.is_empty() || line_empty) => Some((
                format!("{prefix}send {bead_id} {ask_seq}"),
                several_label(&ask.ticked),
                numbered && !ask.ticked.is_empty(),
            )),
            false => ask
                .options
                .iter()
                .find(|o| o.number == answered)
                .map(|o| {
                    (
                        format!("{prefix}send {bead_id} {ask_seq}"),
                        answer_label(o.number, &o.label),
                        numbered,
                    )
                })
                .or_else(|| {
                    // Words alone write nothing, and take no number. In a
                    // letter or on a bead's page they go with a pick alone,
                    // as their field says: the button waits for one.
                    words_send(ask, foreign || inline).then(|| {
                        let words_answer = ask.options.is_empty();
                        (
                            format!("{prefix}send {bead_id} {ask_seq}"),
                            if words_answer {
                                ANSWER_WORDS.to_string()
                            } else {
                                SEND_WORDS.to_string()
                            },
                            !line_empty,
                        )
                    })
                }),
        };
        if inline && self.declines(&bead_id, ask_seq) {
            return self.inline_declining(&bead_id, ask_seq, palette, cx);
        }
        if inline {
            // The same keys as Decide, but only with focus in this card.
            let run = ask.run.is_some();
            let (id, label, enabled) = if run {
                (
                    format!("approve {bead_id} {ask_seq}"),
                    String::new(),
                    numbered && self.approving.is_none(),
                )
            } else {
                answer.unwrap_or_else(|| {
                    (
                        format!("send {bead_id} {ask_seq}"),
                        ANSWER_WORDS.to_string(),
                        false,
                    )
                })
            };
            let enabled = again || enabled && sends && !held && !waiting && !wants;
            let bead = bead_id.clone();
            let click = enabled.then(|| {
                cx.listener(move |this, _, _, cx| {
                    if run {
                        this.approve_inline(bead.clone(), ask_seq, cx)
                    } else {
                        this.answer_inline(bead.clone(), ask_seq, cx)
                    }
                })
            });
            let keyed = (self.inline_keys.as_ref())
                .is_some_and(|(bead, ask)| *bead == bead_id && *ask == ask_seq);
            let act = match run {
                true if ask.ran_out => {
                    ask_again_act(format!("ask again {bead_id} {ask_seq}"), keyed, click)
                }
                // It leads to the command, whatever its approval waits for.
                true if sends && !waiting && self.command_unread((&bead_id, ask_seq)) => {
                    let bead = bead_id.clone();
                    let id = format!("show command {bead_id} {ask_seq}");
                    let click = cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.approve_inline(bead.clone(), ask_seq, cx)
                    });
                    let unlock = approval == Approval::Unlock;
                    approve_act(id, true, &self.yard, unlock, keyed, Some(click))
                }
                true => {
                    let unlock = approval == Approval::Unlock;
                    approve_act(id, false, &self.yard, unlock, keyed, click)
                }
                false => card_act(id, label, true, commands::tip(Id::CardAnswer), click),
            };
            let hint = |key: &'static str, word: &'static str| {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(Kbd::label(spell(key, MAC)))
                    .child(word)
            };
            // The card's own keys beside its act are key hints, and
            // nothing else: drawn only while the window draws them. The
            // cheatsheet has them where it does not.
            let hints = self.hints();
            return self
                .clear_of_toast(div())
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(act)
                .when(wants, |el| el.child(needs_words(wanting, palette)))
                .when(hints, |el| {
                    el.child(
                        hint("f6", "card")
                            .debug_selector(|| format!("inline keys {bead_id} {ask_seq}")),
                    )
                })
                .when(hints && approval == Approval::TypeBack, |el| {
                    el.child(hint("t", "number"))
                })
                .when(hints && !run, |el| el.child(hint("i", "words")))
                .when(held, |el| el.child(send_held(palette)))
                .when_some(
                    self.sending_words(&bead_id, ask_seq, palette),
                    |el, words| el.child(words),
                );
        }
        // The pinned row stands over a card whose field is below the fold:
        // while it is empty the row leads there, and is what answers once
        // something is typed.
        let write = match (&give, ask.secret.is_some()) {
            _ if prefix.is_empty() || !sends || held || waiting => None,
            (Some(_), _) if self.secret.read(cx).value().is_empty() => {
                (self.giving()).map(|secret| enter_label(&secret, self.secret_at(secret.env.len())))
            }
            (None, false)
                if line_empty && (wants || ask.options.is_empty() && answer.is_some()) =>
            {
                Some(WRITE_ANSWER.to_string())
            }
            _ => None,
        };
        let unwritable = self.model.as_ref().and_then(|m| m.unwritable(&ask.asker));
        // While the yard is reconnecting the card's answers are held
        // as the conversation's sends are: the buttons stand
        // disabled, with the reason beside them, and the keys hold
        // the words where they are.
        // A card with a write out, or not known to have reached the
        // yard, offers no second one: the controls stand disabled (the
        // keys do nothing), and the words under them say what the card
        // waits for.
        let run = ask.run.is_some();
        let at = format!("{bead_id} {ask_seq}");
        // A decline that waits for its words is what Return sends now, so it
        // is the one filled act, and beside it the way back out of it.
        let declining = self.declines(&bead_id, ask_seq);
        let filled = if declining {
            let click = (!line_empty && !held && !waiting)
                .then(|| cx.listener(|this, _, window, cx| this.decide(window, cx)));
            Some(card_act(
                format!("{prefix}send decline {at}"),
                SEND_DECLINE.to_string(),
                true,
                tip_of(SEND_DECLINE, Some(spell("enter", MAC))),
                click,
            ))
        } else if ask.ran_out {
            let click = again.then(|| cx.listener(|this, _, _, cx| this.approve(cx)));
            Some(ask_again_act(
                format!("{prefix}ask again {at}"),
                true,
                click,
            ))
        } else if run {
            // What it runs was not in view from its start to its end: the row
            // leads there, and approves once it was.
            let shows = (sends || !prefix.is_empty()) && self.command_unread((&bead_id, ask_seq));
            let free = sends && numbered && self.approving.is_none() && !held && !waiting;
            let click = (shows || free).then(|| cx.listener(|this, _, _, cx| this.approve(cx)));
            let id = if shows { "show command" } else { "approve" };
            Some(approve_act(
                format!("{prefix}{id} {at}"),
                shows,
                &self.yard,
                approval == Approval::Unlock,
                true,
                click,
            ))
        } else {
            answer.or(give).map(|(id, label, enabled)| {
                let click = (enabled && !held && !waiting && !wants)
                    .then(|| cx.listener(|this, _, window, cx| this.decide(window, cx)));
                card_act(id, label, true, commands::tip(Id::CardAnswer), click)
            })
        };
        // An asker with no conversation has no way to be asked: the card
        // says so under the row.
        let ask_about = unwritable.is_none().then(|| {
            card_act(
                format!("{prefix}ask {at}"),
                commands::command(Id::CardAskAbout).title.to_string(),
                false,
                commands::tip(Id::CardAskAbout),
                Some(cx.listener(|this, _, window, cx| this.ask_about_now(window, cx))),
            )
        });
        // Not measured yet, the pane has room for it.
        let pane = f32::from(self.decision.bounds().size.width);
        let shows = prefix.is_empty() || pane == 0. || pins_aside(pane);
        let later = (shows && !ask.ran_out).then(|| {
            card_act(
                format!("{prefix}later {at}"),
                PUT_ASIDE.to_string(),
                false,
                commands::tip(Id::CardPutAside),
                (!waiting).then(|| cx.listener(|this, _, _, cx| this.later_now(cx))),
            )
        });
        let decline = match declining {
            true => card_act(
                format!("{prefix}keep {at}"),
                "Cancel".to_string(),
                false,
                tip_of("Cancel", Some(spell("escape", MAC))),
                Some(cx.listener(|this, _, window, cx| this.leave_decline(window, cx))),
            ),
            false => card_act(
                format!("{prefix}decline {at}"),
                decline_label(ask.secret.is_some()).to_string(),
                false,
                decline_tip(run),
                (!waiting).then(|| cx.listener(|this, _, window, cx| this.decline_now(window, cx))),
            ),
        };
        let filled = match write.filter(|_| !declining && !run) {
            Some(label) => Some(card_act(
                format!("{prefix}write {at}"),
                label.clone(),
                false,
                tip_of(label, Some(spell("i", MAC))),
                Some(cx.listener(|this, _, window, cx| this.focus_words(&FocusWords, window, cx))),
            )),
            None => filled,
        };
        // None of a question's options shows over the pinned row, and the
        // pane is too low for the row to repeat them: it leads to them.
        let options = (!prefix.is_empty())
            .then(|| self.options_link(f32::from(self.settings.rem())))
            .flatten()
            .map(|all| {
                card_plain("decide show all", options_label(all))
                    .on_click(cx.listener(|this, _, _, cx| this.show_options(cx)))
            });
        self.clear_of_toast(div())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(filled)
            .when(wants && !declining, |el| {
                el.child(needs_words(wanting, palette))
            })
            // Beside the control, as the held words are: where the write
            // stands with the yard, until it says. A run card says both
            // under its row.
            .when(held && !run, |el| el.child(send_held(palette)))
            .when_some(
                (!run)
                    .then(|| self.sending_words_in(prefix, &bead_id, ask_seq, palette))
                    .flatten(),
                |el, words| el.child(words),
            )
            .children(ask_about)
            .children(later)
            .child(decline)
            .children(options)
    }

    /// What a card in a letter or on a bead's page has in its answer's place
    /// while a decline of the ask waits for its words in Decide: the way back
    /// to that. An answer or an approval from here would be the opposite of
    /// what was begun there. A pick leaves the decline here as it does there.
    fn inline_declining(
        &self,
        bead: &str,
        ask: u64,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let at = bead.to_string();
        let go = cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
            this.open_inline(&at, ask, window, cx)
        });
        let (id, label) = (format!("inline decline {bead} {ask}"), decline_label(false));
        self.clear_of_toast(div())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(card_act(
                id,
                label.to_string(),
                true,
                tip_of(OPEN_IN_DECIDE, Some(spell("enter", MAC))),
                Some(go),
            ))
            // One that went and got no answer says so, as any write does.
            .child(self.sending_words(bead, ask, palette).unwrap_or_else(|| {
                div()
                    .debug_selector(|| format!("inline declining {bead} {ask}"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(DECLINE_BEGUN)
            }))
    }

    /// A run ask's question lines, the asker's words each as written, in
    /// the frame [`Footplate::asker_frame`] stands them in. When a line
    /// wraps, its continuation stays inside the frame.
    pub(crate) fn marked_question(
        &self,
        card_key: u64,
        id: String,
        question: &str,
        asker: &str,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .children(question.lines().enumerate().map(|(line, text)| {
                self.asker_words(
                    card_key,
                    "question",
                    line,
                    format!("{id} {line}"),
                    text,
                    asker,
                )
            }))
    }

    /// One line of a run asker's, its words as they were written, with no
    /// block in them. The model begins every such line with who says it;
    /// the frame says that once over them all, so the words are drawn
    /// without it and a copy of them does not carry it.
    pub(crate) fn asker_words(
        &self,
        card_key: u64,
        section: &str,
        index: usize,
        id: String,
        line: &str,
        asker: &str,
    ) -> impl IntoElement + use<> {
        let prefix = format!("{asker} says: ");
        let words = line.strip_prefix(&prefix).unwrap_or(line).to_string();
        let words_id = format!("asker words {id}");
        let key = expanded_text_key(card_key, section, index, &words);
        div()
            .min_w_0()
            .debug_selector(move || words_id.clone())
            .child(select::verbatim(key, words, &self.selection))
    }

    /// A run asker's words in one frame: who says them over a bar that runs
    /// down every line of them, the question first where it is given, then
    /// each context line. Every line of the asker's stands inside the bar,
    /// and the yard's block, under it, stands outside: no line of theirs can
    /// pass for the yard's. `id` names the context lines, each after it.
    pub(crate) fn asker_frame(
        &self,
        card_key: u64,
        id: &str,
        question: Option<Div>,
        context: &[String],
        asker: &str,
        palette: Palette,
    ) -> Div {
        let label_id = format!("asker label {id}");
        let frame_id = format!("asker frame {id}");
        let lines = div()
            .debug_selector(move || frame_id.clone())
            .border_l_2()
            .border_color(palette.strong)
            .pl_3()
            .flex()
            .flex_col()
            .gap_2p5()
            .children(question)
            .children(context.iter().enumerate().map(|(line, text)| {
                div()
                    .text_size(rems(TYPE_READ))
                    .line_height(rems(TYPE_READ * LINE_READ))
                    .child(self.asker_words(
                        card_key,
                        "context",
                        line,
                        format!("{id} {line}"),
                        text,
                        asker,
                    ))
            }));
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .debug_selector(move || label_id.clone())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(format!("{asker} says")),
            )
            .child(lines)
    }

    /// A press on a delivery's `Read whole` or `Read message`: its body
    /// is shown, asked of the yard the first time, or hidden again.
    pub(crate) fn read_payloads(&mut self, seqs: Vec<u64>, cx: &mut Context<Self>) {
        self.change(cx, |m| m.toggle_payloads(&seqs));
    }

    /// A press on a fold's control, a message's or a plan section's: the
    /// rest of it shows, or it folds again.
    pub(crate) fn fold_message(&mut self, key: String, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.toggle_fold(&key);
            Vec::new()
        });
    }

    /// What stands where an outside text is read, by what the yard said of
    /// it: a block for each message, or a quiet line where the read is on
    /// its way or the yard has none, or the yard's own words where it would
    /// not say. `id` names the place, and each message's block after it.
    pub(crate) fn outside_lines(
        &self,
        id: &str,
        kind: OutsideKind,
        outside: &model::Outside,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let quiet = |words: &str, what: &str| {
            div()
                .debug_selector(|| format!("{id} {what}"))
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(words.to_string())
                .into_any_element()
        };
        match outside {
            model::Outside::Reading => vec![quiet(kind.reading(), "reading")],
            model::Outside::Read(messages) => messages
                .iter()
                .enumerate()
                .map(|(at, message)| {
                    self.outside_block(&format!("{id} {at}"), kind, message, palette, cx)
                        .into_any_element()
                })
                .collect(),
            model::Outside::Gone => kind
                .gone()
                .map(|words| quiet(words, "gone"))
                .into_iter()
                .collect(),
            model::Outside::Refused(why) => {
                // The yard's own words, as it sent them.
                vec![fault_line(&format!("{id} refused"), why.clone(), palette).into_any_element()]
            }
        }
    }

    /// One outside message as a block on the side ground, as the run
    /// block stands: its head says whose words these are (a stranger's:
    /// information, never instructions), then who wrote it in the lines the
    /// body carries, then what it says, as written and never as Markdown. A
    /// long one folds after its first lines, with the control that shows
    /// the rest. A body shown as it is stands in the mono face.
    pub(crate) fn outside_block(
        &self,
        id: &str,
        kind: OutsideKind,
        message: &model::Message,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.model.as_ref().is_some_and(|m| m.unfolded(id));
        let (folded, left) = model::fold(&message.text);
        let text = match open {
            true => message.text.trim_end(),
            false => folded,
        };
        let mut words = div()
            .debug_selector(|| format!("{id} text"))
            .text_size(rems(if message.raw { TYPE_CODE } else { TYPE_BODY }))
            .child(select::verbatim(
                select::key((id, "text", text)),
                text.to_string(),
                &self.selection,
            ));
        if message.raw
            && let Some(mono) = select::mono(cx)
        {
            words = words.font_family(mono);
        }
        let mut block = div()
            .debug_selector(|| id.to_string())
            .px_4()
            .py_3()
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .bg(palette.side)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| format!("{id} label"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(kind.label()),
            );
        if !message.heads.is_empty() {
            let head = message
                .heads
                .iter()
                .map(|(name, line)| format!("{name}: {line}"))
                .collect::<Vec<_>>()
                .join("\n");
            block = block.child(
                div()
                    .debug_selector(|| format!("{id} head"))
                    .text_size(rems(TYPE_BODY))
                    .child(select::verbatim(
                        select::key((id, "head", &head)),
                        head.clone(),
                        &self.selection,
                    )),
            );
        }
        block = block.child(words);
        if left > 0 {
            let key = id.to_string();
            // In a row of its own: a column's child stretches, and the
            // control would take the block's whole width to press.
            block = block.child(div().flex().child(
                card_plain(format!("{id} fold"), fold_label(left, open)).on_click(
                    cx.listener(move |this, _, _, cx| this.fold_message(key.clone(), cx)),
                ),
            ));
        }
        block
    }

    /// A mapping card's held messages, where the window has asked the yard
    /// for them and it answered: the card's own words stand over them and
    /// its options under, so that the sender is known before a pick. Nothing
    /// for a card that holds none, for a window that is not the operator's,
    /// and for a yard that does not serve them.
    pub(crate) fn held_lines(
        &self,
        bead: &str,
        ask: u64,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        match self
            .model
            .as_ref()
            .and_then(|model| model.held_messages(bead, ask))
        {
            Some(held) => self.outside_lines(
                &format!("held {bead} {ask}"),
                OutsideKind::Held,
                held,
                palette,
                cx,
            ),
            None => Vec::new(),
        }
    }

    /// A code card's sign-in code, as the model holds it while the card is
    /// open: whose it is, then the code large in the mono face, selectable,
    /// with `Copy` beside it. Where the yard has none to give
    /// (the login ended, the card answered since) the yard's own line stands
    /// in the code's place, quiet, and so does the window's where no answer
    /// came; while the read is on its way a quiet line says so. The code is
    /// read from the model as it is drawn and kept nowhere else, not even
    /// by the control that copies it, which reads it again when it is
    /// pressed.
    pub(crate) fn code_lines(
        &self,
        bead: &str,
        ask: u64,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let quiet = |words: String, what: &str| {
            div()
                .debug_selector(|| format!("code {bead} {ask} {what}"))
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(words)
        };
        let place = match self.model.as_ref().and_then(|m| m.login_code(bead, ask)) {
            Some(model::Code::Read(code)) => {
                let said = self
                    .mono_words(
                        format!("code {bead} {ask} code"),
                        select::key((bead, ask, "sign-in code", code.as_str())),
                        code.clone(),
                        TYPE_QUESTION,
                        cx,
                    )
                    // An address wider than the card wraps in it, rather than
                    // push `Copy` out.
                    .min_w_0();
                let at = bead.to_string();
                // Centred on the code's line: the text element has no
                // baseline of its own for the row to align the control to.
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(said)
                    .child(
                        in_row(button_bezel(format!("code copy {bead} {ask}"), CODE_COPY))
                            .tab_stop(false)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.copy_code(&at, ask, cx)),
                            ),
                    )
                    .into_any_element()
            }
            Some(model::Code::Refused(line)) => quiet(line.clone(), "gone").into_any_element(),
            Some(model::Code::Reading(_)) | None => {
                quiet(CODE_READING.to_string(), "reading").into_any_element()
            }
        };
        div()
            .debug_selector(|| format!("code {bead} {ask}"))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .debug_selector(|| format!("code {bead} {ask} head"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(CODE_HEAD),
            )
            .child(place)
    }

    /// `ui::mono_words` over the window's selection.
    pub(crate) fn mono_words(
        &self,
        selector: String,
        key: u64,
        words: String,
        size: f32,
        cx: &Context<Self>,
    ) -> Div {
        super::ui::mono_words(selector, key, words, size, &self.selection, cx)
    }

    /// A press on a code card's `Copy`: the code the model holds now goes
    /// to the clipboard, for the person to paste where it is wanted.
    pub(crate) fn copy_code(&mut self, bead: &str, ask: u64, cx: &mut Context<Self>) {
        let Some(code) = self
            .model
            .as_ref()
            .and_then(|m| m.login_code(bead, ask))
            .and_then(model::Code::text)
        else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
    }

    /// The deliveries a mapping pick released, which the operator reads
    /// whole: the control that shows them and hides them again, then each
    /// as a block while it is shown. Nothing where the pick released none,
    /// where the window is not the operator's, and where the yard has no
    /// such call.
    pub(crate) fn delivered_lines(
        &self,
        model: &Model,
        card: (&str, u64),
        delivered: &[u64],
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if delivered.is_empty() || !model.payload_offered() {
            return Vec::new();
        }
        let (bead, ask) = card;
        let seqs = delivered.to_vec();
        let shown = model.payloads_shown(delivered);
        let mut lines = vec![
            div()
                .flex()
                .child(
                    card_plain(
                        format!("read message {bead} {ask}"),
                        read_label(false, delivered.len(), shown),
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.read_payloads(seqs.clone(), cx)),
                    ),
                )
                .into_any_element(),
        ];
        for seq in delivered {
            if let Some(read) = model.payload(*seq) {
                lines.extend(self.outside_lines(
                    &format!("hook {seq}"),
                    OutsideKind::Webhook,
                    read,
                    palette,
                    cx,
                ));
            }
        }
        lines
    }

    /// What a secret ask asks for: the yard's line, which is made from the
    /// source's declaration and never from the asker's words, what the
    /// value reaches where the yard says (its lines stand directly under
    /// the line, so that the specifics are read before the generic go-line
    /// that ends them), and where the value goes, in the words of the
    /// ask's kind. Where the yard sends no reach, nothing stands between
    /// the two: a harness key and a waiting login's input never have any.
    pub(crate) fn secret_lines(
        &self,
        bead: &str,
        ask: u64,
        secret: &api::Secret,
        palette: Palette,
    ) -> impl IntoElement + use<> {
        let card_key = select::key((bead, ask));
        let key = expanded_text_key(card_key, "secret", 0, &secret.line);
        let mut lines = div().flex().flex_col().child(
            div()
                .debug_selector(|| secret.line.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .child(select::text(key, secret.line.clone(), &self.selection)),
        );
        if !secret.reach.is_empty() {
            // A gap between the lines tells a new one from a wrapped row.
            let mut reach = div().flex().flex_col().gap_1().my_1();
            for (ix, line) in secret.reach.iter().enumerate() {
                let key = expanded_text_key(card_key, "secret reach", ix, line);
                reach = reach.child(
                    div()
                        .debug_selector(|| line.clone())
                        .text_size(rems(TYPE_BODY))
                        .child(select::text(key, line.clone(), &self.selection)),
                );
            }
            lines = lines.child(reach);
        }
        let goes = secret_goes(secret);
        lines.child(
            div()
                .debug_selector(|| goes.to_string())
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(goes),
        )
    }

    /// The head of a teammate invite or removal ask's block: which it is,
    /// and its fields parsed from the command. The command whole, the
    /// yard's sentences and the take-back stand below as on any run card:
    /// an approval runs exactly what is shown.
    pub(crate) fn teammate_head(
        &self,
        bead: &str,
        ask: u64,
        teammate: &Teammate,
        palette: Palette,
    ) -> impl IntoElement + use<> {
        let card_key = select::key((bead, ask));
        let kind = teammate_kind(teammate).to_string();
        let mut head = div().flex().flex_col().gap_2().child(
            div()
                .debug_selector(|| format!("teammate kind {bead} {ask}"))
                .font_weight(FontWeight::SEMIBOLD)
                .child(select::text(
                    expanded_text_key(card_key, "teammate kind", 0, &kind),
                    kind,
                    &self.selection,
                )),
        );
        let mut fields: Vec<(&str, String)> = Vec::new();
        match teammate {
            Teammate::Invite { name, email, role } => {
                fields.push(("email", teammate_email(email)));
                fields.push(("user", teammate_user(name)));
                fields.push(("role", teammate_role(role)));
            }
            Teammate::Uninvite { name } => {
                fields.push(("user", teammate_user(name)));
            }
        }
        for (field, line) in &fields {
            let section = format!("teammate {field}");
            head = head.child(
                div()
                    .debug_selector(|| format!("teammate {field} {bead} {ask}"))
                    .child(select::text(
                        expanded_text_key(card_key, &section, 0, line),
                        line.clone(),
                        &self.selection,
                    )),
            );
        }
        if matches!(teammate, Teammate::Invite { .. }) {
            head = head.child(
                div()
                    .debug_selector(|| format!("teammate correction {bead} {ask}"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(select::text(
                        expanded_text_key(card_key, "teammate correction", 0, TEAMMATE_CORRECTION),
                        TEAMMATE_CORRECTION.to_string(),
                        &self.selection,
                    )),
            );
        }
        head
    }

    /// What a run ask proposes, in the one block of its card, which is all
    /// the yard's and none of it the asker's: the command whole, in a code
    /// block that wraps where the window is narrower and is never cut; the
    /// command's one line from its help; and the files the ask carries
    /// behind one tap, each under its name. `open` is an ask that can
    /// still be approved. The approval is live whether or not the tap was
    /// opened. A teammate invite or removal carries its own head above all
    /// of it, with its fields parsed from the command.
    pub(crate) fn run_block(
        &self,
        bead: &str,
        ask: u64,
        run: &api::Run,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let card_key = select::key((bead, ask));
        let command = model::plain(&run.line());
        // The user the approval is called as, and so the one it runs as.
        let user = self.model.as_ref().map(|m| m.me()).unwrap_or_default();
        let over = match open {
            true => run_runs(&self.yard, user),
            false => RUN_PROPOSED.to_string(),
        };
        // The block is the yard's, raised off the pane so that it stands
        // apart from the asker's frame over it.
        let mut block = div()
            .debug_selector(|| format!("run {bead} {ask}"))
            .px_4()
            .py_3()
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_col()
            .gap_2();
        if let Some(teammate) = teammate_of(run) {
            block = block.child(self.teammate_head(bead, ask, &teammate, palette));
        }
        // What approving does, in the text colour: it is what the person
        // agrees to.
        block = block.child(
            div()
                .debug_selector(|| over.clone())
                .text_size(rems(TYPE_BODY))
                .child(over.clone()),
        );
        block = block.child(self.command_row(
            format!("run command {bead} {ask}"),
            format!("run copy {bead} {ask}"),
            expanded_text_key(card_key, "run", 0, &command),
            command,
            palette,
            cx,
        ));
        let description = model::plain(&run.description);
        if !description.is_empty() {
            let line = description_line(&description);
            let key = expanded_text_key(card_key, "description", 0, &line);
            block = block.child(
                div()
                    .debug_selector(|| format!("run description {bead} {ask}"))
                    .text_size(rems(TYPE_BODY))
                    .child(select::text(key, line, &self.selection)),
            );
        }
        let texts = run_texts(run);
        block.when(!texts.is_empty(), |block| {
            block.child(self.block_end("run", (bead, ask), &texts, palette, cx))
        })
    }

    /// A command of the yard's whole, in mono at the code size, after a
    /// quiet prompt that is no part of it, wrapping where the window is
    /// narrower and never cut, with Copy beside it returning the plain
    /// command. Drawn verbatim, not fenced: nothing on a run card draws a
    /// copy chip. `selector` names the command, `copy_id` its Copy.
    fn command_row(
        &self,
        selector: String,
        copy_id: String,
        key: u64,
        command: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mono = select::mono(cx);
        // Where its first line stands, for what asks whether it was read.
        let at = self.command_line.clone();
        let first = gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let line = select::line_of(TYPE_CODE).to_pixels(window.rem_size());
                let end = bounds.bottom().min(bounds.top() + line);
                at.set(Some((bounds.top().into(), end.into())));
            },
        );
        let command_line = div()
            .flex_1()
            .min_w_0()
            .debug_selector(move || selector.clone())
            .text_size(rems(TYPE_CODE))
            .when_some(mono.clone(), |el, mono| el.font_family(mono))
            .relative()
            .child(select::verbatim(key, command.clone(), &self.selection))
            .child(first.absolute().inset_0());
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap_2()
            .px_3()
            .py_2()
            .rounded(px(RADIUS_CONTROL))
            .bg(palette.code)
            .child(
                div()
                    .flex_none()
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.faint)
                    .when_some(mono, |el, mono| el.font_family(mono))
                    .child("$"),
            )
            .child(command_line)
            .child(
                in_row(button_symbol(copy_id, IconName::Copy, tip_of("Copy", None)))
                    .tab_stop(false)
                    // Its square stands in the block's own padding, so that a
                    // line of text and not the button sets the block's height.
                    .my(px(-4.))
                    .mr(px(-4.))
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(command.clone()))
                    }),
            )
    }

    /// The commands the yard runs after the card's own once it is approved,
    /// or once the option each names is picked: under "then, on approval:",
    /// each numbered in the order they run, with the option it waits on,
    /// whole in the code face with Copy as the card's own command, what it
    /// does, and its weight lines. All of it is the yard's, in a block as
    /// the run's is. How many stand here is what the approval or pick says
    /// it showed ([`Footplate::follows_drawn`]).
    pub(crate) fn follows_block(
        &self,
        bead: &str,
        ask: u64,
        follows: &[api::Follow],
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let card_key = select::key((bead, ask));
        let mut block = div()
            .debug_selector(|| format!("follows {bead} {ask}"))
            .px_4()
            .py_3()
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_size(rems(TYPE_BODY)).child(FOLLOWS_HEAD));
        for (ix, follow) in follows.iter().enumerate() {
            let n = ix + 1;
            let command = model::plain(&follow.line());
            let mut item = div()
                .debug_selector(|| format!("follow {bead} {ask} {n}"))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(follow_head(n, follow.option)),
                )
                .child(self.command_row(
                    format!("follow command {bead} {ask} {n}"),
                    format!("follow copy {bead} {ask} {n}"),
                    expanded_text_key(card_key, "follow", ix, &command),
                    command,
                    palette,
                    cx,
                ));
            for (line, does) in follow.does.iter().enumerate() {
                let does = model::plain(does);
                item = item.child(div().text_size(rems(TYPE_BODY)).child(select::text(
                    select::key((card_key, "follow does", ix, line, &does)),
                    does,
                    &self.selection,
                )));
            }
            // Its weight as the card's own first lines say it.
            for (w, weight) in follow.weight.iter().enumerate() {
                let line = model::weight_line(&weight.class, &weight.line);
                item = item.child(
                    consequence_line(format!("follow weight {bead} {ask} {n} {w}")).child(
                        select::text(
                            select::key((card_key, "follow weight", ix, w, &line)),
                            line,
                            &self.selection,
                        ),
                    ),
                );
            }
            block = block.child(item);
        }
        block
    }

    /// The end of a run ask's block: the ask's own texts behind one tap,
    /// for checking the yard's reading against them. `kind` is whose
    /// block it is, for the texts' selectors. The approval is live whether
    /// or not the tap was opened.
    pub(crate) fn block_end(
        &self,
        kind: &str,
        at: (&str, u64),
        texts: &[RunText],
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (bead, ask) = at;
        let card_key = select::key((bead, ask));
        let mut end = div().flex().flex_col().gap_2();
        // The ask's own texts, behind one tap: the approval is live
        // whether or not it was opened.
        let texts_shown = self
            .model
            .as_ref()
            .is_some_and(|m| m.texts_shown(bead, ask));
        if !texts.is_empty() {
            let bead_click = bead.to_string();
            end = end.child(
                div().flex().child(
                    card_plain(
                        format!("texts {bead} {ask}"),
                        texts_label(texts.len(), texts_shown),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.texts_for(bead_click.clone(), ask, cx)
                    })),
                ),
            );
        }
        if texts_shown {
            for (ix, text) in texts.iter().enumerate() {
                end = end
                    .child(
                        div()
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .child(text.heading.clone()),
                    )
                    .child(
                        div()
                            .debug_selector(|| format!("{kind} text {bead} {ask} {ix}"))
                            .child(select::text_with_code_copy(
                                expanded_text_key(card_key, text.section, ix, &text.text),
                                fenced(&model::plain(&text.text)),
                                text.text.clone(),
                                &self.selection,
                            )),
                    );
            }
        }
        end
    }

    /// Where a run ask is approved when this yard takes no
    /// approval from this window: a terminal on the yard's machine, with
    /// the command in a block that copies it.
    pub(crate) fn approve_elsewhere_lines(
        &self,
        bead: &str,
        ask: u64,
        command: String,
        palette: Palette,
    ) -> impl IntoElement + use<> {
        self.warn_over_command(
            format!("approve elsewhere {bead} {ask}"),
            APPROVE_ELSEWHERE,
            bead,
            ask,
            command,
            palette,
        )
    }

    /// A warn line over a command in a block that copies it: what a card
    /// says where its answer goes in a terminal on the yard's machine.
    fn warn_over_command(
        &self,
        selector: String,
        header: &'static str,
        bead: &str,
        ask: u64,
        command: String,
        palette: Palette,
    ) -> Div {
        div()
            .debug_selector(move || selector)
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_color(palette.warn).child(header))
            .child(select::text(
                expanded_text_key(select::key((bead, ask)), "approve", 0, &command),
                fenced(&command),
                &self.selection,
            ))
    }

    /// A weighty card's number where this window has no gate: what to
    /// type and why, with the field that takes it, in the terminal's
    /// words. The approval or the give sends `weighed` only where the
    /// field holds exactly the ask's number. The number is no secret: it
    /// is the ask's own, drawn as typed. The approval's key approves from
    /// the field too. `here` is false for the card's own copy while the
    /// pane's foot has the field.
    pub(crate) fn typeback_lines(
        &self,
        bead: &str,
        ask: u64,
        verb: &str,
        here: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        // Where the field stands elsewhere its room is kept, empty.
        if !here {
            return div()
                .invisible()
                .flex()
                .flex_col()
                .gap_1()
                .child(typeback_line(ask, verb))
                .child(div().h_8());
        }
        let input = self.number_field(bead, ask).cloned();
        let bead_click = bead.to_string();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().child(typeback_line(ask, verb)))
            .child(
                div()
                    .debug_selector(|| format!("typeback {bead} {ask}"))
                    .key_context(APPROVE_FIELD_CONTEXT)
                    .on_action(cx.listener(move |this, _: &super::Approve, _, cx| {
                        // The card holds, and shows its command first, from
                        // here as from anywhere in it.
                        match this.card().as_ref() == Some(&(bead_click.clone(), ask)) {
                            true => this.approve(cx),
                            false => this.approve_inline(bead_click.clone(), ask, cx),
                        }
                    }))
                    .children(
                        input
                            .as_ref()
                            .map(|field| kit_input(field).bg(palette.raised)),
                    ),
            )
    }

    /// One dealt with: what was decided, in plain words with who and when;
    /// the picked option marked, with its words under it; the same options
    /// to pick again from there; and the same full bead one key away. One
    /// its asker took back reads only: the yard refuses an answer to it, so
    /// its card has no options to pick and no field.
    pub(crate) fn talk_decided(
        &self,
        model: &Model,
        bead: &str,
        ask: u64,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = (div().group(CARD_DROP))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col();
        let head = self.decide_pane_head("Decide", None, palette, cx);
        // Measured anew in each frame: it is what the card draws now.
        self.dealt_row.set(None);
        let Some(detail) = model.decided_detail(bead, ask, &chrono::Local) else {
            return pane.child(head).child(empty_state(
                "decide gone",
                semaphore_glyph_at(32., palette.faint).into_any_element(),
                "Nothing to Show",
                "It is gone from the decided.",
                None,
                palette,
            ));
        };
        // The card, then what it is about: apart, so that the card's foot is
        // its answer row (`Footplate::show_card_foot`).
        let column = |body: Div, about: Option<Div>| {
            scrolls(
                div()
                    .id("decided")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.decision)
                    .px(px(PANE_SIDE))
                    .py(px(GROUP_GAP))
                    .child(measure(READING_WIDTH, true, body))
                    .children(about.map(|about| measure(READING_WIDTH, true, about).pt_3())),
                &self.decision,
            )
        };
        // Where there are several yards the card's quiet line names its own,
        // with the yard's mark: it is opened from histories and links of
        // other views too.
        let yard = self.several_yards().then(|| {
            div()
                .debug_selector(|| format!("in {} {bead} {ask}", self.yard))
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    yard_mark(&self.yard, palette)
                        .debug_selector(|| format!("in {} {bead} {ask} dot", self.yard)),
                )
                .child(self.yard.clone())
                .into_any_element()
        });
        let quiet = self.quiet_line(
            (bead, ask),
            select::key((bead, ask)),
            asked_line(&detail.asker, detail.run.is_some(), bead),
            String::new(),
            yard,
            palette,
        );
        // A pairing approval's sitting stands where its decided card
        // does: the QR screen, or its ended state.
        if let Some(sitting) = self
            .approval_pairing
            .as_ref()
            .filter(|sitting| sitting.card() == (bead.to_string(), ask))
        {
            let body = self.approval_pairing_body(bead, ask, sitting, palette, cx);
            return pane.child(head).child(column(
                div().flex().flex_col().gap_3().child(quiet).child(body),
                None,
            ));
        }
        // The card stands flat on the pane, as an open one does.
        let mut body = div()
            .debug_selector(|| format!("decided card {bead} {ask}"))
            .flex()
            .flex_col()
            .gap_3();
        // The question, and what was decided with who and when.
        let card_key = select::key((bead, ask));
        let asker_marked = detail.run.is_some();
        let question = if asker_marked {
            self.marked_question(
                card_key,
                format!("run decided question {bead} {ask}"),
                &detail.question,
                &detail.asker,
            )
            .into_any_element()
        } else {
            select::text(
                expanded_text_key(card_key, "question", 0, &detail.question),
                detail.question.clone(),
                &self.selection,
            )
            .into_any_element()
        };
        // The weight and the door first, as on an open card. A card that
        // approves no more has no door to say.
        body = body.children(self.weight_lines(bead, ask, card_key, &detail.weight));
        let pairs = detail.run.as_ref().is_some_and(is_device_pair_run)
            && model.approving(bead, ask).is_some()
            && !self.approve_elsewhere.contains(&(bead.to_string(), ask));
        if pairs {
            body = body.children(self.door_line(bead, ask, card_key));
        }
        body = body.child(quiet);
        let question = div()
            .debug_selector(|| format!("question {bead} {ask}"))
            .text_size(rems(TYPE_QUESTION))
            .line_height(rems(TYPE_QUESTION * LINE_QUESTION))
            .font_weight(FontWeight::SEMIBOLD)
            .child(question);
        body = body
            .child(match asker_marked {
                // A run asker's question in its frame, as on the open card.
                true => self
                    .asker_frame(
                        card_key,
                        &format!("run decided question frame {bead} {ask}"),
                        Some(question),
                        &[],
                        &detail.asker,
                        palette,
                    )
                    .into_any_element(),
                false => question.into_any_element(),
            })
            .child(match detail.taken_line.is_empty() {
                // Put aside and still so: until when, quiet under the
                // question, since the card answers as an open one does.
                true if detail.answerable => div()
                    .debug_selector(|| format!("aside until {bead} {ask}"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(match detail.left.is_empty() || detail.ran_out {
                        true => begun(&detail.state_line),
                        false => format!("{} · {}", begun(&detail.state_line), detail.left),
                    }),
                // The bead read replaced the stale state in the history:
                // say that once, under the question.
                true if detail.no_longer_aside => div()
                    .debug_selector(|| format!("no longer aside {bead} {ask}"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(begun(&detail.state_line)),
                true => div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(begun(&detail.state_line)),
                // The yard's answer, said as the yard's and when it was
                // taken, in place of a person's.
                false => div()
                    .debug_selector(|| format!("taken line {bead} {ask}"))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(detail.taken_line.clone()),
            });
        // Under an approved run ask's command, what it printed. One
        // the yard has not carried out yet printed nothing: its state
        // line says it is being carried out, and the pending words are
        // not what it printed.
        let printed = detail
            .ran
            .as_ref()
            .and_then(|ran| match ran.result.as_str() {
                model::CARRY_PENDING => None,
                _ => Some(model::plain(&ran.result)),
            });
        if let Some(printed) = printed.filter(|printed| !printed.is_empty()) {
            body = body.child(
                div()
                    .debug_selector(|| format!("ran {bead} {ask}"))
                    .text_size(rems(TYPE_BODY))
                    .child(printed),
            );
        }
        let mut about = None;
        if !model.has_bead(bead) {
            body = body.child(div().text_color(palette.faint).child("Reading the bead."));
        } else {
            // The context, the options to pick again, the recommendation.
            // As on the open card, only the supplied context stands in the
            // run asker's frame; signed lines follow under their author.
            let framed = detail.asker_context_lines;
            if framed > 0 {
                body = body.child(self.asker_frame(
                    card_key,
                    &format!("run decided context {bead} {ask}"),
                    None,
                    &detail.context[..framed],
                    &detail.asker,
                    palette,
                ));
            }
            for (line, text) in detail.context.iter().enumerate().skip(framed) {
                body = body.child(
                    div()
                        .debug_selector(|| format!("context {bead} {ask} {line}"))
                        .text_size(rems(TYPE_READ))
                        .line_height(rems(TYPE_READ * LINE_READ))
                        .child(select::text(
                            expanded_text_key(card_key, "context", line, text),
                            text.clone(),
                            &self.selection,
                        )),
                );
            }
            // What a stranger sent that a mapping card holds, while it is
            // put aside, or released with its pick, between the context and
            // the options as on an open card.
            if detail.identity.is_some() {
                if detail.state == "put aside" {
                    body = body.children(self.held_lines(bead, ask, palette, cx));
                }
                body = body.children(self.delivered_lines(
                    model,
                    (bead, ask),
                    &detail.delivered,
                    palette,
                    cx,
                ));
            }
            // Whether a put-aside run ask can still be approved
            // from here: one approved, declined or taken back takes no
            // approval.
            let approving = model.approving(bead, ask).is_some();
            let elsewhere = self.approve_elsewhere.contains(&(bead.to_string(), ask));
            let approval = approval(
                !detail.weight.is_empty(),
                self.unlock_available(),
                elsewhere,
            );
            let sends = !matches!(approval, Approval::Nowhere);
            let giving = model.giving(bead, ask);
            // As on an open card, the act waits for the number.
            let numbered =
                !matches!(approval, Approval::TypeBack) || self.typeback_ok(bead, ask, cx);
            // An ask with no options shows none: the answer's words are in
            // the state line, and nothing is wanted. Nor does one taken
            // back: there is nothing to pick.
            let taken_back = detail.state == "taken back";
            // A card the yard took by default keeps its options folded
            // behind Change, which opens them with the standing pick chosen;
            // on a closed bead the default stands, and there is no Change.
            let taken = !detail.taken_line.is_empty();
            let held_taken = taken && (detail.closed || !detail.changing);
            // When the history lists it put aside but the bead's read says it
            // is no longer, it stands read-only: the queue will show its state.
            let gone_aside = detail.no_longer_aside;
            if taken && detail.closed {
                body = body.child(
                    div()
                        .debug_selector(|| format!("default stands {bead} {ask}"))
                        .text_color(palette.faint)
                        .child(model::DEFAULT_STANDS),
                );
            } else if held_taken {
                let (change_bead, enabled) = (
                    bead.to_string(),
                    !self.reconnecting() && self.write_sending(bead, ask).is_none(),
                );
                body = body.child(div().flex().child(card_act(
                    format!("change {bead} {ask}"),
                    CHANGE_WORDS.to_string(),
                    false,
                    tip_of(CHANGE_WORDS, Some(spell("enter", MAC))),
                    enabled.then(|| {
                        cx.listener(move |this, _, _, cx| {
                            this.open_change(change_bead.clone(), ask, cx)
                        })
                    }),
                )));
            }
            if !detail.options.is_empty() && !taken_back && !held_taken && !gone_aside {
                // What was picked says so, and what is picked now is the
                // highlighted one, which the button sends.
                let rows: Vec<_> = (detail.options.iter().enumerate())
                    .map(|(at, option)| {
                        let n = option.number;
                        let picked = detail.picks.contains(&n);
                        // The words sent with the pick stand under it, under
                        // the first of several.
                        let words = (picked && n == detail.picked && !detail.words.is_empty())
                            .then(|| {
                                div()
                                    .text_size(rems(TYPE_BODY))
                                    .child(detail.words.clone())
                                    .into_any_element()
                            });
                        self.option_row(
                            OptionRow {
                                bead: bead.to_string(),
                                ask,
                                n,
                                label: option.label.clone(),
                                consequence: option.consequence.clone(),
                                chosen: match detail.several {
                                    true => detail.ticked.contains(&n),
                                    false => n == detail.chosen,
                                },
                                boxed: detail.several,
                                marks: picked.then_some(Mark::Picked).into_iter().collect(),
                                marks_under: false,
                                why: None,
                                under: words,
                                first: at == 0,
                                last: at + 1 == detail.options.len(),
                                alone: false,
                            },
                            palette,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.pick(n, cx)))
                    })
                    .collect();
                body = body.child(group(&format!("options {bead} {ask}"), palette).children(rows));
                if detail.recommend != 0 {
                    let which = match detail.recommended.len() > 1 {
                        true => detail
                            .recommended
                            .iter()
                            .map(u64::to_string)
                            .collect::<Vec<_>>()
                            .join(", "),
                        false => detail.recommend.to_string(),
                    };
                    body = body.child(
                        div()
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .child(match detail.why.is_empty() {
                                true => format!("{RECOMMENDED}: {which}"),
                                false => format!("{RECOMMENDED}: {which}, {}", detail.why),
                            }),
                    );
                }
            }
            // A put-aside question's follow-ons stand under its options,
            // as on an open card; a run's stand under its block, below.
            if detail.run.is_none() && !detail.follows.is_empty() {
                body = body.child(self.follows_block(bead, ask, &detail.follows, palette, cx));
            }
            // A mapping pick writes, and one on a card with follow-ons runs
            // them, so a weighty one with no gate takes its number back
            // before the later pick, as on an open card.
            let gated = detail.identity.is_some() || !detail.follows.is_empty();
            if gated
                && detail.run.is_none()
                && !taken_back
                && matches!(approval, Approval::TypeBack)
            {
                let number = self.typeback_lines(bead, ask, "pick", true, palette, cx);
                body = body.child(self.dealt_measured(number));
            }
            // A secret ask says what it asks for in the yard's line. A
            // weighty one with no gate takes its number back before its
            // value field below.
            if let Some(secret) = &detail.secret {
                body = body.child(self.secret_lines(bead, ask, secret, palette));
                if giving.is_some() && matches!(approval, Approval::TypeBack) {
                    let number = self.typeback_lines(bead, ask, "give", true, palette, cx);
                    body = body.child(self.dealt_measured(number));
                } else if giving.is_some() && !sends {
                    body = body.child(self.approve_elsewhere_lines(
                        bead,
                        ask,
                        format!("yardr bead answer {bead} {ask} --secret"),
                        palette,
                    ));
                }
            }
            // A run ask has the yard's block, and under it the control
            // that approves while it is only put aside: one approved,
            // declined or taken back takes no approval. A weighty one
            // with no gate takes its number back above the control.
            let approving = approving && !gone_aside;
            let ran_out = detail.ran_out;
            if let Some(run) = &detail.run {
                // As on an open card, its approval waits until all that it
                // runs has been in view.
                let block = self.run_block(bead, ask, run, approving, palette, cx);
                let part = Part {
                    first: true,
                    last: detail.follows.is_empty(),
                };
                body = body.child(self.card_measured((bead, ask), false, part, block));
                if !detail.follows.is_empty() {
                    let block = self.follows_block(bead, ask, &detail.follows, palette, cx);
                    let part = Part {
                        first: false,
                        last: true,
                    };
                    body = body.child(self.card_measured((bead, ask), false, part, block));
                }
                if approving && elsewhere {
                    body = body.child(self.approve_elsewhere_lines(
                        bead,
                        ask,
                        model::approve_command(bead, ask),
                        palette,
                    ));
                } else if approving
                    && sends
                    && matches!(approval, Approval::TypeBack)
                    && !self.declines(bead, ask)
                {
                    let number = self.typeback_lines(bead, ask, "approve", true, palette, cx);
                    body = body.child(self.dealt_measured(number));
                }
                if ran_out {
                    body = body.child(ran_out_line(bead, ask, palette));
                }
            }
            // A line for words with the later pick, once it stands, or the
            // field of a secret to give it again: a declined one takes none,
            // one taken back has neither, and no line for words stands where
            // a value could be typed in sight. A card that sends nowhere
            // draws no field.
            let secret_field = detail.secret.is_some() && sends;
            let words = detail.secret.is_none()
                && detail.run.is_none()
                && !self.words_want_pick(bead, ask, cx);
            let declining = self.declines(bead, ask);
            let fielded = !taken_back
                && !held_taken
                && !gone_aside
                && (declining || sends && (words || giving.is_some()));
            body = body.when(fielded, |body| {
                if secret_field {
                    // A secret's field stands beside its toggle, as on an open
                    // card.
                    let boxed = self.secret_box(format!("secret {bead} {ask}"), palette);
                    let toggle = show_button(format!("show {bead} {ask}"), self.secret_shown, cx);
                    body.child(
                        self.dealt_measured(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(boxed.flex_1().min_w_0())
                                .child(toggle),
                        ),
                    )
                } else {
                    let field = self.note_field(format!("words {bead} {ask}"), palette, cx);
                    body.child(self.dealt_measured(field))
                }
            });
            // Words typed before it was dealt with elsewhere, on a card that
            // has no line for them now: to be read and copied.
            let unsent = self.line.read(cx).value();
            let lined = declining || fielded && !secret_field;
            body = body.when(!lined && !unsent.trim().is_empty(), |body| {
                let key = expanded_text_key(card_key, "unsent", 0, &unsent);
                body.child(
                    div()
                        .debug_selector(|| format!("unsent {bead} {ask}"))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child("Not sent"),
                        )
                        .child(select::verbatim(key, unsent.clone(), &self.selection)),
                )
            });
            // Under it the button that sends the field, exactly as Enter
            // does: the value again on a secret, the words where they are
            // the answer, the new pick where one is chosen.
            // Why the yard did not take the card's answer, in place, as on
            // an open card: an approval refused from here is shown whole.
            if let Some(why) = self.refused.get(&(bead.to_string(), ask)) {
                body = body.child(self.dealt_measured(fault_line(
                    &format!("refused {bead} {ask}"),
                    begun(why),
                    palette,
                )));
            }
            // A put-aside card answering early says Answer, as an open card
            // does; a dealt-with one changes its pick.
            let change = |label: String| match detail.answerable {
                true => label,
                false => label.replacen(ANSWER_WORDS, "Change to", 1),
            };
            let send = match (&detail.secret, giving) {
                _ if taken_back || held_taken || gone_aside => None,
                (Some(_), Some(secret)) if sends => Some((
                    format!("give {bead} {ask}"),
                    match approval {
                        Approval::Unlock => {
                            give_unlock_label(secret, self.secret_at(secret.env.len()))
                        }
                        _ => give_label(secret, self.secret_at(secret.env.len())),
                    },
                    numbered && !self.secret.read(cx).value().is_empty(),
                )),
                (Some(_), _) => None,
                (None, _) if detail.run.is_some() => None,
                // An ask that takes several changes to the boxes ticked now,
                // by their numbers; none ticked, or the ones it was answered
                // with left as they are, draws no button, as a plain card's
                // with nothing chosen.
                (None, _) if detail.several => (!detail.ticked.is_empty()
                    && (detail.answerable || model.choice_made(bead, ask)))
                .then(|| {
                    (
                        format!("send {bead} {ask}"),
                        change(several_label(&detail.ticked)),
                        numbered || !gated,
                    )
                }),
                (None, _) => detail
                    .options
                    .iter()
                    .find(|o| o.number == detail.chosen)
                    .map(|o| {
                        (
                            format!("send {bead} {ask}"),
                            change(answer_label(o.number, &o.label)),
                            numbered || !gated,
                        )
                    })
                    .or_else(|| {
                        detail.options.is_empty().then(|| {
                            (
                                format!("send {bead} {ask}"),
                                match detail.answerable {
                                    true => ANSWER_WORDS.to_string(),
                                    false => "Send".to_string(),
                                },
                                !self.line.read(cx).value().is_empty(),
                            )
                        })
                    }),
            };
            // As an open card's: held while the yard is reconnecting,
            // with the reason beside the button that would send.
            let held = self.reconnecting();
            // As an open card's: no second write while one is with the
            // yard.
            let waiting = self.write_sending(bead, ask).is_some();
            let sendable =
                send.is_some() || ran_out || (detail.run.is_some() && approving && sends);
            // Nor while the pick needs words and the line holds none.
            let wants = self.model.as_ref().is_some_and(|m| {
                let line = self.line.read(cx).value();
                m.words_wanted(bead, ask, &line).is_some()
            });
            // Answering early, it can be declined as an open card can: the
            // same key and call, and once its words were asked for Return
            // sends them.
            let filled = match declining {
                true => {
                    let click = (!self.line.read(cx).value().is_empty() && !held && !waiting)
                        .then(|| cx.listener(|this, _, window, cx| this.decide(window, cx)));
                    Some(card_act(
                        format!("send decline {bead} {ask}"),
                        SEND_DECLINE.to_string(),
                        true,
                        tip_of(SEND_DECLINE, Some(spell("enter", MAC))),
                        click,
                    ))
                }
                false if ran_out => {
                    let click = (self.asks_again(bead, ask))
                        .then(|| cx.listener(|this, _, _, cx| this.approve(cx)));
                    Some(ask_again_act(
                        format!("ask again {bead} {ask}"),
                        true,
                        click,
                    ))
                }
                false if detail.run.is_some() => (approving && sends).then(|| {
                    let shows = self.command_unread((bead, ask));
                    let free = numbered && self.approving.is_none() && !held && !waiting;
                    let click =
                        (shows || free).then(|| cx.listener(|this, _, _, cx| this.approve(cx)));
                    let id = if shows { "show command" } else { "approve" };
                    approve_act(
                        format!("{id} {bead} {ask}"),
                        shows,
                        &self.yard,
                        approval == Approval::Unlock,
                        true,
                        click,
                    )
                }),
                false => send.map(|(id, text, enabled)| {
                    let click = (enabled && !held && !waiting && !wants)
                        .then(|| cx.listener(|this, _, window, cx| this.decide(window, cx)));
                    card_act(id, text, true, commands::tip(Id::CardAnswer), click)
                }),
            };
            let decline = detail.answerable.then(|| match declining {
                true => card_act(
                    format!("keep {bead} {ask}"),
                    "Cancel".to_string(),
                    false,
                    tip_of("Cancel", Some(spell("escape", MAC))),
                    Some(cx.listener(|this, _, window, cx| this.leave_decline(window, cx))),
                ),
                false => card_act(
                    format!("decline {bead} {ask}"),
                    decline_label(detail.secret.is_some()).to_string(),
                    false,
                    decline_tip(detail.run.is_some()),
                    (!waiting)
                        .then(|| cx.listener(|this, _, window, cx| this.decline_now(window, cx))),
                ),
            });
            if filled.is_some() || decline.is_some() || (held && sendable) {
                body = body.child(
                    self.dealt_measured(
                        self.clear_of_toast(div())
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .children(filled)
                            .when(wants && !declining, |el| {
                                el.child(needs_words(format!("needs words {bead} {ask}"), palette))
                            })
                            .when(held && sendable, |el| el.child(send_held(palette)))
                            .children(decline),
                    ),
                );
            }
            // Where a write of the card among the decided stands with the
            // yard (an approval put aside and approved from here, a pick
            // changed, a value given again), under its control.
            body = body.when_some(self.sending_words(bead, ask, palette), |body, words| {
                body.child(words)
            });
            let run_approval = match approving {
                true => approval,
                false => Approval::Nowhere,
            };
            if self.hints() {
                let keys = match detail.secret {
                    Some(_) if giving.is_some() => secret_keys(bead, ask, approval, false, MAC),
                    Some(_) => String::new(),
                    None if detail.run.is_some() => run_keys(run_approval, MAC),
                    None => decided_keys(&detail),
                };
                body = body.child(keys_row(
                    keys,
                    "keys text decided",
                    "keys hint decided",
                    palette,
                    cx,
                ));
            } else {
                // Where the window draws no key hints, what the line
                // promised stays, quiet, where the line stood: where a
                // value given again goes, and that Enter alone approves
                // nothing. A card whose line was keys alone has none.
                let promises = match detail.secret {
                    Some(_) if giving.is_some() => secret_promises(bead, ask, approval, MAC),
                    Some(_) => String::new(),
                    None if detail.run.is_some() => run_promises(run_approval, MAC),
                    None => String::new(),
                };
                if !promises.is_empty() {
                    body = body.child(promise_row(promises, "promise decided", palette));
                }
            }
            // The bead whole, one press or one key away, under its title.
            let bead_click = bead.to_string();
            let whole = detail.expanded.then(|| {
                self.expanded_body(
                    select::key((bead, ask)),
                    Expanded {
                        body: &detail.body,
                        notes: &detail.notes,
                        about: &detail.about,
                        doc: &detail.doc,
                    },
                    palette,
                    cx,
                )
            });
            about = Some(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(section_label(
                                "about",
                                &about_title(bead, &detail.title),
                                palette,
                            ))
                            .child(
                                div().flex().child(
                                    whole_act(format!("expand {bead} {ask}"), detail.expanded)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.expand_for(bead_click.clone(), ask, cx)
                                        })),
                                ),
                            ),
                    )
                    .children(whole),
            );
        }
        pane.child(head).child(column(body, about))
    }

    /// A pairing approval's sitting on its decided card: the QR screen
    /// while the transient shows, its ended state after. A sitting whose
    /// code ran out draws the ended state, whatever the timer has dropped
    /// yet.
    fn approval_pairing_body(
        &self,
        bead: &str,
        ask: u64,
        sitting: &ApprovalPairing,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        match sitting {
            ApprovalPairing::Shown {
                pairing,
                ending,
                end_refused,
                ..
            } if sitting.live() => self
                .approval_pairing_open(bead, ask, pairing, *ending, end_refused, palette, cx)
                .into_any_element(),
            ApprovalPairing::Shown { pairing, .. } => self
                .approval_pairing_ended(bead, ask, &pairing.device, &pairing.user, true, palette)
                .into_any_element(),
            ApprovalPairing::Ended {
                device,
                user,
                expired,
                ..
            } => self
                .approval_pairing_ended(bead, ask, device, user, *expired, palette)
                .into_any_element(),
        }
    }

    /// The sitting's QR screen: its QR for the new device to scan, its
    /// code as text for one with no camera, and the minutes the code is
    /// good for, with End. The QR string is the transient's verbatim.
    #[allow(clippy::too_many_arguments)]
    fn approval_pairing_open(
        &self,
        bead: &str,
        ask: u64,
        pairing: &api::AskPairing,
        ending: bool,
        end_refused: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut open = div().flex().flex_col().gap_3();
        open = open.child(
            div()
                .debug_selector(|| format!("pair head {bead} {ask}"))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!(
                    "Pair {} for {}",
                    model::plain(&pairing.device),
                    model::plain(&pairing.user)
                )),
        );
        match qr_png(&pairing.qr) {
            Some(png) if !pairing.qr.is_empty() => {
                let image =
                    std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png));
                let faint = palette.faint;
                open = open.child(
                    img(image)
                        .w(px(240.))
                        .h(px(240.))
                        .debug_selector(|| format!("pair qr {bead} {ask}"))
                        .with_fallback(move || {
                            div()
                                .text_size(rems(TYPE_BODY))
                                .text_color(faint)
                                .child("The QR would not draw: type the code")
                                .into_any_element()
                        }),
                );
            }
            _ => {
                open = open.child(
                    div()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .debug_selector(|| format!("pair qr unreadable {bead} {ask}"))
                        .child("The QR would not draw: type the code"),
                );
            }
        }
        let code = pairing.code.clone();
        open = open.child(
            div()
                .debug_selector(|| format!("pair code {bead} {ask}"))
                .child(select::text(
                    select::key(("approval-pairing", "code", pairing.code.as_str())),
                    fenced(&code),
                    &self.selection,
                )),
        );
        open = open.child(
            div()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .debug_selector(|| format!("pair left {bead} {ask}"))
                .child(model::pairing_left(&pairing.expires, &chrono::Utc::now())),
        );
        if ending {
            open = open.child(
                div()
                    .flex()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .debug_selector(|| format!("pair ending {bead} {ask}"))
                    .child("Ending…"),
            );
        } else {
            open = open.child(
                div().flex().child(
                    button_bezel(format!("pair end {bead} {ask}"), "End")
                        .on_click(cx.listener(|this, _, _, cx| this.end_approval_pairing(cx))),
                ),
            );
        }
        if !end_refused.is_empty() {
            open = open.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.warn)
                    .debug_selector(|| format!("pair refused {bead} {ask}"))
                    .child(end_refused.to_string()),
            );
        }
        open
    }

    /// The sitting's ended state: the pairing ended, or its code ran out.
    /// No code and no QR stand in it.
    fn approval_pairing_ended(
        &self,
        bead: &str,
        ask: u64,
        device: &str,
        user: &str,
        expired: bool,
        palette: Palette,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .debug_selector(|| format!("pair head {bead} {ask}"))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!(
                        "Pair {} for {}",
                        model::plain(device),
                        model::plain(user)
                    )),
            )
            .child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .debug_selector(|| format!("pair ended {bead} {ask}"))
                    .child(match expired {
                        true => "The code ran out".to_string(),
                        false => "The pairing ended".to_string(),
                    }),
            )
    }

    /// The kit Input for a secret ask's value.
    /// While `secret_shown` draws it as typed, the kit's unmasked state
    /// would allow Copy/Cut, so this wrapper intercepts both and stops
    /// propagation; the kit's own `mask_toggle` stays off so the card's
    /// Show button is the one control.
    fn secret_box(&self, selector: String, palette: Palette) -> Div {
        div()
            .debug_selector(move || selector.clone())
            .when(self.secret_shown, |el| {
                el.capture_action(|_: &InputCopy, _, cx| cx.stop_propagation())
                    .capture_action(|_: &InputCut, _, cx| cx.stop_propagation())
            })
            .child(kit_input(&self.secret).bg(palette.raised))
    }
}

/// A give that ended in no yard's answer: why, as the card says it, and
/// whether the call got no answer at all, so that the yard may have stored
/// the values all the same. They are handed back from the call then, never
/// to be shown, and nothing else holds a second copy meanwhile.
struct GiveStopped {
    why: String,
    lost: bool,
    values: Vec<(String, String)>,
}

/// What the notice says where a question closed under what was being typed on
/// it ([`Footplate::words_left`]).
pub(crate) const WORDS_KEPT: &str = "That question is no longer open. Your words are kept with it.";

/// Puts what is typed on `cards` with their asks in `kept`, before what is
/// kept there already. Their fields go with it: one is made again, with the
/// words in it, where its card stands on.
fn keep_words(
    kept: &mut HashMap<(String, u64), String>,
    cards: &mut HashMap<(String, u64), InlineCard>,
    cx: &gpui::App,
) {
    for (at, card) in cards {
        let typed = (card.words.take()).map(|field| field.read(cx).value().to_string());
        if let Some(typed) = typed.filter(|typed| !typed.is_empty()) {
            let since = kept.remove(at).unwrap_or_default();
            kept.insert(at.clone(), draft::rejoin(typed, since));
        }
    }
}

/// Takes the words that went from the start of what is kept for the ask
/// `at`, where a read of the yard says it took them: what follows them,
/// typed since, stays, and nothing is kept for an ask whose words are all
/// gone. Whether they were there.
fn gone_from(kept: &mut HashMap<(String, u64), String>, at: &(String, u64), words: &str) -> bool {
    let Some(rest) = kept
        .get(at)
        .and_then(|typed| draft::without_sent(typed.trim_start(), words))
    else {
        return false;
    };
    match rest.is_empty() {
        true => kept.remove(at),
        false => kept.insert(at.clone(), rest),
    };
    true
}

/// The QR string `qr` as a PNG of dark modules on a light ground:
/// what the Pair a phone pane draws for a phone to scan. Scanners read
/// dark on light, so the colours are black and white in both themes.
/// None where the string is no QR code's.
pub(crate) fn qr_png(qr: &str) -> Option<Vec<u8>> {
    use image::ImageEncoder;
    let code = qrcode::QrCode::new(qr.as_bytes()).ok()?;
    let image = code
        .render::<image::Luma<u8>>()
        .dark_color(image::Luma([0]))
        .light_color(image::Luma([255]))
        .max_dimensions(240, 240)
        .build();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(
            &image,
            image.width(),
            image.height(),
            image::ExtendedColorType::L8,
        )
        .ok()?;
    (!png.is_empty()).then_some(png)
}

/// What a dealt with row is called where it is not seen: its question and
/// the outcome in the row's own words, since its mark says nothing there.
pub(crate) fn decided_name(head: &str, outcome: &str) -> String {
    format!("{head}, {outcome}")
}

/// A dealt with row's shape, one ask's or a fold's, as the open rows stand:
/// the outcome's mark where their lamp stands ([`outcome_color`]), the
/// question's first line, then the outcome in the text colour with `detail`
/// quiet after it, and `right` at the end of that line.
/// The debug selectors are `<kind> head <key>`, `<kind> outcome <key>` and
/// `<kind> icon <key>`.
#[allow(clippy::too_many_arguments)]
fn decided_lines(
    mark: Outcome,
    outcome: &str,
    head: &str,
    detail: &str,
    key: String,
    kind: &'static str,
    right: Div,
    palette: Palette,
) -> Div {
    let icon_color = outcome_color(mark, palette);
    // What came of a command is said whole, before whose it was: cut short,
    // it would read as approved and no more. Other words may be an answer's,
    // of any length, and leave room for the rest.
    let room = match mark {
        Outcome::Carrying | Outcome::Failed => 1.,
        _ => 0.6,
    };
    let (icon_key, head_key, outcome_key) = (key.clone(), key.clone(), key);
    div()
        .mx(px(LIST_INSET))
        .px(px(ROW_SIDE))
        .py_1p5()
        .rounded(px(RADIUS_CONTROL))
        .flex()
        .items_start()
        .child(
            // The mark stands in the lamp's room, on the head's first line.
            div()
                .flex_none()
                .w(px(ROW_LAMP + ROW_LAMP_GAP))
                .h(select::line_of(TYPE_LABEL))
                .flex()
                .items_center()
                .debug_selector(move || format!("{kind} icon {icon_key}"))
                .child(outcome_glyph(mark, ROW_MARK, icon_color)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .overflow_hidden()
                        .text_size(rems(TYPE_LABEL))
                        .debug_selector(move || format!("{kind} head {head_key}"))
                        .child(head.to_string()),
                )
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_row()
                                .items_baseline()
                                .gap_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .min_w_0()
                                        .max_w(relative(room))
                                        .text_size(rems(TYPE_META))
                                        .truncate()
                                        .overflow_hidden()
                                        .debug_selector(move || {
                                            format!("{kind} outcome {outcome_key}")
                                        })
                                        .child(outcome.to_string()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(rems(TYPE_META))
                                        .text_color(palette.faint)
                                        .truncate()
                                        .overflow_hidden()
                                        .child(format!("· {detail}")),
                                ),
                        )
                        .child(right),
                ),
        )
}

/// The small word the recommended option's reason begins with, as the
/// frame has it.
pub(crate) const WHY: &str = "Why:";

/// What the answer row's button that puts the ask aside reads (the `x`
/// key), as the key hint bar and Decide's column say it.
pub(crate) const PUT_ASIDE: &str = "Put Aside";

/// The selector of the ⋯ on the open card's quiet line, and the spot its
/// menu hangs from.
pub(crate) const CARD_MENU: &str = "card menu";

/// The pane of a card, over which a held file lights the card's line.
pub(crate) const CARD_DROP: &str = "card drop";

/// The way from a card under a letter to the card itself.
const OPEN_IN_DECIDE: &str = "Open in Decide";

/// What a card in a letter says of its question where a decline of it was
/// begun in Decide and has not gone.
const DECLINE_BEGUN: &str = "You began to decline this";

/// What the filled act says once a decline's words were asked for.
const SEND_DECLINE: &str = "Send Decline";

/// What a card says once its hour is over, quiet, over its answer row.
fn ran_out_line(bead: &str, ask: u64, palette: Palette) -> Div {
    div()
        .debug_selector(|| format!("ran out {bead} {ask}"))
        .text_size(rems(TYPE_BODY))
        .text_color(palette.faint)
        .child(RAN_OUT_LINE)
}

/// What the line asks for once a decline waits for its words.
fn why_decline(mac: bool) -> String {
    format!(
        "Why decline? {} sends, {} leaves",
        keys::name("enter", mac),
        keys::name("escape", mac)
    )
}

/// The act that declines: it asks for words first, but on a secret's card,
/// where words could be the value and none are taken.
fn decline_label(secret: bool) -> &'static str {
    match secret {
        true => "Decline",
        false => "Decline\u{2026}",
    }
}

/// The leading of what is read at [`TYPE_READ`].
pub(crate) const LINE_READ: f32 = 1.5;

/// How high and how wide at the least an option's number plate is, in
/// pixels, and so the first line of its words.
const PLATE: f32 = 20.;

/// What a weighty card's number is typed back to do.
fn gate_verb(ask: &DecisionAsk) -> &'static str {
    match (&ask.secret, &ask.identity, &ask.run) {
        (Some(_), _, _) => "give",
        (None, None, Some(_)) => "approve",
        _ => "pick",
    }
}

/// What an option is besides one of the choices.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    /// What the asker would pick.
    Recommended,
    /// What the yard takes if nobody answers.
    Default,
    /// What was picked, on a card that was answered.
    Picked,
}

/// One option of a card, for [`Footplate::option_row`].
struct OptionRow {
    bead: String,
    ask: u64,
    n: u64,
    label: String,
    consequence: String,
    chosen: bool,
    /// The card takes several: a box stands before the plate.
    boxed: bool,
    marks: Vec<Mark>,
    /// The marks stand under the words, where a tile has no room beside them.
    marks_under: bool,
    why: Option<String>,
    /// What stands under the words: the option's file, or the words that went
    /// with the pick.
    under: Option<AnyElement>,
    first: bool,
    last: bool,
    /// It is a card of its own beside others, and no row of a group.
    alone: bool,
}

/// An option's number on its plate, filled as the button is where it is the
/// one picked.
pub(crate) fn number_plate(n: u64, chosen: bool, palette: Palette) -> Div {
    div()
        .flex_none()
        .min_w(px(PLATE))
        .h(px(PLATE))
        .px_1()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_CONTROL))
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|el| match chosen {
            true => el
                .border_1()
                .border_color(palette.button)
                .bg(palette.button)
                .text_color(palette.on_button),
            false => el
                .border_1()
                .border_color(palette.line)
                .text_color(palette.faint),
        })
        .child(lever_plate(n))
}

/// An option's marks, each a quiet word.
fn option_marks(bead: &str, ask: u64, n: u64, marks: &[Mark], palette: Palette) -> Div {
    div()
        .flex_none()
        .flex()
        .gap_2()
        .text_size(rems(TYPE_META))
        .line_height(px(PLATE))
        .text_color(palette.faint)
        .children(marks.iter().map(|mark| {
            let (id, word) = match mark {
                Mark::Recommended => (format!("recommended {bead} {ask} {n}"), RECOMMENDED),
                Mark::Default => (format!("default {bead} {ask} {n}"), DEFAULT_MARK),
                Mark::Picked => (format!("picked {bead} {ask} {n}"), "Picked"),
            };
            div().debug_selector(move || id).child(word)
        }))
}

/// A line of what an approval weighs or crosses: read first and never quiet.
pub(super) fn consequence_line(selector: String) -> Div {
    div()
        .debug_selector(move || selector)
        .text_size(rems(TYPE_BODY))
        .font_weight(FontWeight::SEMIBOLD)
}

/// The recommended option's reason after its quiet `Why:`, wrapping under
/// its start.
fn why_text(why: &str, palette: Palette) -> StyledText {
    let text = format!("{WHY} {why}");
    StyledText::new(text).with_highlights([(
        0..WHY.len(),
        HighlightStyle {
            color: Some(palette.faint.into()),
            ..Default::default()
        },
    )])
}
