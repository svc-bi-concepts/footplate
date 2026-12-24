//! Whether what a run card's approval runs was read: in Decide, in a
//! conversation, on a bead's page and among the yard's notices alike. The asker
//! decides how much stands over a command and how long it is, and a card
//! promises that nothing is approved that was not shown. So the command counts
//! as read once its start and after that its end were in view with nothing
//! over them, each in two frames one after the other: a window that was resized
//! draws one frame at the old place before its list stands where it belongs,
//! and what passed in that one nobody has seen.
//!
//! The rules are plain functions; [`Footplate::measured`] draws what they are
//! asked of.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{Bounds, Context, Div, Pixels, Window, px};

use super::Footplate;
use crate::{model::Model, select};

/// Two places closer than this are one.
const NEAR: f32 = 0.5;

/// Where what a run card's approval runs, its command and what the yard runs
/// after it, stood in the window in the last frame that drew it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drawn {
    /// The card ([`card_key`]).
    card: u64,
    /// The frame, by [`Footplate::frame`].
    frame: u64,
    top: f32,
    /// The command's own first line, under what its block says over it: from
    /// where to where it stands.
    first: (f32, f32),
    end: f32,
    sides: (f32, f32),
}

/// Which part of that a measured block is: the first has its start, the last
/// its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Part {
    pub first: bool,
    pub last: bool,
}

/// Whether the start and the end of a command are in view, whose first line
/// stands from the one to the other of `first` and which goes on to `end`,
/// between the sides `(left, right)`: between `from` and `to` of the window, and
/// clear of the `toast`.
fn sight(
    first: (f32, f32),
    end: f32,
    (left, right): (f32, f32),
    (from, to): (f32, f32),
    toast: Option<Bounds<Pixels>>,
) -> (bool, bool) {
    let clear = |top: f32, end: f32| {
        let size = gpui::size(px(right - left), px((end - top).max(0.)));
        let part = Bounds::new(gpui::point(px(left), px(top)), size);
        toast.is_none_or(|toast| !toast.intersects(&part))
    };
    let start = first.0 >= from - NEAR && first.1 <= to + NEAR && clear(first.0, first.1);
    let all = end > from && end <= to + NEAR && clear(first.0.max(from), end);
    (start, all)
}

/// How far a command was read.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Read {
    /// The words it had: others are to be read again.
    text: u64,
    /// Its start was in view, and after that its end.
    start: bool,
    end: bool,
    /// The last frame that had it, what was in sight there, and what was in the
    /// one right before.
    frame: u64,
    now: (bool, bool),
    before: (bool, bool),
    /// Whether the frame after that one would tell more, and whether one has
    /// said yet whether it was read.
    more: bool,
    known: bool,
    /// Whether its card's button says another thing under its reader, who is to
    /// be told: its words changed, or its end came into view after the button
    /// had led there.
    turned: bool,
}

/// How far each command was read, by its card ([`card_key`]).
pub(crate) type Reads = Rc<RefCell<HashMap<u64, Read>>>;

impl Read {
    /// Takes in a frame, in which the start and the end were in `sight` or not.
    /// A conversation stands at its end, so that the last lines of a long
    /// command are in view first: its end counts once its start was in view.
    fn takes(&mut self, text: u64, frame: u64, sight: (bool, bool)) {
        if self.text != text {
            *self = Read {
                text,
                turned: self.frame > 0,
                ..Default::default()
            };
        }
        self.before = match self.frame + 1 == frame {
            true => self.now,
            false => (false, false),
        };
        (self.frame, self.now) = (frame, sight);
        self.start |= sight.0 && self.before.0;
        let ends = !self.end && self.start && sight.1 && self.before.1;
        self.end |= ends;
        self.turned |= ends && self.known;
        self.more = match self.start {
            true => sight.1 && !self.end,
            false => sight.0,
        };
        self.known |= !self.more;
    }
}

/// A run card, by the following session of its yard and its ask.
pub(super) fn card_key(session: u64, bead: &str, ask: u64) -> u64 {
    select::key((session, bead, ask))
}

/// How far Show Command scrolls, from where what it shows starts, where the
/// command's `first` line and all of it end, and where the room for the card
/// does, each from the view's top: to its start under the pane's inset, but as
/// far as the first line needs where what is said over it fills a low pane; or,
/// where that was `started` and is passed, on by a page with a line or two of
/// the last one kept, and no further than its end needs.
fn command_step(started: bool, top: f32, first: f32, end: f32, floor: f32) -> f32 {
    let to_start = (top - super::metrics::PANE_SIDE).max(first - floor);
    // Not seen yet, below the view's top, or scrolled past altogether.
    if !started || to_start > 1. || end <= 0. {
        return to_start;
    }
    (end + super::metrics::PANE_SIDE - floor).clamp(0., (floor - PAGE_KEPT).max(1.))
}

/// What a page of Show Command keeps of the one before it.
const PAGE_KEPT: f32 = 40.;

/// The words of what an ask's approval, its pick or its value goes to: a
/// prompt of the system's unlock is for these and no others. Each is none while
/// it is not known, as of an ask that is open no more or a bead that is read
/// again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Weighed {
    /// What its queue row says: the command with its files, whom it maps, what
    /// it wants a value for.
    row: Option<u64>,
    /// What runs after it. Of an ask put aside its bead says so.
    follows: Option<u64>,
    /// What its bead says it asks, with the options a pick is one of and the
    /// one that is recommended, which is sent where none is picked.
    asks: Option<u64>,
    /// What the card says comes of it: the lines of its weight, what a value
    /// reaches, and what each command after it does and weighs.
    comes: Option<u64>,
}

impl Weighed {
    /// What the ask of `model` is about now.
    pub(super) fn of(model: &Model, bead: &str, ask: u64) -> Self {
        let run = model.run(bead, ask).map(|run| {
            let files: Vec<_> = (run.files.iter())
                .map(|file| (file.name.as_str(), file.text.as_str()))
                .collect();
            select::key((run.line(), files))
        });
        let maps = (model.identity(bead, ask)).map(|id| select::key((&id.source, &id.sender)));
        let wants = (model.secret(bead, ask))
            .map(|of| select::key((&of.source, &of.harness, &of.login, &of.group, &of.env)));
        let full = model.bead_ask(bead, ask);
        let known = model.asks_still(bead, ask) || full.is_some();
        let follows = known.then(|| {
            let lines: Vec<_> = (model.follows(bead, ask).iter())
                .map(|follow| (follow.option, follow.line()))
                .collect();
            select::key(lines)
        });
        let asks = full.map(|full| {
            let options: Vec<_> = (full.options.iter())
                .map(|option| (option.label.as_str(), option.consequence.as_str()))
                .collect();
            let picks = (full.several, full.recommend, full.recommended.as_slice());
            select::key((full.question.as_str(), options, picks))
        });
        let comes = known.then(|| {
            let lines = |weight: &[crate::api::AskWeight]| -> Vec<String> {
                let line =
                    |of: &crate::api::AskWeight| crate::model::weight_line(&of.class, &of.line);
                weight.iter().map(line).collect()
            };
            let then: Vec<_> = (model.follows(bead, ask).iter())
                .map(|follow| (follow.does.as_slice(), lines(&follow.weight)))
                .collect();
            let reach = (model.secret(bead, ask)).map(|of| (of.line.as_str(), of.reach.as_slice()));
            select::key((lines(model.weight(bead, ask)), reach, then))
        });
        Weighed {
            row: run.or(maps).or(wants),
            follows,
            asks,
            comes,
        }
    }

    /// Whether the command, the sender or the name a value is for is another in
    /// `now`.
    pub(super) fn for_another(&self, now: &Weighed) -> bool {
        (self.row.zip(now.row)).is_some_and(|(then, now)| then != now)
    }

    /// Whether `now` is known to be about something else.
    pub(super) fn changed(&self, now: &Weighed) -> bool {
        let differs = |then: Option<u64>, now: Option<u64>| {
            then.zip(now).is_some_and(|(then, now)| then != now)
        };
        self.for_another(now)
            || differs(self.follows, now.follows)
            || differs(self.asks, now.asks)
            || differs(self.comes, now.comes)
    }
}

impl Footplate {
    /// What the approval of a run card runs, as one number: the command, the
    /// files it carries and what the yard runs after it. The same ask with
    /// other words is another thing to read.
    fn approval_text(&self, bead: &str, ask: u64) -> u64 {
        let weighed = (self.model.as_ref()).map(|model| Weighed::of(model, bead, ask));
        // Follow-ons that are not known yet are none until they are drawn.
        let none = select::key(Vec::<(u64, String)>::new());
        select::key(weighed.map(|weighed| (weighed.row, weighed.follows.unwrap_or(none))))
    }

    /// `block`, a `part` of what a run card's approval runs, measured into `at`
    /// as it is painted, where what of it is in view counts as read. Not as it
    /// is laid out: a conversation lays its rows out again within a frame where
    /// one is led to (F6), and what stood in view in the first of the two
    /// nobody saw. What floats over it is laid out before anything is painted,
    /// so that the toast's place and the pinned `foot`'s are this frame's.
    pub(super) fn measured(
        &self,
        at: Rc<Cell<Option<Drawn>>>,
        foot: Option<Rc<Cell<Option<f32>>>>,
        (bead, ask): (&str, u64),
        part: Part,
        block: impl IntoElement,
    ) -> Div {
        let card = card_key(self.session, bead, ask);
        let (text, frame) = (self.approval_text(bead, ask), self.frame);
        let hidden = self.hides_panes();
        let (reads, toast) = (self.commands_read.clone(), self.toast_at.clone());
        let line = self.command_line.clone();
        let measure = gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                // The part over it was painted right before.
                let over = (at.get()).filter(|at| at.card == card && at.frame == frame);
                let (top, first) = match over {
                    Some(over) if !part.first => (over.top, over.first),
                    _ => {
                        let top = f32::from(bounds.top());
                        (top, line.take().unwrap_or((top, top)))
                    }
                };
                let end = f32::from(bounds.bottom());
                let sides = (bounds.left().into(), bounds.right().into());
                at.set(Some(Drawn {
                    card,
                    frame,
                    top,
                    first,
                    end,
                    sides,
                }));
                if !part.last {
                    return;
                }
                let view = window.content_mask().bounds;
                let floor = foot.and_then(|foot| foot.get()).unwrap_or(f32::MAX);
                let view = (view.top().into(), f32::from(view.bottom()).min(floor));
                let sight = match hidden {
                    true => (false, false),
                    false => sight(first, end, sides, view, toast.get()),
                };
                let mut reads = reads.borrow_mut();
                reads.entry(card).or_default().takes(text, frame, sight);
            },
        );
        (self.past_toast(block, &self.toast_commands)).child(measure.absolute().inset_0())
    }

    /// Where the last frame had the command of the open card in Decide, or of
    /// the card in place, and between which heights of the window it is in
    /// view.
    fn command_drawn(&self, (bead, ask): (&str, u64), inline: bool) -> Option<(Drawn, (f32, f32))> {
        let card = card_key(self.session, bead, ask);
        let (at, view) = match inline {
            true => {
                let card = self.inline_cards.get(&(bead.to_string(), ask))?;
                let view = match self.inline_scroll() {
                    Some(scroll) => scroll.bounds(),
                    None => self.mail.viewport_bounds(),
                };
                (card.command.get(), (view.top(), view.bottom()))
            }
            false => {
                let pane = self.decision.bounds();
                (
                    self.decide_command.get(),
                    (pane.top(), px(self.command_floor())),
                )
            }
        };
        let at = at.filter(|at| at.card == card && at.frame == self.frame)?;
        Some((at, (view.0.into(), view.1.into())))
    }

    /// The run cards that stand in the window: the open one in Decide, and the
    /// ones in place.
    fn commands_shown(&self) -> Vec<(String, u64)> {
        let Some(model) = self.model.as_ref() else {
            return Vec::new();
        };
        let inline = (self.inline_cards.keys())
            .filter(|(bead, ask)| model.run(bead, *ask).is_some())
            .cloned();
        self.open_command(model).into_iter().chain(inline).collect()
    }

    /// How far a card's command was read, as the yard has it now.
    fn read_so_far(&self, (bead, ask): (&str, u64)) -> Option<Read> {
        let reads = self.commands_read.borrow();
        let read = reads.get(&card_key(self.session, bead, ask))?;
        (read.text == self.approval_text(bead, ask)).then_some(*read)
    }

    /// Takes in that a card's button says another thing by now ([`Read`]): its
    /// command's words changed, or Show Command is Approve. Its approval waits
    /// for a moment then ([`Footplate::approval_waits`]), and a Return that is
    /// down does no more. Nothing else waits: what a message or a decline is
    /// sent by was not meant for that button.
    fn command_turned(&mut self, (bead, ask): (&str, u64), cx: &mut Context<Self>) {
        let card = card_key(self.session, bead, ask);
        let turned = (self.commands_read.borrow_mut().get_mut(&card))
            .is_some_and(|read| std::mem::take(&mut read.turned));
        if turned && !self.means.card_hold.is_zero() {
            self.approval_waits_anew(card);
            if self.key_down.as_ref().is_some_and(|key| key.key == "enter") {
                self.hold_key(cx);
            }
        }
    }

    /// Whether a card's approval waits: its button turned a moment ago, so that
    /// a press now was meant for what it said before.
    fn approval_waits(&self, card: u64) -> bool {
        let now = (self.means.now)();
        (self.approval_turned.get(&card))
            .is_some_and(|at| now.saturating_duration_since(*at) < self.means.card_hold)
    }

    /// The moment of a card's approval starts now. Those that are over go.
    fn approval_waits_anew(&mut self, card: u64) {
        let (now, hold) = ((self.means.now)(), self.means.card_hold);
        (self.approval_turned).retain(|_, at| now.saturating_duration_since(*at) < hold);
        self.approval_turned.insert(card, now);
    }

    /// Whether a run card's approval is known to run what was not read: its
    /// button leads there then. Of a command that was just drawn, or has other
    /// words since, the next frame says, so that the button of a short one says
    /// Approve from the start; a press before that approves nothing either
    /// ([`Footplate::show_unread`]).
    pub(super) fn command_unread(&self, of: (&str, u64)) -> bool {
        (self.read_so_far(of)).is_some_and(|read| read.known && !read.end)
    }

    /// The same of the open card in Decide.
    pub(super) fn open_command_unread(&self) -> bool {
        let open = (self.model.as_ref()).and_then(|model| self.open_command(model));
        open.is_some_and(|(bead, ask)| self.command_unread((&bead, ask)))
    }

    /// Draws again after the frame where a card's button says another thing by
    /// now, or where the next frame would tell more of what is in view.
    pub(crate) fn recheck_commands(&self, window: &Window, cx: &mut Context<Self>) {
        let shown = self.commands_shown();
        if shown.is_empty() {
            return;
        }
        let unread = |this: &Self, shown: &[(String, u64)]| -> Vec<bool> {
            let shown = shown.iter();
            shown
                .map(|(bead, ask)| this.command_unread((bead, *ask)))
                .collect()
        };
        let (view, drawn) = (cx.entity().downgrade(), unread(self, &shown));
        window.on_next_frame(move |_, cx| {
            let Some(view) = view.upgrade() else {
                return;
            };
            view.update(cx, |this, cx| {
                let mut more = false;
                for (bead, ask) in &shown {
                    this.command_turned((bead, *ask), cx);
                    more |= (this.read_so_far((bead, *ask)))
                        .is_some_and(|read| read.more && read.frame == this.frame);
                }
                if more || unread(this, &shown) != drawn {
                    cx.notify();
                }
            });
        });
    }

    /// Shows what the approval of a run card runs where that was not read, and
    /// says whether it did: the press that asked for the approval approves
    /// nothing then. It leads to the command's start, and from there a page at
    /// a time while its end is out of view, as fast as it is pressed, and a
    /// toast in its column goes. The end is to be read, so that the press after
    /// it waits ([`Footplate::command_turned`]). Not one before: that approves
    /// nothing, and with the modifier kept down a Mac tells of no Return let go,
    /// so that the pages after the first would wait for it.
    pub(super) fn show_unread(
        &mut self,
        (bead, ask): (&str, u64),
        inline: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.command_turned((bead, ask), cx);
        let card = card_key(self.session, bead, ask);
        let read = self.read_so_far((bead, ask));
        if read.is_some_and(|read| read.end) {
            // The moment starts again with each press that is let go by, so
            // that neither a second nor a held key approves.
            let waits = self.approval_waits(card);
            if waits {
                self.approval_waits_anew(card);
            }
            return waits;
        }
        // Not drawn, it is not led to: another place stands where it was. Nor
        // is it twice from one place: a number's field tells of its Return in
        // two ways, and the frame after says where the command went.
        let Some((at, (from, to))) = self.command_drawn((bead, ask), inline) else {
            return true;
        };
        let started = read.is_some_and(|read| read.start);
        let floor = to - from;
        let (top, first, end) = (at.top - from, at.first.1 - from, at.end - from);
        let step = command_step(started, top, first, end, floor);
        let scroll = match inline {
            true => {
                if let Some(card) = self.inline_cards.get(&(bead.to_string(), ask)) {
                    card.command.set(None);
                }
                self.inline_scroll()
            }
            false => {
                self.decide_command.set(None);
                Some(self.decision.clone())
            }
        };
        match scroll {
            Some(scroll) => {
                let mut offset = scroll.offset();
                offset.y = (offset.y - px(step)).clamp(-scroll.max_offset().y, px(0.));
                scroll.set_offset(offset);
            }
            None => self.mail.scroll_by(px(step)),
        }
        // Wherever it stands now, it may stand over what is shown next.
        let (left, right) = at.sides;
        if (self.toast_at.get())
            .is_some_and(|toast| toast.left() < px(right) && toast.right() > px(left))
        {
            self.notice(String::new(), cx);
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDES: (f32, f32) = (300., 900.);
    const VIEW: (f32, f32) = (50., 650.);
    const SEEN: (bool, bool) = (true, true);

    /// A command that stands from `top` to `end` with a first line of 20.
    fn in_sight(top: f32, end: f32, toast: Option<Bounds<Pixels>>) -> (bool, bool) {
        sight((top, (top + 20.).min(end)), end, SIDES, VIEW, toast)
    }

    /// What a card's frames show of its command, one after another.
    fn read(sights: &[(bool, bool)]) -> Read {
        let mut read = Read::default();
        for (sight, frame) in sights.iter().zip(1..) {
            read.takes(7, frame, *sight);
        }
        read
    }

    #[test]
    fn a_command_is_in_sight_by_its_first_line_and_its_end() {
        let at = |top: f32, end: f32| in_sight(top, end, None);
        assert_eq!(at(60., 200.), (true, true));
        assert_eq!(at(50., 650.), (true, true));
        // Its start over the view, its end under it, or both.
        assert_eq!(at(40., 200.), (false, true));
        assert_eq!(at(60., 700.), (true, false));
        assert_eq!(at(-500., 1200.), (false, false));
        // Out of view whole, over it and under it.
        assert_eq!(at(-300., 40.), (false, false));
        assert_eq!(at(660., 700.), (false, false));
        // A part of its first line is not its first line.
        assert_eq!(at(640., 900.), (false, false));
    }

    #[test]
    fn a_toast_over_a_part_of_it_hides_that_part() {
        let at = |top: f32, end: f32, toast: (f32, f32, f32)| {
            let (left, over, high) = toast;
            let toast = Bounds::new(
                gpui::point(px(left), px(over)),
                gpui::size(px(400.), px(high)),
            );
            in_sight(top, end, Some(toast))
        };
        assert_eq!(at(60., 600., (800., 560., 80.)), (true, false));
        assert_eq!(at(60., 600., (800., 60., 20.)), (false, false));
        assert_eq!(at(60., 500., (800., 560., 80.)), (true, true));
        assert_eq!(at(60., 600., (900., 560., 80.)), (true, true));
    }

    #[test]
    fn one_frame_is_not_enough_and_a_gap_between_two_neither() {
        assert!(!read(&[SEEN]).end);
        assert!(read(&[SEEN]).more && !read(&[SEEN]).known);
        assert!(read(&[SEEN, SEEN]).end);
        let passed = read(&[(false, true), SEEN, (false, true), (false, true)]);
        assert!(!passed.start && !passed.end && passed.known && !passed.more);
        let mut read = read(&[SEEN]);
        read.takes(7, 3, SEEN);
        assert!(!read.end);
        read.takes(7, 4, SEEN);
        assert!(read.end);
    }

    #[test]
    fn the_end_counts_once_the_start_was_in_view() {
        let (start, end) = ((true, false), (false, true));
        assert!(!read(&[end, end, end]).end);
        assert!(!read(&[end, end, start, start]).end);
        let whole = read(&[start, start, (false, false), end, end]);
        assert!(whole.end && !whole.more);
        // Seen once, it is read wherever the card is scrolled to.
        assert!(read(&[start, start, end, end, (false, false)]).end);
    }

    #[test]
    fn other_words_are_read_anew_and_told_of_once_drawn() {
        let mut read = read(&[SEEN, SEEN]);
        assert!(!read.turned);
        read.takes(8, 3, SEEN);
        assert!(!read.start && !read.end && read.turned);
        read.takes(8, 4, SEEN);
        assert!(read.end);
    }

    #[test]
    fn show_command_goes_to_the_start_and_then_by_pages() {
        let floor = 500.;
        let pane = super::super::metrics::PANE_SIDE;
        // Its first line ends 60 under the block's top.
        let step = |started, top: f32, end| command_step(started, top, top + 60., end, floor);
        // Below, above, or started but scrolled past.
        assert_eq!(step(false, 900., 2900.), 900. - pane);
        assert_eq!(step(false, -300., 400.), -300. - pane);
        assert_eq!(step(true, -900., -10.), -900. - pane);
        // On by a page, and no further than its end needs.
        assert_eq!(step(true, pane, 2000.), floor - PAGE_KEPT);
        assert_eq!(step(true, -400., 600.), 100. + pane);
        assert_eq!(step(true, -400., 300.), 0.);
        // What is said over it fills the view: on to its first line, and from
        // there by pages.
        let low = |started, top: f32| command_step(started, top, top + 60., 900., 50.);
        assert_eq!(low(false, 200.), 210.);
        assert_eq!(low(true, -10.), 10.);
    }

    #[test]
    fn other_words_are_another_thing_to_unlock() {
        let of = |row, follows, asks| Weighed {
            row,
            follows,
            asks,
            comes: Some(4),
        };
        let then = of(Some(1), Some(2), Some(3));
        assert!(!then.changed(&then));
        assert!(then.changed(&of(Some(9), Some(2), Some(3))));
        assert!(then.changed(&of(Some(1), Some(9), Some(3))));
        assert!(then.changed(&of(Some(1), Some(2), Some(9))));
        // What comes of it is no other ask, but not what was read either.
        let comes = Weighed {
            comes: Some(9),
            ..then.clone()
        };
        assert!(then.changed(&comes) && !then.for_another(&comes));
        // Not known for a moment, as while a bead is read, or gone from the
        // queue, it did not change.
        assert!(!then.changed(&of(Some(1), None, None)));
        assert!(!then.changed(&of(None, Some(2), Some(3))));
        assert!(!of(None, None, None).changed(&then));
    }
}
