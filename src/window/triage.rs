//! Triage from All Yards: the menu of a bead's row there, the one form its
//! entries with … open, and what the row says after. Whichever yard is open,
//! an act is of the bead's own yard: it goes by that yard's client and by its
//! following (`session`), and a yard that is followed no more takes none.
//!
//! What the menu offers is the yard's word: its moves for this person
//! (`BeadMoves`) and the requests they filed (`OwnBeads`), read as the menu
//! opens. yardr has no call for a client that lifts a hold, puts a bead back
//! in the queue or closes another's, so for those the form writes to the
//! yard's yardmaster, who decides, and the window says no more than that it
//! asked.

use std::collections::{HashMap, HashSet};

use gpui::{
    App, Context, Div, Entity, FocusHandle, Focusable as _, SharedString, Stateful, WeakEntity,
    Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _,
    dialog::{Dialog, DialogFooter},
    input::{Enter, InputEvent, TextareaState},
};

use super::Footplate;
use super::agents::{
    MenuAct, MenuEntry, brings_in_view, dots_control, kit_hang, menu_frame, menu_on_right_press,
};
use super::chrome::{LeaveStep, fault_line};
use super::depots::FORM_WIDE;
use super::ui::{
    Choice, Picker, button_bezel, button_danger, button_filled, select, setting_note, textarea,
};
use super::words::{capital, failed};
use crate::api::{self, Client, FlowBead, Move};
use crate::model::{self, Model, OverviewFilter, OverviewStats, Selected, YARDMASTER};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL};

/// A bead of a yard of the settings' list, by the yard's name there.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Item {
    pub(crate) yard: String,
    pub(crate) bead: String,
}

const KEY: &str = "all yards menu ";

impl Item {
    fn new(yard: &str, bead: &str) -> Item {
        Item {
            yard: yard.to_string(),
            bead: bead.to_string(),
        }
    }

    /// What its menu is kept open by.
    pub(crate) fn key(&self) -> String {
        format!("{KEY}{} {}", self.yard, self.bead)
    }

    /// A yard's name may have spaces, a bead's id has none.
    fn of(key: &str) -> Option<Item> {
        let (yard, bead) = key.strip_prefix(KEY)?.rsplit_once(' ')?;
        Some(Item::new(yard, bead))
    }
}

#[derive(Default)]
pub(crate) struct Triage {
    /// What the yard said of the bead whose menu stands.
    read: Option<Read>,
    /// The bead the arrows walked to, and whether its row is still to be
    /// brought in view.
    walked: Option<Item>,
    walked_to: std::cell::Cell<bool>,
    /// Its menu was opened by a key, which is on its first row then.
    by_key: bool,
    pub(crate) form: Option<TriageForm>,
    back: Option<FocusHandle>,
    /// The beads somebody was asked about from here.
    asked: HashMap<Item, Asked>,
    /// The beads with a call on its way: none has a second.
    out: HashSet<Item>,
    /// The followings whose yard has no `WithdrawBead`, until it is read whole
    /// again: it may be a newer yardr then.
    no_withdraw: HashSet<u64>,
    pub(crate) filter: Option<OverviewFilter>,
    #[cfg(debug_assertions)]
    posed: bool,
}

/// What the yard says of a bead as its menu opens; none until it is back.
struct Read {
    item: Item,
    session: u64,
    said: Option<Said>,
}

#[derive(Clone, Default)]
struct Said {
    moves: Vec<Move>,
    /// The revision the moves were offered at.
    revision: String,
    /// The person filed the bead themselves.
    mine: bool,
    /// Those a question on it waits on, but this person.
    asked: Vec<String>,
    /// The yard has no `BeadMoves`, or no `OwnBeads`.
    no_moves: bool,
    no_own: bool,
    /// Why the moves could not be read.
    fault: Option<String>,
}

/// Reads what the yard offers this person on `bead`. Only the moves have a
/// failure of their own: without the rest the menu asks where it would act.
fn read_offer(client: &Client, me: &str, bead: &str) -> Said {
    let mut said = Said::default();
    match client.bead_moves(bead, me) {
        Ok(Some(row)) => {
            said.moves = row.actions.into_iter().filter(Move::makeable).collect();
            said.revision = row.revision;
        }
        Ok(None) => {}
        Err(err) if model::bead_moves_too_old(&err) => said.no_moves = true,
        Err(err) => said.fault = Some(err.to_string()),
    }
    match client.own_beads(me) {
        Ok(own) => {
            said.mine = (own.iter()).any(|row| row.id == bead && row.created_by == me);
        }
        Err(err) => said.no_own = model::bead_moves_too_old(&err),
    }
    if let Ok(whole) = client.bead(bead) {
        for ask in whole.asks {
            if ask.state == "open" && ask.to != me && !said.asked.contains(&ask.to) {
                said.asked.push(ask.to);
            }
        }
    }
    said
}

/// Somebody was asked about a bead: when, and the bead as it stood, since the
/// row says so until that changed.
struct Asked {
    session: u64,
    at: chrono::DateTime<chrono::Utc>,
    stood: Stood,
}

/// A bead as its row has it, without what moves on by the clock alone.
#[derive(Clone, Debug, PartialEq)]
struct Stood([String; 5]);

impl Stood {
    fn of(bead: &FlowBead, stage: &str) -> Stood {
        let remark = match model::is_late(&bead.remark) {
            true => "late",
            false => bead.remark.split(" ·").next().unwrap_or_default(),
        };
        Stood([
            stage.to_string(),
            remark.to_string(),
            bead.working.to_string(),
            bead.worker.clone(),
            bead.entered_stage_at.clone(),
        ])
    }
}

/// What the menu can do with a bead, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Open,
    Copy,
    Discuss,
    Next,
    Answer(u64),
    /// One of the offered moves, by its place.
    Move(usize),
    /// Many alike, as the bead's page folds them: the form lists them.
    Moves,
    Resume,
    Requeue,
    Withdraw,
    Close,
}

/// How a bead stands, as far as it says what can be done with it.
#[derive(Clone, Debug, Default)]
struct Standing {
    remark: String,
    /// Why it stands still, where its remark does not say it.
    still: String,
    held: bool,
    stalled: bool,
    /// The session that works it.
    worker: String,
    /// "At it-hetzner", where another yard has it.
    away: Option<String>,
    /// An open question to this person.
    ask: Option<u64>,
    operator: bool,
    no_withdraw: bool,
}

/// What the menu offers. Until the yard has said (`said`) only what no answer
/// of its can put elsewhere, so that no row moves under the pointer.
fn offered(at: &Standing, said: Option<&Said>) -> Vec<Act> {
    let mut acts = vec![Act::Open, Act::Copy, Act::Discuss, Act::Next];
    let Some(said) = said else {
        return acts;
    };
    match at.ask {
        // The yard offers no move past a question to the person.
        Some(ask) => acts.push(Act::Answer(ask)),
        None if model::moves_fold(&said.moves) => acts.push(Act::Moves),
        None => acts.extend((0..said.moves.len()).map(Act::Move)),
    }
    if at.held {
        acts.push(Act::Resume);
    } else if at.stalled {
        acts.push(Act::Requeue);
    }
    acts.push(match said.mine && !at.no_withdraw {
        true => Act::Withdraw,
        false => Act::Close,
    });
    acts
}

/// What can't be done now, each in one line with why, in the yard's words. A
/// cause it did not say is not made up.
fn held_back(at: &Standing, said: &Said) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(why) = &said.fault {
        lines.push(format!("Its moves could not be read: {why}"));
    } else if at.ask.is_none() && said.moves.is_empty() {
        let remark = at.remark.as_str();
        let cause = if let Some(away) = &at.away {
            Some(format!("it is {}", away.replacen("At ", "at ", 1)))
        } else if at.held || remark.starts_with("blocked by ") {
            Some(remark.to_string())
        } else if !said.asked.is_empty() {
            Some(format!("a question waits on {}", said.asked.join(", ")))
        } else if !at.worker.is_empty() {
            Some(format!("worked by {}", at.worker))
        } else if remark.starts_with("waits for ") {
            Some(remark.to_string())
        } else {
            (!at.still.is_empty()).then(|| at.still.clone())
        };
        lines.push(match cause {
            Some(cause) => format!("Can’t be moved now: {cause}"),
            None if said.no_moves => "This yard’s yardr is too old to move it from here".into(),
            None if !at.operator => {
                "The yard offers you no move, and you are not its operator".into()
            }
            None => "The yard offers you no move here".into(),
        });
    }
    if said.no_own || said.mine && at.no_withdraw {
        lines.push("This yard’s yardr is too old to withdraw a request".into());
    }
    lines
}

/// What the form is for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    Discuss,
    Next,
    Resume,
    Requeue,
    Close,
    Move {
        moves: Vec<Move>,
        at: usize,
        revision: String,
    },
    Withdraw,
}

impl Ask {
    fn title(&self) -> &'static str {
        match self {
            Ask::Discuss => "Discuss with Yardmaster",
            Ask::Next => "Ask for Next Step",
            Ask::Resume => "Ask to Resume",
            Ask::Requeue => "Ask to Requeue",
            Ask::Close => "Ask to Close",
            Ask::Move { .. } => "Move",
            Ask::Withdraw => "Withdraw",
        }
    }

    /// What the mail says ahead of the reason that is typed.
    fn ready(&self) -> Option<&'static str> {
        match self {
            Ask::Resume => {
                Some("Please look at this hold, and resume the bead if your rules allow it.")
            }
            Ask::Requeue => Some(
                "This bead makes no progress. Please look at why, and requeue it if your rules allow it.",
            ),
            Ask::Close => Some("Please close this bead if your rules allow it."),
            _ => None,
        }
    }

    /// The move that is picked.
    fn how(&self) -> Option<&Move> {
        match self {
            Ask::Move { moves, at, .. } => moves.get(*at),
            _ => None,
        }
    }

    /// The bead is closed by the act itself: it has its own press, and Return
    /// is a line of the text.
    fn closes(&self) -> bool {
        *self == Ask::Withdraw || self.how().is_some_and(|how| how.terminal)
    }

    /// Whether the act is mail to the yardmaster.
    fn mails(&self) -> bool {
        !matches!(self, Ask::Move { .. } | Ask::Withdraw)
    }

    /// The field's name, and whether it has to hold something.
    fn field(&self) -> (&'static str, bool) {
        match self {
            Ask::Discuss | Ask::Next => ("Message", true),
            Ask::Resume | Ask::Requeue => ("Reason, if you like", false),
            Ask::Close | Ask::Withdraw => ("Reason", true),
            Ask::Move { .. } => match self.how().is_some_and(|how| how.note_required) {
                true => ("Note", true),
                false => ("Note, if you like", false),
            },
        }
    }

    fn button(&self) -> &'static str {
        match self {
            Ask::Move { .. } => "Move",
            Ask::Withdraw => "Withdraw",
            _ => "Send",
        }
    }
}

const NEXT: &str = "What is the next step for this bead, and who takes it?";

pub(crate) struct TriageForm {
    item: Item,
    /// The following the bead was read in.
    session: u64,
    /// The yard whose yardmaster is written to: the one that has the bead,
    /// where that is another of the list.
    to: (String, u64),
    title: String,
    /// The bead in one line, which leads the mail.
    about: String,
    /// What the window showed, for the yard to stand behind the mail.
    on: String,
    stood: Stood,
    pub(crate) ask: Ask,
    pub(crate) field: Entity<TextareaState>,
    /// Return in the field sends. As it was made: a withdrawal that became a
    /// request to close keeps its button.
    sends: bool,
    moves: Option<Picker>,
    pub(crate) busy: bool,
    pub(crate) said: Option<String>,
}

/// The call a form makes.
enum Job {
    Mail {
        text: String,
        on: String,
    },
    Move {
        how: Move,
        note: String,
        revision: String,
    },
    Withdraw {
        reason: String,
    },
}

/// What came of it.
enum Came {
    Done,
    /// It did not go, or nobody can say: why, and what the yard offers now.
    Not(String, Option<Said>),
    NoWithdraw,
}

/// Makes the call, once. One that ended without an answer may have been taken:
/// the yard is read for what came of it, and nothing is sent again.
fn make(client: &Client, me: &str, bead: &str, job: &Job) -> Came {
    match job {
        Job::Mail { text, on } => {
            // The mail is told from an older one with the same words by this.
            let before = match client.head() {
                Ok(head) => head,
                Err(err) => return Came::Not(format!("Not sent: {err}"), None),
            };
            match client.mail(YARDMASTER, text, me, &[], on) {
                Ok(()) => Came::Done,
                Err(err) if model::answer_lost(&err) => {
                    match client.conversation_page(me, YARDMASTER, 30, 0) {
                        Ok(page) => match (page.letters.iter())
                            .any(|mail| mail.seq > before && mail.from == me && mail.text == *text)
                        {
                            true => Came::Done,
                            false => Came::Not(
                                "The yard did not answer, and the conversation does not show the mail."
                                    .into(),
                                None,
                            ),
                        },
                        Err(_) => Came::Not(
                            "The yard did not answer, so the mail may have been sent.".into(),
                            None,
                        ),
                    }
                }
                Err(err) => Came::Not(format!("Not sent: {err}"), None),
            }
        }
        Job::Move {
            how,
            note,
            revision,
        } => match client.move_bead(bead, how, note, revision, me) {
            Ok(_) => Came::Done,
            Err(err) => {
                let now = read_offer(client, me, bead);
                if !model::answer_lost(&err) {
                    return Came::Not(format!("Not moved: {err}"), Some(now));
                }
                let said = match client.bead(bead) {
                    Err(_) => "The yard did not answer, so the bead may have moved.".into(),
                    Ok(_) if now.revision == *revision && !revision.is_empty() => {
                        "The yard did not answer, and the bead is as it was.".into()
                    }
                    Ok(whole) if !how.to.is_empty() && whole.stage == how.to => return Came::Done,
                    Ok(whole) => format!(
                        "The yard did not answer. The bead has changed, and is at {}.",
                        crate::names::alone(&whole.stage)
                    ),
                };
                Came::Not(said, Some(now))
            }
        },
        Job::Withdraw { reason } => match client.withdraw_bead(bead, reason, me) {
            Ok(()) => Came::Done,
            Err(err) if model::bead_moves_too_old(&err) => Came::NoWithdraw,
            Err(err) if model::answer_lost(&err) => match client.bead(bead) {
                Ok(whole) if whole.status == "closed" => Came::Done,
                Ok(_) => Came::Not(
                    "The yard did not answer, and the bead is open.".into(),
                    None,
                ),
                Err(_) => Came::Not(
                    "The yard did not answer, so the bead may be closed.".into(),
                    None,
                ),
            },
            Err(err) => Came::Not(format!("Not withdrawn: {err}"), None),
        },
    }
}

fn move_picker(searches: bool, window: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        searches,
        |this, value, _, cx| {
            if let Some(form) = this.triage.form.as_mut().filter(|form| !form.busy)
                && let Ask::Move { at, .. } = &mut form.ask
            {
                *at = value.parse().unwrap_or(0);
                form.said = None;
            }
            cx.notify();
        },
        window,
        cx,
    )
}

impl Footplate {
    /// Poses the `lines-all-yards-…` shots once their beads are read: a menu,
    /// a form or the filter.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_triage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.triage.posed {
            return;
        }
        let state = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
        let Some(pose) = state.strip_prefix("lines-all-yards-") else {
            return;
        };
        let (yard, bead) = match pose {
            "menu-working" => ("plantime", "bo-15"),
            "menu-waiting" => ("adventuretime.tail5c8d.ts.net", "we-31"),
            "menu-blocked" | "withdraw" => ("plantime", "bo-14"),
            _ => ("plantime", "bo-12"),
        };
        let item = Item::new(yard, bead);
        // Every yard's beads are read before the picture, so that no row
        // moves under what is posed.
        let read = ["plantime", "adventuretime.tail5c8d.ts.net"]
            .iter()
            .all(|name| (self.settings.yard(name)).is_some_and(|y| self.yard_beads(y).is_ok()));
        if !read || !self.all_yards_shown() || self.item_standing(&item).is_none() {
            return;
        }
        // Nor is a row brought in view on a page that was not drawn yet.
        if self.decision.max_offset().y == px(0.) && pose != "filter" {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
            return;
        }
        self.triage.posed = true;
        let (ask, words) = match pose {
            "filter" => {
                self.triage.filter = Some(OverviewFilter::Held);
                return cx.notify();
            }
            "ask" => (Ask::Resume, "The bank’s file came this morning."),
            "withdraw" => (Ask::Withdraw, "The invoices are matched by the bank now."),
            _ => {
                self.providers_menu = Some(item.key());
                self.triage.walked = Some(item);
                self.triage.walked_to.set(true);
                return cx.notify();
            }
        };
        self.stand_triage(item, ask, window, cx);
        if let Some(form) = &self.triage.form {
            let field = form.field.clone();
            field.update(cx, |field, cx| field.set_value(words, window, cx));
        }
    }

    /// Whether All Yards is in view.
    pub(crate) fn all_yards_shown(&self) -> bool {
        self.lines_listed()
            && (self.model.as_ref()).is_some_and(|m| m.selected() == Some(&Selected::AllYards))
    }

    /// The following of the yard called `name`, while it has a client.
    fn session_of(&self, name: &str) -> Option<u64> {
        match name == self.yard {
            true => self.client.as_ref().map(|_| self.session),
            false => (self.held.get(name))
                .filter(|held| held.client.is_some())
                .map(|held| held.session),
        }
    }

    /// Why nothing goes to the yard called `name` now.
    fn yard_off(&self, name: &str) -> Option<String> {
        let down = match name == self.yard {
            true => self.down.as_ref(),
            false => self.held.get(name).and_then(|held| held.down.as_ref()),
        };
        match (self.unreached.get(name), down) {
            (Some(why), _) => Some(format!("Not reached: {why}")),
            (None, Some(why)) => Some(format!("Not reached: {why}")),
            _ => None,
        }
    }

    /// The model of the item's yard, where All Yards shows its beads.
    fn yard_of(&self, item: &Item) -> Option<&Model> {
        self.yard_beads(self.settings.yard(&item.yard)?).ok()
    }

    /// The beads of a yard All Yards has a row for, by the picked status.
    pub(crate) fn all_yards_kept<'a>(
        &self,
        model: &'a Model,
    ) -> Vec<(&'a FlowBead, Option<&'a api::FlowStage>)> {
        let mut beads = model.under_way();
        if let Some(filter) = self.triage.filter {
            let on_you = model.on_you_beads();
            beads.retain(|(bead, _)| model::bead_matches_in(bead, filter, &on_you));
        }
        beads
    }

    /// The counts of the statuses over every yard that is read: of the rows.
    pub(crate) fn all_yards_stats(&self) -> OverviewStats {
        let mut stats = OverviewStats::default();
        let read = (self.settings.yards.iter()).filter_map(|yard| self.yard_beads(yard).ok());
        for model in read {
            let on_you = model.on_you_beads();
            for (bead, _) in model.under_way() {
                let is = |filter| usize::from(model::bead_matches_in(bead, filter, &on_you));
                stats.in_transit += 1;
                stats.moving += is(OverviewFilter::Moving);
                stats.your_turn += is(OverviewFilter::YourTurn);
                stats.held += is(OverviewFilter::Held);
                stats.late += is(OverviewFilter::Late);
            }
        }
        stats
    }

    /// The rows of All Yards from its top down.
    pub(crate) fn all_yards_items(&self) -> Vec<Item> {
        (self.settings.yards.iter())
            .filter_map(|yard| Some((yard, self.yard_beads(yard).ok()?)))
            .flat_map(|(yard, model)| {
                (self.all_yards_kept(model).into_iter())
                    .map(|(bead, _)| Item::new(&yard.name, &bead.bead))
            })
            .collect()
    }

    /// ↑ and ↓ walk the rows, and stop at the ends.
    pub(crate) fn step_all_yards(&mut self, by: isize, cx: &mut Context<Self>) {
        let items = self.all_yards_items();
        let at = (self.triage.walked.as_ref())
            .and_then(|walked| items.iter().position(|item| item == walked));
        let to = match at {
            Some(at) => at.saturating_add_signed(by).min(items.len() - 1),
            None => 0,
        };
        self.triage.walked = items.get(to).cloned();
        self.triage.walked_to.set(true);
        cx.notify();
    }

    fn walked_item(&self) -> Option<Item> {
        let walked = self.triage.walked.as_ref()?;
        self.all_yards_items()
            .into_iter()
            .find(|item| item == walked)
    }

    /// Return on the walked row, as a press on it.
    pub(crate) fn open_walked_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.walked_item() {
            self.open_in_yard(&item.yard, Some(item.bead), window, cx);
        }
    }

    /// `.` on the walked row: its menu, with the keys on its first entry.
    pub(crate) fn open_walked_menu(&mut self, cx: &mut Context<Self>) {
        if let Some(item) = self.walked_item() {
            self.next_act();
            self.menu_point = None;
            self.providers_menu = Some(item.key());
            self.menu_select_first = true;
            self.triage.by_key = true;
            cx.notify();
        }
    }

    /// A row of All Yards with its menu: from its ⋯, by a right press and, as
    /// the walked one, by a key.
    pub(crate) fn triage_row(
        &self,
        row: Stateful<Div>,
        yard: &str,
        bead: &str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let item = Item::new(yard, bead);
        let key = item.key();
        let open = self.menu_at_dots(&key);
        let menu = (open.then(|| self.open_menu_for(&key)).flatten())
            .map(|menu| menu_frame(format!("{key} list"), menu, cx));
        let at = key.clone();
        let dots = dots_control(
            format!("{key} dots"),
            open,
            cx.listener(move |this, _, _, cx| {
                // A press on it is not the row's.
                cx.stop_propagation();
                let open = this.menu_at_dots(&at);
                this.next_act();
                if !open {
                    this.providers_menu = Some(at.clone());
                    this.menu_point = None;
                    this.triage.by_key = false;
                }
                cx.notify();
            }),
        );
        let dots = div()
            .flex_none()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(kit_hang(dots, key.clone(), &self.panel_spots, menu));
        let walked = self.triage.walked.as_ref() == Some(&item);
        let mark = format!("all yards walked {yard} {bead}");
        let to = (walked && self.triage.walked_to.take())
            // With the line that ends the row, which is outside what stands in it.
            .then(|| {
                (div().absolute().top_0().left_0().right_0().bottom(px(-1.)))
                    .child(brings_in_view(&self.decision, false))
            });
        menu_on_right_press(row, key.clone(), cx)
            .relative()
            .when(walked || open || self.menu_at_pointer(&key), |el| {
                el.bg(p.open)
            })
            .when(walked, |el| {
                el.child(
                    div()
                        .debug_selector(move || mark)
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(2.))
                        .bg(p.accent),
                )
            })
            .child(dots)
            .children(to)
    }

    /// What a bead's row says after somebody was asked about it, until the
    /// bead changes: "Asked just now", and later how long ago.
    pub(crate) fn asked_words(
        &self,
        yard: &str,
        bead: &FlowBead,
        stage: Option<&api::FlowStage>,
    ) -> Option<String> {
        let asked = self.triage.asked.get(&Item::new(yard, &bead.bead))?;
        let stage = stage.map_or("", |stage| stage.stage.as_str());
        if self.session_of(yard) != Some(asked.session) || asked.stood != Stood::of(bead, stage) {
            return None;
        }
        let now = self.dashboard.now().to_utc();
        Some(match model::waits(&asked.at.to_rfc3339(), &now).as_str() {
            "" | "now" => "Asked just now".to_string(),
            span => format!("Asked {span} ago"),
        })
    }

    /// The yard of the following `session` told of `bead`: what was asked
    /// about it is behind it, and a menu that stands on it is read again.
    pub(crate) fn triage_heard(&mut self, session: u64, event: &api::Event) {
        if event.bead.is_empty() || event.kind == "mail" {
            return;
        }
        (self.triage.asked)
            .retain(|item, asked| asked.session != session || item.bead != event.bead);
        self.triage.read = (self.triage.read.take())
            .filter(|read| read.session != session || read.item.bead != event.bead);
    }

    /// The yard of the following `session` was read whole.
    pub(crate) fn triage_up(&mut self, session: u64) {
        self.triage.no_withdraw.remove(&session);
    }

    /// What was asked about the beads of a yard stays with its new name.
    pub(crate) fn rename_triage(&mut self, from: &str, to: &str) {
        self.triage.asked = (self.triage.asked.drain())
            .map(|(mut item, asked)| {
                if item.yard == from {
                    item.yard = to.to_string();
                }
                (item, asked)
            })
            .collect();
    }

    #[cfg(test)]
    pub(crate) fn triage_asked(&self) -> impl Iterator<Item = &Item> {
        self.triage.asked.keys()
    }

    /// How the item stands; none where its row is gone.
    fn item_standing(&self, item: &Item) -> Option<Standing> {
        let model = self.yard_of(item)?;
        let spot = model.bead_spot(&item.bead)?;
        let bead = spot.bead;
        let asks = model.bead_open_asks(&item.bead);
        let ask = (asks.iter().find(|ask| !model.ran_out(&ask.bead, ask.ask)))
            .or(asks.first())
            .map(|ask| ask.ask);
        Some(Standing {
            remark: model::you_first(&bead.remark, model.me()),
            still: super::words::stands_still(model, bead, spot.stage)
                .map_or_else(String::new, |still| still.words),
            held: model::is_held(&bead.remark),
            stalled: !bead.working && !bead.is_away() && failed(&bead.remark, &bead.tone),
            worker: match bead.working && !bead.worker.is_empty() {
                true => model.worked_by(bead),
                false => String::new(),
            },
            away: model.away_words(bead),
            ask,
            operator: model.is_operator(),
            no_withdraw: (self.session_of(&item.yard))
                .is_some_and(|session| self.triage.no_withdraw.contains(&session)),
        })
    }

    /// The entries of the menu `key` names, where it is a row's of All Yards.
    pub(crate) fn triage_menu(&self, key: &str) -> Option<Vec<MenuEntry>> {
        let item = Item::of(key).filter(|_| self.all_yards_shown())?;
        let at = self.item_standing(&item)?;
        let read = (self.triage.read.as_ref()).filter(|read| read.item == item);
        let said = read.and_then(|read| read.said.as_ref());
        let out = self.triage.out.contains(&item);
        let entry = |word: &str, label: String, act: MenuAct| MenuEntry {
            selector: format!("{KEY}{word}"),
            label,
            separated: false,
            danger: false,
            disabled: false,
            act,
            more: super::agents::MenuMore::default(),
        };
        let line = |n: usize, words: String| MenuEntry {
            separated: n == 0,
            disabled: true,
            ..entry(&format!("why {n}"), words, Box::new(|_, _, _| {}))
        };
        let mut entries: Vec<MenuEntry> = offered(&at, said)
            .into_iter()
            .map(|act| {
                let (word, label) = match act {
                    Act::Open => ("open".to_string(), "Open".to_string()),
                    Act::Copy => ("copy".into(), "Copy ID".into()),
                    Act::Discuss => ("discuss".into(), "Discuss with Yardmaster…".into()),
                    Act::Next => ("next".into(), "Ask for Next Step…".into()),
                    Act::Answer(_) => ("answer".into(), "Answer…".into()),
                    Act::Move(n) => {
                        let how = said.and_then(|said| said.moves.get(n));
                        let label = how.map_or(String::new(), |how| model::plain(&how.label));
                        (format!("move {}", n + 1), format!("{}…", capital(&label)))
                    }
                    Act::Moves => ("moves".into(), "Move To…".into()),
                    Act::Resume => ("resume".into(), "Ask to Resume…".into()),
                    Act::Requeue => ("requeue".into(), "Ask to Requeue…".into()),
                    Act::Withdraw => ("withdraw".into(), "Withdraw…".into()),
                    Act::Close => ("close".into(), "Ask to Close…".into()),
                };
                let of = item.clone();
                let run: MenuAct =
                    Box::new(move |this, window, cx| this.triage_act(&of, act, window, cx));
                MenuEntry {
                    separated: matches!(act, Act::Discuss | Act::Withdraw | Act::Close),
                    danger: act == Act::Withdraw,
                    disabled: out && !matches!(act, Act::Open | Act::Copy | Act::Answer(_)),
                    ..entry(&word, label, run)
                }
            })
            .collect();
        // What follows the first acts begins under a line of its own.
        if let Some(first) = entries.get_mut(4) {
            first.separated = true;
        }
        let lines = match said {
            _ if out => vec!["Waiting for the yard’s answer".to_string()],
            None => vec!["Reading what the yard offers…".to_string()],
            Some(said) => held_back(&at, said),
        };
        entries.extend(
            lines
                .into_iter()
                .enumerate()
                .map(|(n, words)| line(n, words)),
        );
        Some(entries)
    }

    /// At the start of each frame, ahead of the menus: the yard is asked what
    /// it offers on the bead whose menu stands, and what it said goes with the
    /// menu.
    pub(crate) fn sync_triage(&mut self, cx: &mut Context<Self>) {
        let open = (self.providers_menu.as_deref())
            .and_then(Item::of)
            .filter(|_| self.all_yards_shown());
        let Some(item) = open else {
            self.triage.read = None;
            self.triage.by_key = false;
            return;
        };
        let Some(session) = self.session_of(&item.yard) else {
            return;
        };
        let read = self.triage.read.as_ref();
        if read.is_some_and(|read| read.item == item && read.session == session) {
            return;
        }
        self.triage.read = Some(Read {
            item: item.clone(),
            session,
            said: None,
        });
        let bead = item.bead.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| read_offer(client, me, &bead),
            move |this, said, cx| {
                let read = this.triage.read.as_mut();
                if let Some(read) = read.filter(|read| read.item == item && read.session == session)
                {
                    read.said = Some(said);
                    // The menu is built anew with what it offers now.
                    this.menu_select_first |= this.triage.by_key;
                    cx.notify();
                }
            },
        );
    }

    fn triage_act(&mut self, item: &Item, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let said = (self.triage.read.as_ref())
            .filter(|read| read.item == *item)
            .and_then(|read| read.said.clone());
        let moves = |at: usize| {
            said.clone().map(|said| Ask::Move {
                moves: said.moves,
                at,
                revision: said.revision,
            })
        };
        let ask = match act {
            Act::Open => {
                return self.open_in_yard(&item.yard, Some(item.bead.clone()), window, cx);
            }
            Act::Copy => {
                let id = gpui::ClipboardItem::new_string(item.bead.clone());
                return cx.write_to_clipboard(id);
            }
            Act::Answer(ask) => {
                self.switch_to(&item.yard, window, cx);
                if self.yard == item.yard && self.model.is_some() {
                    self.set_mode(model::Mode::Decisions, window, cx);
                    self.open_card(item.bead.clone(), ask, cx);
                }
                return;
            }
            Act::Discuss => Some(Ask::Discuss),
            Act::Next => Some(Ask::Next),
            Act::Move(n) => moves(n),
            Act::Moves => moves(usize::MAX),
            Act::Resume => Some(Ask::Resume),
            Act::Requeue => Some(Ask::Requeue),
            Act::Withdraw => Some(Ask::Withdraw),
            Act::Close => Some(Ask::Close),
        };
        if let Some(ask) = ask {
            self.stand_triage(item.clone(), ask, window, cx);
        }
    }

    /// The form of `ask` over the window, for the item as its row has it.
    pub(crate) fn stand_triage(
        &mut self,
        item: Item,
        ask: Ask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.triage.form.is_some() || self.triage.out.contains(&item) {
            return;
        }
        let (Some(session), Some(model), Some(yard)) = (
            self.session_of(&item.yard),
            self.yard_of(&item),
            self.settings.yard(&item.yard),
        ) else {
            return;
        };
        let Some(spot) = model.bead_spot(&item.bead) else {
            return;
        };
        let stage = spot.stage.map_or("", |stage| stage.stage.as_str());
        let status = Self::bead_status(model, spot.stage, spot.bead, &model.on_you_beads()).0;
        let about = model::on_line(&[
            &yard.title(),
            &item.bead,
            &model::plain(&spot.bead.title),
            stage,
            &status,
        ]);
        let on = model::on_line(&["All Yards", spot.depot, spot.flow, stage, &item.bead]);
        // Another yard has the bead: its yardmaster is asked, where the window
        // follows that yard.
        let there = (model.away_yard(spot.bead))
            .filter(|_| ask.mails())
            .filter(|name| self.yard_off(name).is_none() && self.model_of(name).is_some())
            .and_then(|name| Some((name.to_string(), self.session_of(name)?)));
        let (title, stood) = (model::plain(&spot.bead.title), Stood::of(spot.bead, stage));
        let sends = !ask.closes();
        let field = cx.new(|cx| {
            let field = TextareaState::new(window, cx).auto_grow(3, 10);
            match sends {
                true => field.submit_on_enter(true),
                false => field,
            }
        });
        if ask == Ask::Next {
            field.update(cx, |field, cx| {
                field.set_value(NEXT, window, cx);
                field.set_selected_range(NEXT.len()..NEXT.len(), cx);
            });
        }
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } if (this.triage.form.as_ref())
                    .is_some_and(|form| form.sends && !form.ask.closes()) =>
                {
                    // A move that closes may be picked in the form's own list.
                    this.triage_send(cx)
                }
                InputEvent::Change => {
                    if let Some(form) = this.triage.form.as_mut().filter(|form| !form.busy) {
                        form.said = None;
                    }
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        let folded = matches!(ask, Ask::Move { at: usize::MAX, .. });
        let moves = folded.then(|| move_picker(false, window, cx));
        self.next_act();
        self.drop_removals();
        self.shut_go_to(window, cx);
        self.triage.back = window.focused(cx);
        self.triage.form = Some(TriageForm {
            to: there.unwrap_or((item.yard.clone(), session)),
            item,
            session,
            title,
            about,
            on,
            stood,
            ask,
            field,
            sends,
            moves,
            busy: false,
            said: None,
        });
        window.blur(cx);
        cx.notify();
    }

    /// Cancel, or Esc. What is on its way is not recalled: the toast says what
    /// came of it.
    pub(crate) fn leave_triage(&mut self, cx: &mut Context<Self>) {
        self.triage.form = None;
        cx.notify();
    }

    /// Why the form's button is off: words of nothing where nothing needs
    /// saying.
    fn triage_held(&self, form: &TriageForm, cx: &App) -> Result<(), String> {
        if form.busy {
            return Err(String::new());
        }
        if matches!(form.ask, Ask::Move { .. }) && form.ask.how().is_none() {
            // With a list another can be picked. Without one the yard did not
            // offer the move again.
            return Err(match form.moves {
                Some(_) => String::new(),
                None => "Open the move from the bead’s row again.".into(),
            });
        }
        let (name, session) = &form.to;
        if let Some(why) = self.yard_off(name) {
            return Err(why);
        }
        if self.session_of(name) != Some(*session)
            || self.session_of(&form.item.yard) != Some(form.session)
        {
            return Err("The yard was opened anew. Open this from the bead’s row again.".into());
        }
        let wanted = form.ask.field().1;
        match wanted && form.field.read(cx).value().trim().is_empty() {
            true => Err(String::new()),
            false => Ok(()),
        }
    }

    /// The form's button, and Return in it where that sends.
    pub(crate) fn triage_send(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.triage.form.as_ref() else {
            return;
        };
        if self.triage_held(form, cx).is_err() {
            return;
        }
        let typed = form.field.read(cx).value().trim().to_string();
        let job = match &form.ask {
            Ask::Withdraw => Job::Withdraw { reason: typed },
            Ask::Move { revision, .. } => match form.ask.how() {
                Some(how) => Job::Move {
                    how: how.clone(),
                    note: typed,
                    revision: revision.clone(),
                },
                None => return,
            },
            ask => {
                let words = match (ask.ready(), typed.is_empty()) {
                    (None, _) => typed,
                    (Some(ready), true) => ready.to_string(),
                    (Some(ready), false) => format!("{ready}\n\nReason: {typed}"),
                };
                Job::Mail {
                    text: format!("{}\n\n{words}", form.about),
                    on: form.on.clone(),
                }
            }
        };
        // The yard the call is of: another's only for a mail about a bead it
        // has.
        let session = match job {
            Job::Mail { .. } => form.to.1,
            _ => form.session,
        };
        let (item, of) = (form.item.clone(), form.field.entity_id());
        let asked = matches!(job, Job::Mail { .. }).then(|| Asked {
            session: form.session,
            at: chrono::Utc::now(),
            stood: form.stood.clone(),
        });
        let done = match &form.ask {
            Ask::Move { .. } => form.ask.how().map(|how| capital(&model::plain(&how.label))),
            _ => Some("Withdrawn".to_string()),
        };
        let done = format!("{} · {}", done.unwrap_or_default(), form.title);
        if let Some(form) = self.triage.form.as_mut() {
            form.busy = true;
            form.said = None;
        }
        self.triage.out.insert(item.clone());
        cx.notify();
        let bead = item.bead.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| make(client, me, &bead, &job),
            move |this, came, cx| {
                this.triage.out.remove(&item);
                this.triage_came(item, session, of, came, asked, done, cx);
            },
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn triage_came(
        &mut self,
        item: Item,
        session: u64,
        of: gpui::EntityId,
        came: Came,
        asked: Option<Asked>,
        done: String,
        cx: &mut Context<Self>,
    ) {
        let yard = (self.settings.yard(&item.yard)).map_or(item.yard.clone(), |yard| yard.title());
        let form = (self.triage.form.as_mut()).filter(|form| form.field.entity_id() == of);
        let why = match came {
            Came::Done => {
                if form.is_some() {
                    self.triage.form = None;
                }
                match asked {
                    Some(asked) => {
                        self.triage.asked.insert(item, asked);
                    }
                    None => {
                        self.change_in(session, cx, |m| m.moved(&item.bead));
                        self.done(format!("{done} in {yard}"), cx);
                    }
                }
                return cx.notify();
            }
            Came::NoWithdraw => {
                self.triage.no_withdraw.insert(session);
                if let Some(form) = form {
                    form.ask = Ask::Close;
                }
                "This yard’s yardr is too old to withdraw a request. Its yardmaster can close it."
                    .to_string()
            }
            Came::Not(why, now) => {
                if let (Some(form), Some(now)) = (form, now)
                    && let Some(how) = form.ask.how().cloned()
                {
                    // The same move as it is offered now, for another press.
                    let at = now.moves.iter().position(|offered| *offered == how);
                    form.ask = Ask::Move {
                        at: at.unwrap_or(usize::MAX),
                        moves: now.moves,
                        revision: now.revision,
                    };
                }
                why
            }
        };
        match (self.triage.form.as_mut()).filter(|form| form.field.entity_id() == of) {
            Some(form) => {
                form.busy = false;
                form.said = Some(why);
            }
            None => self.notice(format!("{} in {yard}: {why}", item.bead), cx),
        }
        cx.notify();
    }

    /// The keys are the form's while it stands, and the window's again once it
    /// has shut.
    pub(crate) fn sync_triage_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.line.focus_handle(cx);
        let covered = self.about.is_some() || self.feedback.is_some();
        let Some(form) = self.triage.form.as_mut() else {
            if let Some(back) = self.triage.back.take() {
                // The menu it was picked in is gone.
                let there = self.focus.contains(&back, window);
                window.focus(if there { &back } else { &self.focus }, cx);
            }
            return;
        };
        if let (
            Some(moves),
            Ask::Move {
                moves: given, at, ..
            },
        ) = (form.moves.as_mut(), &form.ask)
        {
            let items = (given.iter().enumerate())
                .map(|(n, how)| {
                    let label = capital(&model::plain(&how.label));
                    Choice::new(n.to_string(), label, format!("triage move {}", n + 1))
                })
                .collect();
            moves.sync(items, &at.to_string(), move_picker, window, cx);
        }
        let lost = window.focused(cx).is_none()
            || self.focus.is_focused(window)
            || line.is_focused(window);
        if lost && !covered {
            let first = match &form.moves {
                Some(moves) if form.ask.how().is_none() => moves.state.focus_handle(cx),
                _ => form.field.focus_handle(cx),
            };
            window.focus(&first, cx);
        }
    }

    pub(crate) fn triage_dialog(
        &self,
        dialog: Dialog,
        form: &TriageForm,
        weak: WeakEntity<Self>,
        palette: Palette,
        window: &Window,
        cx: &App,
    ) -> Dialog {
        let title = |name: &str| (self.settings.yard(name)).map_or(name.to_string(), |y| y.title());
        let (own, to) = (title(&form.item.yard), title(&form.to.0));
        let act = match (&form.moves, form.ask.how()) {
            (Some(moves), _) => Some(
                div()
                    .debug_selector(|| "triage moves".to_string())
                    .child(
                        select(moves)
                            .placeholder("Choose a Move")
                            .disabled(form.busy),
                    )
                    .into_any_element(),
            ),
            (None, Some(how)) => Some(
                div()
                    .debug_selector(|| "triage move".to_string())
                    .child(capital(&model::plain(&how.label)))
                    .into_any_element(),
            ),
            (None, None) => (form.ask.ready()).map(|ready| {
                div()
                    .debug_selector(|| "triage ready".to_string())
                    .child(ready)
                    .into_any_element()
            }),
        };
        let what = match form.ask.closes() {
            true => format!("This closes {} in {own} at once.", form.item.bead),
            false if form.ask.mails() => format!("Mail to the yardmaster of {to}."),
            false => format!("Moves {} in {own}.", form.item.bead),
        };
        let held = self.triage_held(form, cx);
        let said = (form.said.clone()).or_else(|| held.clone().err().filter(|why| !why.is_empty()));
        // A field that sends on Return would break the line as well.
        let sends = form.sends;
        let field = div()
            .debug_selector(|| "triage field".to_string())
            .when(sends, |el| el.on_action(|_: &Enter, _, _| {}))
            .child(textarea(&form.field).disabled(form.busy));
        let body = div()
            .debug_selector(|| "triage form".to_string())
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .pt_1()
            .text_size(rems(TYPE_BODY))
            .text_color(palette.text)
            .child(
                div()
                    .debug_selector(|| "triage about".to_string())
                    .child(form.about.clone()),
            )
            .children(act)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(div().text_size(rems(TYPE_LABEL)).child(form.ask.field().0))
                    .child(field),
            )
            .child(setting_note("triage what", what, palette))
            .children(said.map(|said| fault_line("triage said", said, palette)));
        let label = match form.busy {
            true => "Sending…",
            false => form.ask.button(),
        };
        let button = match form.ask.closes() {
            true => button_danger("triage send", label, palette),
            false => button_filled("triage send", label),
        };
        let (submit, cancel) = (weak.clone(), weak.clone());
        dialog
            .w(rems(FORM_WIDE).to_pixels(window.rem_size()))
            .title(SharedString::from(form.ask.title()))
            .close_button(false)
            .overlay_closable(false)
            .keyboard(true)
            // Return is the field's: no press of it is the button's.
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.perform_leave(LeaveStep::Triage, window, cx)
                });
            })
            .child(body)
            .footer(
                DialogFooter::new()
                    .child(
                        button_bezel("triage cancel", if form.busy { "Close" } else { "Cancel" })
                            .on_click(move |_, window, cx| {
                                let _ = cancel.update(cx, |this, cx| {
                                    this.perform_leave(LeaveStep::Triage, window, cx)
                                });
                            }),
                    )
                    .child(button.disabled(held.is_err()).on_click(move |_, _, cx| {
                        let _ = submit.update(cx, |this, cx| this.triage_send(cx));
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn a_move(label: &str) -> Move {
        serde_json::from_value(json!({"kind": "advance", "label": label, "to": label})).unwrap()
    }

    fn at(remark: &str) -> Standing {
        Standing {
            remark: remark.into(),
            held: model::is_held(remark),
            stalled: failed(remark, ""),
            operator: true,
            ..Standing::default()
        }
    }

    /// The first four stand whatever the yard says, and nothing after them
    /// until it has said it. What follows goes by how the bead stands.
    #[test]
    fn the_menu_goes_by_how_the_bead_stands_and_what_the_yard_offers() {
        use Act::*;
        let first = [Open, Copy, Discuss, Next];
        let of = |standing: &Standing, said: &Said| {
            let acts = offered(standing, Some(said));
            assert_eq!(acts[..4], first);
            acts[4..].to_vec()
        };
        let none = Said::default();
        for remark in ["", "held by yardmaster", "stalled · 2h", "blocked by a-1"] {
            assert_eq!(offered(&at(remark), None), first, "{remark}");
        }
        assert_eq!(of(&at(""), &none), [Close]);
        assert_eq!(of(&at("held by yardmaster"), &none), [Resume, Close]);
        assert_eq!(of(&at("stalled · 2h"), &none), [Requeue, Close]);
        assert_eq!(of(&at("blocked by a-1"), &none), [Close]);
        assert_eq!(of(&at("late by 2h"), &none), [Close]);

        let two = Said {
            moves: vec![a_move("review"), a_move("backlog")],
            mine: true,
            ..Said::default()
        };
        assert_eq!(of(&at(""), &two), [Move(0), Move(1), Withdraw]);
        // A question to the person has its card, and no move past it.
        let asks = Standing {
            ask: Some(3),
            ..at("")
        };
        assert_eq!(of(&asks, &two), [Answer(3), Withdraw]);
        // A yard that can't withdraw is asked to close.
        let old = Standing {
            no_withdraw: true,
            ..at("")
        };
        assert_eq!(of(&old, &two), [Move(0), Move(1), Close]);
        // Many alike are one entry.
        let many = Said {
            moves: (0..9).map(|n| a_move(&format!("stage-{n}"))).collect(),
            ..Said::default()
        };
        assert!(model::moves_fold(&many.moves));
        assert_eq!(of(&at(""), &many), [Moves, Close]);
    }

    /// Each reason is what the yard said; where it said none, none is made up.
    #[test]
    fn what_cannot_be_done_says_why_in_the_yard_s_words() {
        let none = Said::default();
        let why = |standing: Standing, said: &Said| held_back(&standing, said);
        for (remark, words) in [
            ("held by yardmaster", "held by yardmaster"),
            ("blocked by a-1", "blocked by a-1"),
            ("waits for a seat", "waits for a seat"),
        ] {
            let said = why(at(remark), &none);
            assert_eq!(said, [format!("Can’t be moved now: {words}")]);
        }
        let asked = Said {
            asked: vec!["ana".into()],
            ..Said::default()
        };
        assert_eq!(
            why(at(""), &asked),
            ["Can’t be moved now: a question waits on ana"]
        );
        let worked = Standing {
            worker: "build-2".into(),
            ..at("")
        };
        assert_eq!(
            why(worked.clone(), &none),
            ["Can’t be moved now: worked by build-2"]
        );
        // What the yard's events told, where the remark says nothing.
        let still = Standing {
            still: "waits for the machine, starts by itself".into(),
            ..at("")
        };
        assert_eq!(
            why(still, &none),
            ["Can’t be moved now: waits for the machine, starts by itself"]
        );
        let away = Standing {
            away: Some("At shop".into()),
            ..worked
        };
        assert_eq!(why(away, &none), ["Can’t be moved now: it is at shop"]);
        // Late says how long, and not why nothing is offered.
        let nothing = ["The yard offers you no move here"];
        assert_eq!(why(at("late by 2h"), &none), nothing);
        assert_eq!(why(at(""), &none), nothing);
        let member = Standing {
            operator: false,
            ..at("")
        };
        assert_eq!(
            why(member, &none),
            ["The yard offers you no move, and you are not its operator"]
        );
        let old = Said {
            no_moves: true,
            no_own: true,
            ..Said::default()
        };
        assert_eq!(
            why(at(""), &old),
            [
                "This yard’s yardr is too old to move it from here",
                "This yard’s yardr is too old to withdraw a request",
            ]
        );
        let failed = Said {
            fault: Some("no such bead".into()),
            ..Said::default()
        };
        assert_eq!(
            why(at(""), &failed),
            ["Its moves could not be read: no such bead"]
        );
        // With a move or a question of the person's there is nothing to say.
        let moves = Said {
            moves: vec![a_move("review")],
            ..Said::default()
        };
        assert!(why(at(""), &moves).is_empty());
        let asks = Standing {
            ask: Some(1),
            ..at("")
        };
        assert!(why(asks, &none).is_empty());
    }

    /// What was asked stands behind a bead that changed, and the clock alone
    /// changes none.
    #[test]
    fn a_bead_s_own_change_is_told_from_the_clock_s() {
        let bead = |remark: &str, working: bool| FlowBead {
            remark: remark.into(),
            working,
            ..FlowBead::default()
        };
        let of = |remark: &str| Stood::of(&bead(remark, false), "build");
        assert_eq!(of("late by 2h"), of("late by 3h"));
        assert_eq!(of("stalled · 2h"), of("stalled · 3h"));
        assert_ne!(of("held by yardmaster"), of(""));
        assert_ne!(of(""), Stood::of(&bead("", true), "build"));
        assert_ne!(of(""), Stood::of(&bead("", false), "review"));
    }

    /// The key names the yard whole, spaces and all.
    #[test]
    fn a_menu_s_key_leads_back_to_its_bead() {
        let item = Item::new("second home", "da-1b");
        assert_eq!(Item::of(&item.key()), Some(item));
        assert_eq!(Item::of("card menu da-1b"), None);
    }
}
