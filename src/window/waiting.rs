//! The parked beads' moves block, which the Lines details draw (and
//! Decide's band of a parked bead, `decide.rs`, where its moves fold or its
//! flow is broken; otherwise that band draws its own answer row), and what
//! the moves do: pick one, write its note, make it.

use gpui::{ClickEvent, Context, Div, Focusable, Window, div, prelude::*, rems};
use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    kbd::Kbd,
};

use super::ask::card_kit_button;
use super::chrome::fault_line;
use super::decide::says;
use super::keys::{MAC, spell};
use super::ui::{button_plain, in_row, keys_hint, tip_of, tipped};
use super::words::begun;
use super::{FocusWords, Footplate};
use crate::model::{self, Effect, Model, Selected, WaitingDetail, WaitingMove};
use crate::theme::{Palette, TYPE_BODY, TYPE_META};

/// What the card says under its moves while the yard is reconnecting, which
/// stand faint: nothing is queued, and the move is made by hand once the
/// yard answers.
pub(crate) const MOVE_HELD: &str = "The yard is not answering. Make the move once it does.";

/// What the card says while a move is with the yard: no second one goes
/// after it.
pub(crate) const MOVE_UNDERWAY: &str = "The move is with the yard.";

/// What a move that wants words says on its button until the line holds
/// some.
pub(crate) const NEEDS_NOTE: &str = "needs a note";

/// [`NEEDS_NOTE`] on a move's button, where the yard's words for the move do
/// not say it already ("send back to shape (note required)").
pub(crate) fn note_words(label: &str) -> &'static str {
    match says(label, "note required") {
        true => "",
        false => NEEDS_NOTE,
    }
}

/// What the card says of a bead whose flow does not resolve, under the
/// yard's own words: no move exists to offer until the flow is fixed.
pub(crate) const NO_MOVE_UNTIL_FIXED: &str = "No move is offered until the flow is fixed.";

/// What the Lines details of a bead in a stage of people say, where the
/// moves would stand, on a yard from before `Waiting`: the stage's
/// mechanism, to every reader alike. It offers no button and does not say
/// that this reader may move the bead.
pub(crate) const STAGE_HELP: &str =
    "This stage is moved by its people: yardr review on the yard's machine offers them its moves.";

/// A broken flow or template belongs beside the affected moves in
/// both panes. It is part of the card, independent of the window toast.
pub(crate) fn move_error(bead: &str, kind: &str, why: &str, palette: Palette) -> Div {
    fault_line(
        &format!("waiting {kind} error {bead}"),
        why.to_string(),
        palette,
    )
}

/// The keys under a bead's move block. Several moves are picked by number;
/// a lone move stands `picked`, but where the bead was moved on to it under
/// the open card.
pub(crate) fn waiting_keys(moves: usize, picked: bool) -> String {
    match moves {
        0 => String::new(),
        1 if picked => "i note · enter makes the move".to_string(),
        1 => "1 pick the move · i note · enter makes it".to_string(),
        n => format!("1-{n} pick a move · i note · enter makes it"),
    }
}

/// The keys of a folded card, as they stand under it: the moves are shown
/// first, then picked as today.
pub(crate) fn waiting_keys_folded() -> String {
    "enter shows the moves · i note".to_string()
}

/// What the folded moves' control says on its face: the yard's words for a
/// move to a stage, with no stage named.
pub(crate) const MOVE_TO: &str = "Move To\u{2026}";

/// What the folded moves' control says after them: how many it shows.
pub(crate) fn folded_count(moves: usize) -> String {
    format!("Show All {moves}")
}

/// What Return says when it makes no move because none is picked.
pub(crate) const PICK_A_MOVE: &str = "Pick a move first";

/// The control that draws the line for a move's note.
pub(crate) const ADD_NOTE: &str = "Add a Note";

/// What Enter says of a move whose kind this build does not know.
pub(crate) fn not_makeable(label: &str, kind: &str) -> String {
    format!("{label} cannot be made from here: footplate knows no move of kind {kind}")
}

/// What Return says when the move it would make wants words.
pub(crate) const NOTE_WANTED: &str = "This move needs a note";

impl Footplate {
    /// The bead whose moves are in view: a parked bead's card, or the Lines
    /// details of a bead whose moves `BeadMoves` serves. The settings and
    /// the Agents view stand where the card does, the Feedback form or what is
    /// asked for a yard stands over it, and the keys are not for moves that are not in view.
    pub(crate) fn waiting_card(&self) -> Option<String> {
        if self.row_covered() || self.form_over() {
            return None;
        }
        let model = self.model.as_ref()?;
        match model.selected()? {
            Selected::Waiting(bead) => Some(bead.clone()),
            // The details draw "Reading the bead." and no block until the
            // bead is read; a drawer beside another row shuts as a bead
            // opens full width, so none is open here. Opened from Lines
            // the moves end its Description, and no other tab has them.
            Selected::Bead(bead)
                if model.has_moves(bead)
                    && model.has_bead(bead)
                    && self.inspector.page_has_cards() =>
            {
                Some(bead.clone())
            }
            _ => None,
        }
    }

    /// How many moves the open parked card or bead detail offers: the line
    /// for the note stands where there are any.
    pub(crate) fn waiting_moves(&self) -> usize {
        let Some(bead) = self.waiting_card() else {
            return 0;
        };
        self.model
            .as_ref()
            .and_then(|m| m.waiting_detail(&bead, &chrono::Utc::now()))
            .map_or(0, |detail| detail.moves.len())
    }

    /// Whether the parked `bead`'s card draws the line for a note: once it
    /// was asked for (`i`, or Add a Note), while it holds words, and while
    /// the picked move needs one.
    pub(crate) fn noting_move(&self, model: &Model, bead: &str, cx: &Context<Self>) -> bool {
        self.decide_note.as_deref() == Some(bead)
            || !self.line.read(cx).value().is_empty()
            || model.picked_move(bead).is_some_and(|at| {
                model
                    .waiting_detail(bead, &chrono::Utc::now())
                    .and_then(|detail| detail.moves.into_iter().find(|how| how.number == at))
                    .is_some_and(|how| how.note_required)
            })
    }

    /// The control that stands where the note's line would: a press does
    /// what `i` does, which draws the line and types in it.
    pub(crate) fn add_note(&self, cx: &mut Context<Self>) -> Div {
        let id = "parked note";
        let button = in_row(button_plain(id, ADD_NOTE))
            .tab_stop(false)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.focus_words(&FocusWords, window, cx)
            }));
        // The words of a plain button stand where the text over it does.
        div().flex().ml(-rems(0.5)).child(tipped(
            button,
            id,
            tip_of(ADD_NOTE, Some(spell("i", MAC))),
        ))
    }

    /// The moves under the bead, on its card and at the end of its Lines
    /// details alike: the yard's error where its flow does not resolve, or
    /// its words for the stage's template that broke and the moves all the
    /// same; one button for each move; the line for the note where `noting`
    /// has it drawn, else what draws it; why the yard refused the last move;
    /// and the keys.
    pub(crate) fn moves_block_noting(
        &self,
        detail: &WaitingDetail,
        noting: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let bead = detail.bead.clone();
        let mut block = div().flex().flex_col().gap_2p5();
        // A flow that does not resolve offers no move: the error stands
        // where the moves would, and the bead stays readable whole.
        if !detail.flow_error.is_empty() {
            return block
                .child(move_error(&bead, "flow", &detail.flow_error, palette))
                .child(
                    div()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(NO_MOVE_UNTIL_FIXED),
                );
        }
        // A stage whose ask did not come: the error stands where it
        // would, and the moves under it.
        if !detail.template_error.is_empty() {
            block = block.child(move_error(
                &bead,
                "template",
                &detail.template_error,
                palette,
            ));
        }
        if detail.moves.is_empty() {
            return block;
        }
        let words = self.line.read(cx).value().to_string();
        let has_words = !words.trim().is_empty();
        // While the yard is reconnecting the moves are held as a
        // conversation's Send is: faint, with the reason under them.
        let held = self.reconnecting();
        let underway = self.moving.contains(&(self.session, bead.clone()));
        let mut buttons = div().flex().flex_wrap().items_center().gap_2();
        // What comes into view on a page as a move is picked, but for why it was
        // refused: the picked one, or all of them as a number unfolds them.
        let refused = self.refused.contains_key(&(bead.clone(), 0));
        let picked = detail.moves.iter().any(|how| how.chosen);
        // A long uniform list stands folded behind the one control, which
        // unfolds it: expanding is local, so its click stands even while
        // the moves are held.
        if detail.folded {
            let expand = bead.clone();
            buttons = buttons.child(folded_moves_button(
                &bead,
                detail.moves.len(),
                cx.listener(move |this, _: &ClickEvent, _: &mut Window, cx| {
                    this.expand_moves(expand.clone(), cx)
                }),
                palette,
            ));
        } else {
            for how in &detail.moves {
                let waits = how.note_required && !has_words;
                let click = (!held && !underway).then(|| {
                    let bead = bead.clone();
                    let number = how.number;
                    cx.listener(
                        move |this, _: &ClickEvent, window: &mut Window, cx| match waits {
                            true => this.note_move(bead.clone(), number, window, cx),
                            false => this.make_move(bead.clone(), number, cx),
                        },
                    )
                });
                let button = move_button(&bead, how, waits, self.hints(), click);
                buttons = match how.chosen && !refused {
                    true => buttons.child(self.foot_part(div().child(button))),
                    false => buttons.child(button),
                };
            }
        }
        let buttons = self.clear_of_toast(buttons);
        block = block.child(match refused || picked {
            true => buttons,
            false => self.foot_part(buttons),
        });
        block = block.child(match noting {
            true => self.note_frame(format!("waiting note {bead}"), palette, cx),
            false => self.add_note(cx),
        });
        // Why the yard did not take the last move, whole, or that it did
        // not answer: it is the card's, until the next move is made.
        if let Some(why) = self.refused.get(&(bead.clone(), 0)) {
            let line = format!("waiting refused {bead}");
            block =
                block.child(self.foot_part(div().child(fault_line(&line, begun(why), palette))));
        }
        if held {
            block = block.child(
                div()
                    .debug_selector(|| format!("waiting held {bead}"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(MOVE_HELD),
            );
        } else if underway {
            block = block.child(
                div()
                    .debug_selector(|| format!("waiting underway {bead}"))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(MOVE_UNDERWAY),
            );
        }
        // The keys under the moves are key hints and nothing else: the
        // line stands only while the window draws them.
        if !self.hints() {
            return block;
        }
        block.child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_baseline()
                .gap_1()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(div().child(match detail.folded {
                    true => waiting_keys_folded(),
                    false => waiting_keys(
                        detail.moves.len(),
                        detail.moves.iter().any(|how| how.chosen),
                    ),
                }))
                .child(div().child("·"))
                .child(keys_hint("keys hint waiting", cx)),
        )
    }

    /// The one line a yard from before `Waiting` gets where a bead's moves
    /// would stand in its Lines details: who moves its stage. It is a line
    /// and no more: nothing to press, and no claim that this reader may move
    /// the bead.
    pub(crate) fn stage_help_line(&self, bead: &str, palette: Palette) -> Div {
        div()
            .debug_selector({
                let bead = bead.to_string();
                move || format!("stage help {bead}")
            })
            .text_size(rems(TYPE_BODY))
            .text_color(palette.faint)
            .child(STAGE_HELP)
    }

    /// Enter in a parked bead's card or a Lines detail, and a click on a
    /// move: the move the pick names, or the only one offered. A move that
    /// wants words and finds the line empty is not made, and says so; so
    /// does Enter where none is picked ([`Model::picked_move`]).
    pub(crate) fn make_picked_move(&mut self, bead: String, cx: &mut Context<Self>) {
        if self.card_held() {
            return;
        }
        // Folded moves stand unfolded first: expanding is local, so it
        // goes even while the yard is not answering.
        if self.model.as_ref().is_some_and(|m| m.moves_folded(&bead)) {
            self.change(cx, |m| {
                m.expand_moves(&bead);
                Vec::new()
            });
            return;
        }
        // Moves are held as a conversation's sends are: nothing is queued.
        if self.reconnecting() {
            return;
        }
        let session = self.session;
        // One at a time: the revision refuses the same move made twice,
        // but the window does not make it twice.
        if self.moving.contains(&(session, bead.clone())) {
            return;
        }
        let Some(model) = self.model.as_ref().filter(|_| self.client.is_some()) else {
            return;
        };
        let Some((how, revision)) = model.move_to_make(&bead) else {
            let offered = model
                .waiting_detail(&bead, &chrono::Utc::now())
                .map_or(0, |detail| detail.moves.len());
            if offered > 0 {
                self.notice(PICK_A_MOVE.to_string(), cx);
            }
            return;
        };
        // A kind this build does not know is not asked of the yard, and so
        // is not said to be unanswered by it.
        if !how.makeable() {
            return self.notice(not_makeable(&how.label, &how.kind), cx);
        }
        let words = self.line.read(cx).value().trim().to_string();
        if how.note_required && words.is_empty() {
            return self.notice(NOTE_WANTED.to_string(), cx);
        }
        let title = model
            .waiting_detail(&bead, &chrono::Utc::now())
            .map_or_else(|| bead.clone(), |detail| detail.title);
        let made = [model::plain(&how.label), title]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        self.moving.insert((session, bead.clone()));
        self.refused.remove(&(bead.clone(), 0));
        self.notice(String::new(), cx);
        let call = (bead.clone(), words);
        self.ask_in(
            session,
            cx,
            move |client, me| client.move_bead(&call.0, &how, &call.1, &revision, me),
            move |this, moved, cx| {
                this.moving.remove(&(session, bead.clone()));
                match moved {
                    // The bead is not ours to move any more: its row goes
                    // at once, and its note with it. The yard's `advanced`
                    // event reads the board and the flows. The next bead
                    // stands in its place with the same moves, so which one
                    // moved is said, with a way to it but on its own page.
                    Ok(_) => {
                        this.change_in(session, cx, |m| m.moved(&bead));
                        this.forget_note(session, &bead, cx);
                        let said = model::Notice::done(made);
                        let on_it = (this.model.as_ref())
                            .is_some_and(|m| m.selected() == Some(&Selected::Bead(bead.clone())));
                        let said = match on_it && session == this.session {
                            true => said,
                            false => said.with(model::NoticeAct::Show(model::Show::Bead(bead))),
                        };
                        this.say_in(session, said, cx);
                    }
                    // Whatever the yard said, the bead may stand as it did
                    // not when the row was read: the parked beads and the
                    // bead are read again, and the card says why. A call
                    // that ended without an answer is never said to have
                    // moved the bead, nor not to have.
                    Err(err) => {
                        let refused = (bead.clone(), 0);
                        this.refused_in(session, refused, model::not_moved(&err), cx);
                        this.change_in(session, cx, |m| {
                            let mut effects =
                                vec![Effect::Waiting, Effect::Bead { bead: bead.clone() }];
                            effects.extend(m.reread_bead_moves(&bead));
                            effects
                        });
                    }
                }
            },
        );
    }

    /// A click on a move: it is picked, and made at once.
    pub(crate) fn make_move(&mut self, bead: String, number: usize, cx: &mut Context<Self>) {
        // Held before it is picked, too: the second press of a double click
        // is on the bead that opened under it.
        if self.card_held() {
            return;
        }
        self.change(cx, |m| {
            m.choose_move(&bead, number as u64);
            Vec::new()
        });
        self.make_picked_move(bead, cx);
    }

    /// A press on a move that wants a note its line does not hold: the move
    /// is picked, which draws the line, and the keys type in it.
    pub(crate) fn note_move(
        &mut self,
        bead: String,
        number: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change(cx, |m| {
            m.choose_move(&bead, number as u64);
            Vec::new()
        });
        self.focus_words(&FocusWords, window, cx);
    }

    /// A click on the folded moves' control: the moves stand unfolded,
    /// with none picked.
    pub(crate) fn expand_moves(&mut self, bead: String, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.expand_moves(&bead);
            Vec::new()
        });
    }

    /// The card or the page of `bead` is left with `typed` in its line: where
    /// it has a note, the move that was written for is kept with it, and else
    /// nothing is. A page whose moves were not read again has its note kept
    /// and not in the line.
    pub(crate) fn keep_noted_move(&mut self, bead: &str, typed: &str) {
        let kept = self.ask_words.get(&(bead.to_string(), 0));
        let noted = !typed.is_empty() || kept.is_some_and(|kept| !kept.is_empty());
        let Some(model) = self.model.as_mut() else {
            return;
        };
        match noted {
            true => model.keep_move(bead),
            false => model.forget_move(bead),
        }
    }

    /// The note that went with a move is not kept for the bead: it has
    /// moved, and a note typed for its next stage is not this one. It was
    /// kept where the row was left (the line's text goes with the open
    /// row, and a yard that is not open keeps its own). The Lines details
    /// of the bead stay open on it when it is moved, so no row change
    /// empties the line there: it would hold the note when the bead is
    /// parked for the person again.
    fn forget_note(&mut self, session: u64, bead: &str, cx: &mut Context<Self>) {
        let at = (bead.to_string(), 0);
        if session == self.session {
            self.ask_words.remove(&at);
            let open = self.model.as_ref().and_then(|m| m.selected());
            if open == Some(&Selected::Bead(bead.to_string())) {
                self.set_line(String::new(), cx);
            }
            return;
        }
        let yard = self
            .held
            .iter()
            .find(|(_, held)| held.session == session)
            .map(|(yard, _)| yard.clone());
        if let Some(kept) = yard.and_then(|yard| self.kept_words.get_mut(&yard)) {
            kept.remove(&at);
        }
    }

    /// Esc in a parked bead's card or a Lines detail, with the window
    /// holding the keys: the pick first, then the words, as an ask's card
    /// has it. Esc in the line leaves the line alone, and what is typed stays.
    pub(crate) fn leave_waiting(
        &mut self,
        bead: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.line.focus_handle(cx).is_focused(window) {
            window.focus(&self.focus.clone(), cx);
            return;
        }
        let mut cleared = false;
        self.change(cx, |m| {
            cleared = m.clear_move(&bead);
            Vec::new()
        });
        let text = self.line.read(cx).value().to_string();
        if !cleared && !text.is_empty() {
            self.set_line_in_window(String::new(), Some(window), cx);
            self.ask_words.remove(&(bead.clone(), 0));
            self.draft_cleared(bead, 0, text, cx);
        }
    }
}

/// One move of a card as a button, in the yard's words and as it served
/// them. The pick is the one to take: the primary button, ending in the key
/// that makes it while the window draws its key hints (`hints`), and
/// saying that key under the pointer where it draws none; the rest are
/// bezels. A move that wants words says so on its button until the
/// line holds some, and a click on it draws that line. A click on any other
/// is the move made.
fn move_button(
    bead: &str,
    how: &WaitingMove,
    waits: bool,
    hints: bool,
    click: Option<impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static>,
) -> Button {
    let id = format!("waiting move {bead} {}", how.number);
    let enabled = click.is_some();
    card_kit_button(id.clone(), enabled)
        .map(|el| if how.chosen { el.primary() } else { el })
        .map(|el| match how.chosen && !hints {
            true => tipped(
                el,
                &id,
                tip_of(how.label.clone(), Some(spell("enter", MAC))),
            ),
            false => el,
        })
        .accessibility_label(how.label.clone())
        .when_some(click, |el, click| el.on_click(click))
        .max_w_full()
        // What a move does is said whole: its words wrap where the pane is
        // narrower than they are.
        .h_auto()
        .min_h_8()
        .py_1()
        .child(div().min_w_0().whitespace_normal().child(how.label.clone()))
        .when(how.chosen && hints, |el| {
            el.child(Kbd::label(spell("enter", MAC)))
        })
        .when(waits && !note_words(&how.label).is_empty(), |el| {
            el.child(
                div()
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .child(note_words(&how.label)),
            )
        })
}

/// A folded list's one control, in the shape of the moves it stands for:
/// the yard's words for a move to a stage, and quiet after them how many it
/// shows. A press stands them unfolded.
fn folded_moves_button(
    bead: &str,
    count: usize,
    click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    palette: Palette,
) -> Div {
    div().flex().child(
        card_kit_button(format!("waiting moves {bead}"), true)
            .accessibility_label(format!("{MOVE_TO} {}", folded_count(count)))
            .on_click(click)
            .child(MOVE_TO)
            .child(
                div()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(folded_count(count)),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words under a card and what Enter says when it makes no move.
    #[test]
    fn the_card_s_keys_and_refusals_are_said_in_plain_words() {
        assert_eq!(waiting_keys(0, false), "");
        assert_eq!(waiting_keys(1, true), "i note · enter makes the move");
        assert_eq!(
            waiting_keys(1, false),
            "1 pick the move · i note · enter makes it"
        );
        for picked in [false, true] {
            assert_eq!(
                waiting_keys(3, picked),
                "1-3 pick a move · i note · enter makes it"
            );
        }
        assert_eq!(waiting_keys_folded(), "enter shows the moves · i note");
        assert_eq!(MOVE_TO, "Move To\u{2026}");
        assert_eq!(folded_count(12), "Show All 12");
        assert_eq!(PICK_A_MOVE, "Pick a move first");
        assert_eq!(NOTE_WANTED, "This move needs a note");
        assert_eq!(note_words("Send back"), NEEDS_NOTE);
        assert_eq!(note_words("Send back (note required)"), "");
        assert_eq!(
            not_makeable("close it", "close"),
            "close it cannot be made from here: footplate knows no move of kind close"
        );
    }
}
