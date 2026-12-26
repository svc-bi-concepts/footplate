//! What the window keeps beside the model: where a yard stood when
//! it was left, what waits in the yards it follows, and what the
//! switch and the settings are asking or doing.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use gpui::{Pixels, Task};

use super::count_words;
use super::feedback::Feedback;
use super::search::Search;
use crate::api::{self, Client};
use crate::fetch::Seen;
use crate::model::{FlowView, MailKey, MailPart, MailRows, Mode, Model, Outcome, Selected};
use crate::session;
use crate::settings;
use crate::setup;
use crate::voice::{Caption, Queue, Speaking, State, Voice};

/// What the open crew member did last, which the line at the foot of their
/// conversation ends with, and when the yard is asked for it again. It
/// stands apart from the line: the line's own change starts the count of
/// seconds again, and an act replaced by the next must not.
#[derive(Default)]
pub(crate) struct CrewAct {
    pub(crate) words: Option<String>,
    /// Which line the act is of, counted as the line changes: an answer to
    /// what was asked for an earlier one is dropped.
    pub(crate) line: u64,
    /// A call is out, for this line or an earlier one: there is never a
    /// second beside it.
    pub(crate) asking: bool,
    /// When the yard is asked next; none is as soon as may be.
    pub(crate) due: Option<Instant>,
}

/// A pairing's code as it was typed where the yard's address is known
/// already: what a pairing's QR code holds may be given for it, and is
/// its code — the second of its fields, with a yard and a channel key
/// after it where the QR holds them.
pub(crate) fn code_of(typed: &str) -> String {
    let typed = typed.trim();
    match typed.split('#').collect::<Vec<_>>().as_slice() {
        [_, code, ..] => code.trim().to_string(),
        _ => typed.to_string(),
    }
}

/// Which of the account's yards a pairing is for, where what was typed
/// for its code holds the edge QR code's third segment,
/// `<address>#<code>#<yard>`. None where no third stands: a bare code,
/// or a QR code of a yard reached direct.
pub(crate) fn yard_of(typed: &str) -> Option<String> {
    match typed.trim().split('#').collect::<Vec<_>>().as_slice() {
        [_, _, yard, ..] => match yard.trim() {
            "" => None,
            yard => Some(yard.to_string()),
        },
        _ => None,
    }
}

/// The yard's channel public key a pairing is sealed by, where what
/// was typed for its code holds the QR code's fourth field,
/// `<address>#<code>#<yard>#<channel>`: still as text, as
/// [`crate::yard::pairing_text`]'s is. None where no fourth stands.
pub(crate) fn channel_of(typed: &str) -> Option<String> {
    match typed.trim().split('#').collect::<Vec<_>>().as_slice() {
        [_, _, _, channel, ..] => match channel.trim() {
            "" => None,
            channel => Some(channel.to_string()),
        },
        _ => None,
    }
}

/// The name a device that pairs from this machine is given at the yard,
/// from the machine's own: the yard holds a device's name to letters,
/// digits and `.`, `_`, `-`, starting with a letter or a digit and no more
/// than 64 long, so any other character becomes a dash, dashes run
/// together to one, and the ends are trimmed. A machine that says nothing
/// usable is `footplate`, the name the edge gives the device it pairs for an
/// account's own yard.
#[cfg(test)]
pub(crate) fn device_name(machine: &str) -> String {
    let mut name = String::new();
    for c in machine.trim().chars() {
        let c = match c.is_ascii_alphanumeric() || matches!(c, '.' | '_') {
            true => c,
            false => '-',
        };
        match (name.is_empty(), c) {
            // A name starts with a letter or a digit.
            (true, c) if !c.is_ascii_alphanumeric() => {}
            // A dash after a dash says nothing more.
            (false, '-') if name.ends_with('-') => {}
            _ => name.push(c),
        }
    }
    name.truncate(64);
    let name = name.trim_end_matches('-');
    match name.is_empty() {
        true => "footplate".to_string(),
        false => name.to_string(),
    }
}

/// A row of the open conversation to keep in place while older mail is
/// put in above it: what the row is, which holds wherever the rows above it
/// stand, and how far its top stood under the top of the view (a negative
/// distance where the top of the view is inside the row).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Anchor {
    pub(crate) key: (u64, MailPart),
    pub(crate) off: Pixels,
}

/// What the open conversation's list was last told it stands for: the yard
/// and the layout of the mail the window held of the conversation then. A
/// frame finds a layout made under the same key as the one it would make,
/// and tells the list nothing; one that finds another tells it what changed.
pub(crate) struct MailSeen {
    pub(crate) yard: String,
    pub(crate) key: MailKey,
    pub(crate) rows: Rc<MailRows>,
}

/// A piece of a letter the pointer can stand on: its head or its body.
/// The two stand touching, with no strip between them that is neither, so
/// the letter is one hover target; each still tells the window of the
/// pointer on its own: see [`Footplate::hover_react`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Piece {
    Head,
    Body,
}

/// Where a yard stood when it was left for another: each mode's open row
/// and its list's scroll, and the scroll of what the open row showed, which
/// is that row's alone: the yard may be come back to in another mode. Of
/// a conversation and the yard row that is how far above its newest the
/// view stood, since a yard opened again has the newest of a
/// conversation first and the older above it; of a card, how far below
/// its top, with the cards that stood expanded: folded again, a card is
/// shorter than where it stood.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Place {
    /// The open row of each mode, by mode: what each mode reopens on.
    pub(crate) rows: [Option<Selected>; 3],
    /// The list's scroll in each mode, by mode: how far below its top.
    pub(crate) lists: [Pixels; 3],
    /// The row that was open, and how its pane stood.
    pub(crate) open: Option<Selected>,
    pub(crate) off: Pixels,
    pub(crate) expanded: HashSet<(String, u64)>,
    pub(crate) texts: HashSet<(String, u64)>,
    pub(crate) decided_expanded: bool,
    pub(crate) quiet_expanded: bool,
    /// Which arrivals view stood: the departures board where true, the
    /// panel where false, as the head's toggle sets it.
    pub(crate) departures: bool,
    /// Which flow view stood, as the head's segmented sets it.
    pub(crate) flow_view: FlowView,
    /// The flows whose completed work stood unfolded in their list.
    pub(crate) expanded_landings: HashSet<(String, String, String)>,
    /// The stage groups that stood folded to their heads in a flow's list.
    pub(crate) folded_stages: HashSet<(String, String, String, String)>,
    /// The history's chip and the folded rows standing open, as the
    /// folded history itself is kept.
    pub(crate) decided_chip: Option<Outcome>,
    pub(crate) decided_folds: HashSet<(String, u64)>,
}

impl Place {
    /// The row the mode was left on, if any.
    pub(crate) fn row(&self, mode: Mode) -> Option<Selected> {
        self.rows[mode.index()].clone()
    }

    /// The row whose pane is put back where it stood, with how far that is:
    /// `shown`, the row that is open now, where it is the one that was.
    pub(crate) fn returning(&self, shown: Option<&Selected>) -> Option<(Selected, Pixels)> {
        let row = self.open.as_ref().filter(|open| shown == Some(*open))?;
        Some((row.clone(), self.off))
    }

    /// How far below its top the mode's list stood.
    pub(crate) fn list(&self, mode: Mode) -> Pixels {
        self.lists[mode.index()]
    }
}

/// Why a yard that could not be opened is not reached, in a word or two:
/// its address or its token's file is refused, and nothing was asked.
pub(crate) const NOT_OPENED: &str = "cannot be opened";

/// Whether a yard that is away is asked again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Away {
    /// Every few seconds.
    Trying,
    /// Not until another is chosen: the one that was could not be opened.
    Stopped,
    /// Not until the device is paired again: the yard does not let it in.
    Out,
    /// Not until signed in again: the edge does not let the session in.
    SignedOut,
}

/// What is typed in the settings for a yard: one to add, a sign-in for
/// a hosted one, a code for one that is listed, or another name for one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Adding {
    /// A yard of this machine: its name and its socket.
    Near,
    /// A yard at an address: its name, its address and a pairing's code.
    Far,
    /// A pairing's code for the yard of this name, to pair its device
    /// again.
    Again(String),
    /// A hosted yard: its name, the edge's origin, which of the
    /// account's yards there, and the Kratos account's email and password
    /// to sign in with. Signing in writes the session file and moves to
    /// pairing the device.
    Hosted,
    /// The Kratos account's email and password for the hosted yard of
    /// this name, whose session is signed in again.
    SignInAgain(String),
    /// Another name for the yard of this name, which keeps its reach,
    /// its files and what was written for it.
    Rename(String),
}

/// What a pairing failure says, with its next step. Refusals already say
/// why the yard declined the code; transport and unreadable-answer errors
/// need a way to recover too.
pub(crate) fn pairing_failure(error: api::Error) -> String {
    match error {
        api::Error::Refused { code, message } if code == "wrong_code" => format!(
            "Pairing failed: {message} Check the code the yard shows on its own screen before trying again (a code the edge's page showed you does not seal this device); if the pairing ended, ask the operator to open another one."
        ),
        api::Error::Refused { message, .. } => format!("Pairing failed: {message}"),
        api::Error::Down(why) => format!(
            "Pairing failed because the yard does not answer ({why}). Check the origin and your connection, then try the code again. If it has been used, ask the operator to open another pairing."
        ),
        api::Error::Protocol(why) => format!(
            "Pairing failed because the yard's answer could not be read: {why}. Check the origin and ask the operator to open another pairing."
        ),
        api::Error::NotLetIn => {
            "Pairing failed: this device is no longer let in. Ask the operator to open another pairing for this device.".to_string()
        }
        api::Error::NotSignedIn => {
            "Pairing failed: this session is no longer signed in. Sign in again, then pair this device.".to_string()
        }
        // The pairing's own 401 is read before this (no pairing is open);
        // one a gateway answered says nothing of the code.
        api::Error::Gateway => {
            "Pairing failed: a gateway turned the request away (401). Try the code again; if the yard says it is used, ask the operator to open another pairing.".to_string()
        }
        api::Error::NoDevice => {
            "Pairing failed: no yard answers at this origin. Check the origin and ask its operator to open a pairing.".to_string()
        }
        // A pairing reads no stream; said as nothing answering, were it.
        api::Error::Silent => {
            "Pairing failed because the yard does not answer. Check the origin and your connection, then try the code again.".to_string()
        }
        api::Error::Slow {
            idempotent: false,
            sent: false,
        } => "Pairing failed because the yard did not answer in time. Nothing was paired; try the code again.".to_string(),
        api::Error::Slow { idempotent: false, .. } => "The yard did not answer in time; pairing may or may not have happened. Check whether this device is paired before trying again.".to_string(),
        // A pairing is not idempotent, but keep the plain recovery if a
        // caller supplies the other timeout kind.
        api::Error::Slow { idempotent: true, .. } => {
            "Pairing failed because the yard is slow to answer. Try again shortly.".to_string()
        }
    }
}

/// What the switch is doing: nothing else of it starts meanwhile. Asking
/// is down's question being read, which is too quick to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SwitchBusy {
    Starting,
    Stopping,
    Asking,
    Login,
    Installing,
}

/// What Agents & you is doing: nothing else of it starts meanwhile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum OperatorBusy {
    Reading,
    Saving,
}

/// The About card, while it stands over the window: what the yardr on this
/// machine says of itself, and where it is. None until the yardr has been
/// asked its version, which is done when the card opens.
#[derive(Debug)]
pub(crate) struct About {
    pub(crate) seen: Option<Seen>,
}

/// What a dialog that was shut had in it, for the kit to draw while it fades.
/// The dialog's builder holds it, and drops it as the fade ends.
pub(crate) enum Left {
    About(About),
    Feedback(Feedback),
    Search(Search),
}

/// What the status row at the list's head is for the open yard.
pub(crate) enum SwitchFor {
    /// A yard of this machine: its home, or none for this run's, which
    /// takes no `--home` flag.
    Near(Option<PathBuf>),
    /// A yard at an address: its processes are elsewhere, and there is no
    /// switch.
    Far,
    /// A yard of this machine whose socket names no yard home: the switch
    /// says so, and starts nothing.
    NoHome,
}

/// How the open yard stands, for the row under its name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SwitchState {
    /// A yard whose processes are elsewhere, answering or not.
    Far,
    /// A yard at an address this device holds no token of: why, in words.
    NoToken(String),
    /// A yard of this machine whose entry names no yard home.
    NoHome,
    Starting,
    Stopping,
    Installing,
    Stopped,
    Reconnecting,
    /// There is no yardr on this machine to start or stop the yard with.
    NoYardr {
        running: bool,
    },
    Running,
    /// What the last start could not start, in yardr's words.
    Troubles(String),
    /// Not read yet.
    Unread,
    NoYard,
    /// A process and no socket: half started, or half stopped.
    HalfStarted,
    /// The edge knows this session no more: the short why.
    SignedOut(String),
    /// The yard does not let this device in: the short why.
    NotLetIn(String),
}

/// What the status row's words need beside the state.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Standing<'a> {
    /// The window is the operator's, or the yard has not said yet.
    pub operator: bool,
    /// The yard is of this machine, so that it is started and stopped here.
    pub near: bool,
    /// The yard answers.
    pub answers: bool,
    /// The yard is of the settings' list, not the environment's one: its
    /// device is paired and its account signed in from here.
    pub listed: bool,
    /// This machine's yardr is there to run.
    pub yardr: bool,
    /// What the last look for yardr, or the last install, came to.
    pub note: Option<&'a str>,
}

/// The row under the yard's name: how the yard stands, and the one act that
/// answers it.
#[derive(Clone, Debug)]
pub(crate) struct Status {
    pub words: String,
    /// What it means for this window, where that takes a sentence: whole, on
    /// lines of its own under the row.
    pub under: Option<&'static str>,
    /// The words' selector.
    pub selector: &'static str,
    pub mark: (super::ui::MarkShape, gpui::Rgba),
    /// What stands under the pointer on the words: them whole where the row
    /// can cut them, or why.
    pub tip: Option<String>,
    pub fix: Option<Fix>,
}

/// The question before a yard is taken off the list, as it is asked: the
/// yard it is of, and what goes with it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Removal {
    pub yard: String,
    pub question: String,
    pub goes: String,
}

/// A stop of the yard called `yard` that was let go of: its question came
/// when the person was no longer there to be asked. `read` once the line that
/// says so was in view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StopLetGo {
    pub yard: String,
    pub read: bool,
}

impl StopLetGo {
    pub(crate) fn of(yard: String) -> StopLetGo {
        StopLetGo { yard, read: false }
    }
}

/// What a yard's counts say where nothing in it waits.
pub(crate) const NOTHING_WAITS: &str = "nothing waiting";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fix {
    pub label: &'static str,
    pub selector: &'static str,
    pub act: FixAct,
}

/// What a press on the row's button does ([`super::Footplate::perform_fix`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FixAct {
    Start,
    Stop,
    Install,
    TryNow,
    SignIn,
    PairAgain,
    PairThis,
}

/// What switching "start at login" came to: what `up --login` did, or
/// what the daemon's uninstall removed.
pub(crate) enum LoginDid {
    Checked(Result<setup::Up, String>),
    Unchecked(Result<setup::Uninstalled, String>),
}

/// What a reading of the switch came to: the yardr to run from here on,
/// and what `status` said.
pub(crate) enum SwitchRead {
    /// yardr is ready: the program, the PATH widened by doctor, what
    /// status said, and what there is to know of the yardr where a newer
    /// one could not be had.
    Ready {
        program: PathBuf,
        path: std::ffi::OsString,
        status: Result<setup::Status, setup::StatusError>,
        /// Where the yard stands with its edge; none where `status`
        /// could not say how it stands. A stopped yard's is known.
        edge: Box<Option<Result<setup::EdgeStatus, String>>>,
        note: Option<String>,
    },
    /// There is no yardr, in the lookup's words: nothing of the switch
    /// runs.
    NoYardr(String),
}

/// What was done in "Use It From Your Phone" while it shows, beyond what
/// the yard says itself. It goes with the pane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PhoneSteps {
    pub(crate) account: Account,
    /// The person said their phone has the app.
    pub(crate) app: bool,
    /// Starting the yard with the computer was asked for here.
    pub(crate) login: bool,
}

/// How far the free account is, as far as the window can know.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Account {
    #[default]
    Unasked,
    /// Its page was opened.
    Asked,
    /// The person has one.
    Had,
}

/// The open yard being connected to its edge, while its pane shows.
/// Dropped, it is over: the yardr that waits for the approval ends.
pub(crate) struct EdgeConnecting {
    /// None in a posed screenshot alone, which runs nothing.
    pub(crate) _run: Option<setup::EdgeConnect>,
    /// What the edge asks the approval with, once it does.
    pub(crate) code: Option<setup::EdgeCode>,
    /// What follows the run, and what draws its minutes again.
    pub(crate) _following: Option<(Task<()>, Task<()>)>,
}

/// What a yard has waiting: the switcher shows it for a yard that is not
/// open, as it stands now, since every yard is followed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Counts {
    pub(crate) mail: usize,
    pub(crate) decisions: usize,
    /// The beads parked for the person's move: theirs to move when they
    /// open Decide, so they stand in the words of the tile's tooltip, the
    /// switcher and the tray, and in no number that calls the person
    /// ([`Counts::waiting`], the Decide tile's badge).
    pub(crate) parked: usize,
    pub(crate) notices: usize,
    pub(crate) changed: usize,
}

/// The words of several counts in order, joined with a middle dot; none
/// where none of them counts.
fn dotted(parts: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// What makes a yard entry the same yard while a call is away from the
/// window. Its display name alone may be reused after the entry is removed.
#[derive(Clone, Debug, Eq)]
pub(crate) enum YardIdentity {
    Listed(settings::Yard),
    Environment(String, Option<PathBuf>),
}

impl PartialEq for YardIdentity {
    /// The same yard is the same reach: a change of the web view's
    /// address or the run base alone restores no draft less.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (YardIdentity::Listed(a), YardIdentity::Listed(b)) => a.same_yard(b),
            (YardIdentity::Environment(a, at), YardIdentity::Environment(b, by)) => {
                a == b && at == by
            }
            _ => false,
        }
    }
}

/// What the open yard's rail may count: its model while it answers, and
/// nothing while it is away, even where its last rows stay on screen.
pub(crate) fn rail_counts(model: Option<&Model>, away: bool) -> Option<Counts> {
    if away { None } else { model.map(Counts::of) }
}

impl Counts {
    pub(crate) fn of(model: &Model) -> Counts {
        Counts {
            mail: model.rows().iter().map(|row| row.unread).sum(),
            decisions: model.decisions_count(),
            parked: model.parked_count(),
            notices: model.yard_unread(),
            changed: model.timetable_news(),
        }
    }

    /// How many things of the yard call the person: the mail that is not
    /// read and the cards to decide. A notice of the yard asks nothing of
    /// them, and neither does a bead that changed. A bead parked for their
    /// move waits on them but is no call. It stands in Decide for when they
    /// open it, and no number that draws the eye counts it.
    pub(crate) fn waiting(&self) -> usize {
        self.mail + self.decisions
    }

    /// In words.
    pub(crate) fn line(&self) -> String {
        let parts: Vec<String> = [
            count_words(self.mail, "mail", "mail"),
            count_words(self.decisions, "decision", "decisions"),
            count_words(self.parked, "to move", "to move"),
            count_words(self.notices, "notice", "notices"),
        ]
        .into_iter()
        .flatten()
        .collect();
        match parts.is_empty() {
            true => NOTHING_WAITS.to_string(),
            false => parts.join(", "),
        }
    }

    /// What the switcher's row carries of these counts: the waiting
    /// number with the tooltip's words. The tooltip numbers each kind,
    /// decisions first and the beads to move after them; a notice asks
    /// nothing and a bead to move is no call, so neither adds to the
    /// waiting number.
    pub(crate) fn switcher(&self) -> (String, String) {
        let words = dotted([
            count_words(self.decisions, "decision", "decisions"),
            count_words(self.parked, "to move", "to move"),
            count_words(self.mail, "mail", "mail"),
            count_words(self.notices, "notice", "notices"),
        ]);
        let words = words.unwrap_or_else(|| NOTHING_WAITS.to_string());
        (self.waiting().to_string(), words)
    }

    /// What the rail's tile of `mode` carries of these counts: the
    /// badge's label, if it has a badge, with the tooltip's words, or none
    /// where the tile carries nothing. Chat carries the unread mail,
    /// decisions the beads whose asks wait, the timetable the person's beads added or
    /// closed since they last had it open; nothing is carried where nothing
    /// waits, and the notices are no glyph's. Above nine the badge says 9+,
    /// and the tooltip still says the number. The beads parked for the
    /// person's move stand in decisions' tooltip after the asks, and are
    /// no badge's number: with no ask open, that tile has its words and no
    /// badge.
    pub(crate) fn rail(&self, mode: Mode) -> Option<(Option<String>, String)> {
        let (n, words) = match mode {
            Mode::Chat => (self.mail, count_words(self.mail, "mail", "mail")),
            Mode::Decisions => (
                self.decisions,
                dotted([
                    count_words(self.decisions, "decision", "decisions"),
                    count_words(self.parked, "to move", "to move"),
                ]),
            ),
            Mode::Timetable => (
                self.changed,
                count_words(self.changed, "bead changed", "beads changed"),
            ),
        };
        let label = (n > 0).then(|| match n > 9 {
            true => "9+".to_string(),
            false => n.to_string(),
        });
        words.map(|words| (label, words))
    }
}

/// How many things wait for the person over every yard that is followed,
/// which the dock's icon says (dock.rs): each yard's as the switcher counts
/// them, summed. A yard has none to count until it was reached once; one
/// that was and is not reached now counts what it last had, which waits
/// there still.
pub(crate) fn waiting(yards: impl IntoIterator<Item = Option<Counts>>) -> usize {
    yards.into_iter().flatten().map(|c| c.waiting()).sum()
}

/// A yard as the window follows it, and all that is of it and not of the
/// window: the open yard's is in the window's own fields of these names,
/// and that of each other yard of the settings is held here, going on with
/// its yard, until the window shows it.
pub(crate) struct Held {
    /// Which following this is, counted from the window's start: what the
    /// follower's words and the answers to its calls are of, wherever the
    /// yard is by the time they come.
    pub(crate) session: u64,
    /// The yard of the settings it was opened as. One listed otherwise by
    /// now is another yard, and is opened anew.
    pub(crate) entry: Option<settings::Yard>,
    pub(crate) client: Option<Client>,
    pub(crate) following: Option<Task<()>>,
    pub(crate) following_stop: Option<session::FollowControl>,
    /// No row of it is open while it is held ([`Model::leave`]).
    pub(crate) model: Option<Model>,
    pub(crate) down: Option<String>,
    pub(crate) away: Away,
    pub(crate) said: Option<api::Me>,
    pub(crate) approving: Option<(String, u64)>,
    pub(crate) approve_elsewhere: HashSet<(String, u64)>,
    pub(crate) refused: HashMap<(String, u64), String>,
    pub(crate) ask_generation: u64,
    pub(crate) returns_read: Option<chrono::DateTime<chrono::Utc>>,
    /// Whether a write of Build's or a mail to the yardmaster is still on its
    /// way for this yard. It stays with the yard across a switch, so that no
    /// second one goes while the first is unresolved.
    pub(crate) line_filing: bool,
    /// The same of a comment on a page of its.
    pub(crate) commenting: bool,
}

/// A pairing approval's sitting: the transient the approval answered,
/// shown on its decided card until the screen is left or the code runs
/// out, and then its ended state, which holds no code. Screen memory
/// alone: never logged, never filed, and dropped when the card is left.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ApprovalPairing {
    /// The approval's transient with its card: an ending away, and why
    /// the last ending did not go, where one did not.
    Shown {
        bead: String,
        ask: u64,
        pairing: api::AskPairing,
        ending: bool,
        end_refused: String,
    },
    /// The pairing ended, or its code ran out: the screen's ended
    /// state, with no code and no QR in it. The device and the user are
    /// no secret: the decided card names them too.
    Ended {
        bead: String,
        ask: u64,
        device: String,
        user: String,
        expired: bool,
    },
}

impl ApprovalPairing {
    /// The decided card the sitting is shown on.
    pub(crate) fn card(&self) -> (String, u64) {
        match self {
            ApprovalPairing::Shown { bead, ask, .. } => (bead.clone(), *ask),
            ApprovalPairing::Ended { bead, ask, .. } => (bead.clone(), *ask),
        }
    }

    /// Whether the sitting still shows the transient: a shown pairing
    /// whose code has not run out.
    pub(crate) fn live(&self) -> bool {
        let ApprovalPairing::Shown { pairing, .. } = self else {
            return false;
        };
        match pairing.expires.parse::<chrono::DateTime<chrono::Utc>>() {
            Ok(ends) => ends.timestamp() > chrono::Utc::now().timestamp(),
            // A code with no readable end must not stay on screen.
            Err(_) => false,
        }
    }
}

impl Drop for Held {
    /// A yard that is held no longer is followed no longer.
    fn drop(&mut self) {
        if let Some(stop) = self.following_stop.take() {
            stop.stop();
        }
    }
}

/// A voice session as the window keeps it: the thread that holds the socket,
/// the devices it hears and speaks through, and what the conversation's head
/// shows of it. One at a time, in the conversation it was started in, and
/// never held with a yard: leaving the conversation, the yard or the window
/// ends it (design 3.2).
pub(crate) struct Talk {
    /// Which session of all the window started this is: what it tells
    /// carries it, and what an earlier one tells after it ended is told of
    /// no more.
    pub(crate) id: u64,
    /// The conversation voiced, by the name its row has.
    pub(crate) with: String,
    /// The microphone and the speaker, once the session stands. Dropped
    /// before the session is stopped.
    pub(crate) devices: Option<Box<dyn Any + Send>>,
    pub(crate) voice: Voice,
    /// The speaker's end of the session, to read what is queued from.
    pub(crate) speaker: Arc<Mutex<Queue>>,
    /// Hands on the loop that tells the window what the session says, for as
    /// long as it is held here.
    pub(crate) _updates: Task<()>,
    /// When the session stood, which its minutes count from: none before.
    pub(crate) stood: Option<Instant>,
    /// What the person has said that no request has taken, which the
    /// caption shows.
    pub(crate) caption: Caption,
    /// The window's own words in the caption's place, where what was said did
    /// not go to the yard: why. Gone when the person speaks again.
    pub(crate) words: Option<String>,
    /// A request's mail is sent and its answer not yet in: the yard is
    /// working.
    pub(crate) unanswered: bool,
    /// Since when nobody has spoken and no request waited.
    pub(crate) quiet_since: Instant,
    pub(crate) speaking: Speaking,
    /// The newest mail of the other side that the voice has been given: one
    /// the stream tells of twice is spoken once.
    pub(crate) answered_through: u64,
    /// What the window draws: the state's words beside the composer's
    /// button and the minutes and cost in the head, as the last look at the
    /// session saw them.
    pub(crate) state: State,
    pub(crate) meter: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a pairing's QR code holds is its code, and where the address
    /// is the edge's, which of the account's yards beside it.
    #[test]
    fn what_a_pairing_s_qr_code_holds_is_a_code_and_maybe_a_yard() {
        assert_eq!(code_of(" K7QM-2XPD "), "K7QM-2XPD");
        assert_eq!(code_of("https://mac.example.net#K7QM-2XPD"), "K7QM-2XPD");
        assert_eq!(code_of("https://my.yardr.dev#K7QM-2XPD#airy"), "K7QM-2XPD");
        assert_eq!(yard_of("K7QM-2XPD"), None);
        assert_eq!(yard_of("https://mac.example.net#K7QM-2XPD"), None);
        assert_eq!(
            yard_of(" https://my.yardr.dev#K7QM-2XPD#airy "),
            Some("airy".to_string())
        );
        assert_eq!(yard_of("https://my.yardr.dev#K7QM-2XPD#"), None);
    }

    /// A device is named after its machine, to the yard's rule for a
    /// device's name: letters and digits first, then those and `.`, `_`
    /// and `-`, 64 at most.
    #[test]
    fn a_device_is_named_after_its_machine_to_the_yard_s_rule() {
        for (machine, name) in [
            ("studio-mac", "studio-mac"),
            ("Studio-Mac.local\n", "Studio-Mac.local"),
            ("Jo's MacBook Pro", "Jo-s-MacBook-Pro"),
            ("  work  laptop  ", "work-laptop"),
            ("--.odd_one--", "odd_one"),
            ("a/b", "a-b"),
            ("", "footplate"),
            ("üñí", "footplate"),
            ("---", "footplate"),
        ] {
            assert_eq!(device_name(machine), name, "{machine:?}");
        }
        let long = device_name(&"x".repeat(100));
        assert_eq!(long.len(), 64);
        // 63 letters and a space: the dash the space became is trimmed.
        assert_eq!(
            device_name(&format!("{} y", "x".repeat(63))),
            "x".repeat(63)
        );
    }
}
