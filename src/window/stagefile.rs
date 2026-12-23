//! A stage file or a prompt edited in place, in the context drawer's tabs
//! and in Build's sheet: where a stage file's text comes from, what the
//! yard found wrong with its `## Ask`, and the one editor both draw. A stage
//! file of a store flow or a pack's is the
//! yard's own copy, so the operator's edit saves straight to it
//! (`PutStageFile`), with no mail and no card: the editor's Review… shows the
//! change line by line, Save passes the weighty gate (the system's
//! unlock, or the stage's name typed back where none is offered) and only
//! then writes, over the digest the file was read at, so that a file that
//! moved since is refused and the text typed stays. A group's prompt and a
//! crew member's are the same editor over another target (`EditAt`): the
//! gate takes back the group's or the member's name, and the write is
//! `PutPrompt`, the yard writing the prompt where it keeps it, with no card
//! either; a session already running keeps the prompt it started with. A
//! prompt is one file wherever it is read, so its editor says before Review…,
//! and again in the review, whose it is and every stage and crew member in
//! every depot that reads the same file (`PromptReach`): the `Line` of each
//! other depot, which the editor asks for once as it opens.
//! A prompt that is a depot's own role file is the repository's, which the
//! yard does not write to: its Edit is the same editor (`EditAt::RoleFile`),
//! and File Bead files a bead in that depot with the new text whole
//! (`FileBead`), for a builder to commit, with no unlock and no name typed
//! back since nothing changes until that commit has passed review. The
//! prompt keeps the text the line read, which is the text in force, and a
//! line under it says which bead was filed and that the new text applies
//! once it lands.
//! A stage file of a repository flow is the repository's, which the
//! yard does not write to: its Edit is the same editor, and the first save
//! copies all of the depot's repository flows into the yard's store
//! (`CopyRepoFlows`) and saves the text over the copy, in one review and
//! behind one gate, the review saying so. Where the flows come from is said
//! once, on the flow's top line (`flow_source_line`), which also has Copy
//! Flows into Yard… for a copy with no edit. Restore Prior Text… puts back
//! the text the file stood as before its last save, through the same review
//! and gate.

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, Focusable, FontWeight, HighlightStyle,
    SharedString, StyledText, Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _,
    button::Button,
    input::{InputEvent, InputState, Position, TextareaState},
};

use super::Footplate;
use super::layer::Layer;
use super::line::sendable;
use super::metrics::RADIUS_CONTROL;
use super::ui::{self, input as kit_input, set_input_value, textarea as kit_textarea};
use super::words::{begun, capital, plural};
use crate::api::{CopiedFlows, Error, Line, LineFlow, LinePrompt, LineStage, LineStageFile};
use crate::model::{self, DiffRow, LineDiff, PromptOwner, PromptUses, STAGE_FILE_NONE};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_META, TYPE_SECTION};
use crate::unlock;

/// How many unchanged lines stand either side of a change in the review.
const DIFF_CONTEXT: usize = 3;

/// What the editor says before Review…: nothing is written by it, and what
/// follows is the review.
pub(crate) const EDITOR_WORDS: &str =
    "Review… shows the change line by line first. Nothing is written until you save it there.";

/// The same for a depot's own role file, whose save files a bead and writes
/// no prompt.
pub(crate) const ROLE_FILE_EDITOR_WORDS: &str = "Review… shows the change line by line first. Nothing is filed until you press File Bead there.";

/// What the editor says of a file that changed under it. The text typed is
/// over the file that was read, so the yard would refuse it as stale.
pub(crate) const EDITOR_MOVED: &str = "This stage file changed since you read it, so saving is held. Copy your text if you want it, cancel, and edit again over the text that stands now.";

/// What the editor says of a prompt that changed under it, as a stage file's
/// does.
pub(crate) const PROMPT_MOVED: &str = "This prompt changed since you read it, so saving is held. Copy your text if you want it, cancel, and edit again over the text that stands now.";

/// The editor's button to its review, which its sentences name.
pub(crate) const REVIEW: &str = "Review…";

/// The review's button where the yard writes the text.
pub(crate) const SAVE: &str = "Save";

/// The review's button over a depot's own role file, which writes no prompt.
pub(crate) const FILE_BEAD: &str = "File Bead";

/// The button that opens the review over the text a file stood as before its
/// last save, which the line of a save names.
pub(crate) const RESTORE: &str = "Restore Prior Text…";

/// How many rows of where a prompt is used the editor draws before the rest
/// wait behind "and K more".
const REACH_ROWS: usize = 4;

/// The least height of a sheet's field and of the change its review shows, in
/// rems: a few lines, which scroll.
const FIELD_LEAST: f32 = 4.;

/// The height of the field in a drawer, which scrolls as a whole.
const FIELD_DRAWER: f32 = 20.;

/// The greatest height of the list of where a prompt is used in a sheet, once
/// all of it is asked for, and of a refusal in a sheet's foot.
const REACH_MOST: f32 = 10.;
const SAID_MOST: f32 = 5.;

/// What the editor says in the list's place while the lines of the other
/// depots are still being read.
const REACH_READING: &str = "Reading where this is used…";

/// What the review says of what a save changes, as the weighty class the
/// yard words the cards' weight by: a stage file is what each session in
/// the stage reads when it starts.
const SAVE_WEIGHT: &str = "changes what every future session in this stage reads";

/// The same for a prompt, which each session of its group or crew member
/// reads when it starts: one already running keeps the prompt it started
/// with.
fn prompt_weight(owner: &PromptOwner) -> String {
    format!("changes what every new session of {} reads", owner.name())
}

/// What the review says a save of a depot's own role file does, where a
/// prompt's says what it weighs: nothing is written here, a bead is filed in
/// the depot, and the text applies once a builder's commit of it has landed.
/// Said as the line stands in the weight's place, with no weighty class: no
/// gate is passed, since the commit passes review before anything changes.
fn role_file_weight(depot: &str) -> String {
    format!("Files a bead in {depot}: applies after a builder commits it and it lands")
}

/// What the line under a role file says after the bead's id, which it draws as
/// the link it is: the new text is not in force yet.
fn filed_after(depot: &str) -> String {
    format!("in {depot}: the new text applies once it lands.")
}

/// The line under a role file after a save the yard took, as plain words.
fn filed_words(bead: &str, depot: &str) -> String {
    format!("Filed {bead} {}", filed_after(depot))
}

/// What the yard does with the flows it copied: the confirmation of a copy
/// and the review of a save that copies first say it in the same words.
macro_rules! copy_holds {
    () => {
        "and the yard holds them from then on. A later change in the repository no longer governs them until you switch the depot's flows back, which the yard names when it is done."
    };
}

/// What the copy says it does, and what it does not: the repository's own
/// flows stay where they are, and the yard says the command that goes back.
const COPY_WORDS: &str = concat!(
    "This copies the flows of the depot's repository into the yard's store, with their stage files, ",
    copy_holds!(),
    " Every stage then edits in place."
);

/// What a save says whose copy went and made no flow to save over.
const COPIED_WITHOUT_IT: &str = "the flows are copied into the yard; the save did not go: the copy has no flow of this stage's bead type";

/// What the copy changes, in the weighty class's words.
const COPY_WEIGHT: &str = "copies the depot's repository flows into the yard, which then holds them instead of the repository";

/// What the review of a save on a repository flow says under the change,
/// once: that the save copies the depot's flows first, and what that costs.
fn save_copies_words(depot: &str) -> String {
    format!(
        concat!(
            "Saving first copies all of {}'s repository flows into the yard's store, with their stage files, ",
            copy_holds!(),
            " Your change is then saved over the copy."
        ),
        depot
    )
}

/// One stage of one flow of one depot: what an editor, a copy and a saved
/// line stand over.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StageAt {
    pub(crate) depot: String,
    pub(crate) flow: String,
    pub(crate) flow_type: String,
    pub(crate) stage: String,
}

impl StageAt {
    pub(crate) fn of(depot: &str, flow: &LineFlow, stage: &str) -> Self {
        StageAt {
            depot: depot.to_string(),
            flow: flow.name.clone(),
            flow_type: flow.flow_type.clone(),
            stage: stage.to_string(),
        }
    }
}

/// What an editor stands over: one stage's file, or one prompt, a group's or
/// a crew member's. The editor, its review and its gate are the same for
/// both; what differs is what is written (`PutStageFile` or `PutPrompt`),
/// what the gate takes back and what the review says the change weighs. A
/// prompt that is a depot's own role file is a third, which writes nothing:
/// its save files a bead.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum EditAt {
    StageFile(StageAt),
    /// A prompt of `depot`'s line: a group's, which every stage the group
    /// serves reads as one text, or a crew member's.
    Prompt {
        depot: String,
        owner: PromptOwner,
    },
    /// A prompt of `depot`'s line that is the depot's own role file: `found`
    /// is its path in the depot's repository and `commit` the base commit the
    /// line read it at, which the bead a save files says the text was edited
    /// from. `owner` is whose prompt it is, as for `Prompt`: the file may be
    /// read by a group and by crew members of the depot, and the editor
    /// stands under the row it was opened from.
    RoleFile {
        depot: String,
        owner: PromptOwner,
        found: String,
        commit: String,
    },
}

impl EditAt {
    pub(crate) fn prompt(depot: &str, owner: &PromptOwner) -> Self {
        EditAt::Prompt {
            depot: depot.to_string(),
            owner: owner.clone(),
        }
    }

    /// The editor over `prompt`, which `depot`'s line read for `owner`: a
    /// role file's where it is the depot's own, a prompt's elsewhere.
    pub(crate) fn over(depot: &str, owner: &PromptOwner, prompt: &LinePrompt) -> Self {
        match model::prompt_is_role_file(prompt) {
            true => EditAt::RoleFile {
                depot: depot.to_string(),
                owner: owner.clone(),
                found: prompt.found.clone(),
                commit: prompt.commit.clone(),
            },
            false => EditAt::prompt(depot, owner),
        }
    }

    pub(crate) fn depot(&self) -> &str {
        match self {
            EditAt::StageFile(at) => &at.depot,
            EditAt::Prompt { depot, .. } | EditAt::RoleFile { depot, .. } => depot,
        }
    }

    /// The stage a stage file's editor is over; none for a prompt's.
    pub(crate) fn stage(&self) -> Option<&StageAt> {
        match self {
            EditAt::StageFile(at) => Some(at),
            EditAt::Prompt { .. } | EditAt::RoleFile { .. } => None,
        }
    }

    /// Whose prompt in which depot's line an editor over a prompt stands
    /// over, whichever kind of prompt it is; none for a stage file's.
    pub(crate) fn prompt_of(&self) -> Option<(&str, &PromptOwner)> {
        match self {
            EditAt::StageFile(_) => None,
            EditAt::Prompt { depot, owner } | EditAt::RoleFile { depot, owner, .. } => {
                Some((depot, owner))
            }
        }
    }

    /// Whether a save is held to the weighty gate: the system's unlock, or
    /// the name typed back. A role file's is not: it files a bead, which
    /// changes nothing until a builder's commit of it has passed review.
    fn gated(&self) -> bool {
        !matches!(self, EditAt::RoleFile { .. })
    }

    /// What it is over, in the window's words: `the stage file of review`,
    /// `the prompt of group builders`.
    fn words(&self) -> String {
        match self {
            EditAt::StageFile(at) => format!("the stage file of {}", at.stage),
            EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                format!("the prompt of {} {}", owner.kind(), owner.name())
            }
        }
    }

    /// The review's button: what a press does to what is edited, or that it
    /// is being done.
    fn save_label(&self, sending: bool) -> &'static str {
        match (self.gated(), sending) {
            (true, false) => SAVE,
            (true, true) => "Saving…",
            (false, false) => FILE_BEAD,
            (false, true) => "Filing…",
        }
    }

    /// The name the gate takes back where this window has no unlock: the
    /// stage's, or the group's or the crew member's.
    fn typeback_name(&self) -> &str {
        match self {
            EditAt::StageFile(at) => &at.stage,
            EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => owner.name(),
        }
    }
}

/// Which half of the editor stands: the text typed, or the review of what
/// it changes, which is where the gate stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StageStep {
    Edit,
    Review,
}

/// What the review shows of a change, worked out once as the review opens:
/// the text cannot change while it stands, and a long file's diff is worth
/// more than a frame's work.
#[derive(Default)]
pub(crate) struct Reviewed {
    rows: Vec<DiffRow>,
    taken_out: usize,
    put_in: usize,
}

impl Reviewed {
    /// The change from the text the editor opened over to `proposed`.
    fn of(over: &str, proposed: &str) -> Self {
        let diff = model::line_diff(&model::line_breaks(over), proposed);
        let count = |keep: fn(&LineDiff) -> bool| diff.iter().filter(|line| keep(line)).count();
        Reviewed {
            taken_out: count(|line| matches!(line, LineDiff::Removed(_))),
            put_in: count(|line| matches!(line, LineDiff::Added(_))),
            rows: model::line_diff_rows(&diff, DIFF_CONTEXT),
        }
    }

    /// What the change is, counted: the lines taken out and put in, each only
    /// where there are any.
    fn words(&self) -> String {
        let lines = |n: usize| match n {
            1 => "1 line".to_string(),
            n => format!("{n} lines"),
        };
        match (self.taken_out, self.put_in) {
            (taken, 0) => format!("{} taken out", lines(taken)),
            (0, put) => format!("{} put in", lines(put)),
            (taken, put) => format!("{} taken out, {} put in", lines(taken), lines(put)),
        }
    }
}

/// What a prompt's editor has of one other depot's line, which it asked for
/// as it opened to say where the prompt is used.
pub(crate) enum DepotRead {
    /// The call is out.
    Reading,
    Read(Line),
    /// Why the line was not read, in the yard's words.
    Failed(String),
}

/// Where else a prompt is read, as its editor finds out as it opens: each
/// other depot of the yard (the editor's own is the model's, which a read
/// made again after a copy changes) with what became of its `Line` call.
/// Made once for an editor, so that a depot's line is read for it at no
/// other time; Cancel and another Edit make it again.
pub(crate) struct PromptReach {
    /// In the order the yard names its depots.
    pub(crate) reads: Vec<(String, DepotRead)>,
    /// "and K more" was pressed: the rest of the list stands.
    pub(crate) all: bool,
}

impl PromptReach {
    /// Whether any depot's line is still being read.
    fn reading(&self) -> bool {
        self.reads
            .iter()
            .any(|(_, read)| matches!(read, DepotRead::Reading))
    }
}

/// The editor, while one is open: over which stage file or prompt, the text
/// as the read named it when the editor opened (its digest, `none` where
/// the stage had no file, and its text) and the field the proposed text is
/// typed in. One stands at a time, whichever it is over, and one that holds
/// typed text is never dropped by another's opening.
pub(crate) struct StageEdit {
    pub(crate) at: EditAt,
    /// What the save names as the file or prompt it is written over.
    pub(crate) over_digest: String,
    pub(crate) over_text: String,
    pub(crate) field: Entity<TextareaState>,
    pub(crate) step: StageStep,
    /// The change the review shows, over the text as it stood when the
    /// review opened; empty while the text is edited.
    pub(crate) review: Reviewed,
    /// The stage's, group's or member's name typed back, where this window
    /// has no gate.
    pub(crate) typeback: Entity<InputState>,
    /// A save is on its way: no second one goes after it.
    pub(crate) sending: bool,
    /// A save after a repository copy failed: read the copied file again
    /// before offering another try, so the review and digest stand on what
    /// the yard holds now.
    pub(crate) refresh_after_copy: bool,
    /// Why the last save did not go, in the yard's words, with what was
    /// typed still in the field.
    pub(crate) said: Option<String>,
    /// Where else the prompt is read, for an editor over a prompt; none over
    /// a stage file.
    pub(crate) reach: Option<PromptReach>,
}

impl StageEdit {
    /// Whether the field holds more than the text the editor opened over.
    pub(crate) fn changed(&self, cx: &App) -> bool {
        self.field.read(cx).value() != model::line_breaks(&self.over_text)
    }
}

/// The copy of a depot's repository flows into the yard, while its
/// confirmation stands open under the top line of the flow it was asked from.
pub(crate) struct StageCopy {
    /// The flow it was asked from, and no stage: it is the flow's.
    pub(crate) at: StageAt,
    /// The depot's name typed back, where this window has no gate.
    pub(crate) typeback: Entity<InputState>,
    pub(crate) sending: bool,
    pub(crate) said: Option<String>,
}

/// What the last save left under its stage file or prompt, in words: that it
/// went and what the yard said of it. It stands while the file or prompt is
/// the one that was saved.
pub(crate) struct StageSaved {
    pub(crate) at: EditAt,
    /// The digest of the file or prompt as saved.
    pub(crate) digest: String,
    pub(crate) words: String,
    /// The yard's warning of the file saved, which the line says in warn;
    /// a prompt has none.
    pub(crate) warning: String,
    /// The bead a role file's save filed, whose id the line draws as a
    /// link: the save wrote nothing but that bead.
    pub(crate) bead: Option<String>,
}

/// A flow this window made by copying its depot's repository flows, from the
/// yard's own answer (`CopiedFlow`): the store flow it is now and the command
/// the yard names for going back to the repository's. Held for a yard that
/// sends no `shadows` on its `Line` read (yardr-449y), which says nothing of
/// a copy where nothing differs, so that the flow's top line claims the copy
/// this window saw. A read that carries `shadows` for the flow says it
/// itself, and the held answer goes (`copies_read`). It goes for good, with
/// the fallback of `model::line_source`, when no such yard is in use.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FlowCopied {
    pub(crate) depot: String,
    /// The bead type it governs, `""` for the depot's own.
    pub(crate) flow_type: String,
    /// The store flow's name.
    pub(crate) flow: String,
    pub(crate) back: String,
}

/// What the review says over its field where this window has no gate: what
/// to type and why, in the terminal's words. Where the save copies the
/// depot's flows first it is the one name for both.
pub(crate) fn typeback_stage_line(stage: &str, copies: bool) -> String {
    match copies {
        true => format!(
            "Type the stage's name, {stage}, to copy the repository flows and save this weighty change"
        ),
        false => format!("Type the stage's name, {stage}, to save this weighty change"),
    }
}

/// What the editor says where the field holds anything but the stage's
/// name: nothing was written.
pub(crate) fn typeback_stage_mismatch(stage: &str, copies: bool) -> String {
    match copies {
        true => {
            format!("the stage's name, {stage}, was not typed back, so nothing was copied or saved")
        }
        false => format!("the stage's name, {stage}, was not typed back, so nothing was saved"),
    }
}

/// The word a prompt's owner is named by where its name is typed back.
fn owner_noun(owner: &PromptOwner) -> &'static str {
    match owner {
        PromptOwner::Group(_) => "group",
        PromptOwner::Crew(_) => "crew member",
    }
}

/// What a prompt's review says over its field where this window has no gate:
/// what to type and why, in the terminal's words.
pub(crate) fn typeback_prompt_line(owner: &PromptOwner) -> String {
    format!(
        "Type the {}'s name, {}, to save this weighty change",
        owner_noun(owner),
        owner.name()
    )
}

/// What the editor says where the field holds anything but the group's or
/// the crew member's name: nothing was written.
pub(crate) fn typeback_prompt_mismatch(owner: &PromptOwner) -> String {
    format!(
        "the {}'s name, {}, was not typed back, so nothing was saved",
        owner_noun(owner),
        owner.name()
    )
}

/// What the copy says over its field where this window has no gate.
pub(crate) fn typeback_depot_line(depot: &str) -> String {
    format!("Type the depot's name, {depot}, to copy its flows into the yard")
}

/// What the copy says where the field holds anything but the depot's name.
pub(crate) fn typeback_depot_mismatch(depot: &str) -> String {
    format!("the depot's name, {depot}, was not typed back, so nothing was copied")
}

/// Where the name to type stands in a line that asks for it: between the
/// commas that every such line sets it off by.
fn typeback_name_at(line: &str, name: &str) -> Option<std::ops::Range<usize>> {
    let at = line.find(&format!(", {name}, "))? + 2;
    Some(at..at + name.len())
}

/// How a write that failed is said: a yard that refused says so in its
/// words, whole, and a call that ended with no answer says what the yard
/// does not know, never that nothing was written.
fn failed_words(verb: &str, err: &Error) -> String {
    match err {
        Error::Refused { .. } | Error::Slow { sent: false, .. } => format!("not {verb}: {err}"),
        _ => err.to_string(),
    }
}

/// How a save that copies first says the copy did not go: the yard's words,
/// and that nothing was saved, since the save waits for the copy. A copy with
/// no answer may have gone, which the yard's own words say.
fn copy_failed_words(err: &Error) -> String {
    match err {
        Error::Refused { .. } | Error::Slow { sent: false, .. } => {
            format!("not copied, so nothing was saved: {err}")
        }
        _ => format!("the copy got no answer, so the save was not sent: {err}"),
    }
}

/// How a save that followed a copy says it did not go: the copy stands, in
/// the yard's store, and the yard's words say why the save did not. A call
/// with no answer says what the yard does not know.
fn save_after_copy_failed_words(err: &Error) -> String {
    match err {
        Error::Refused { .. } | Error::Slow { sent: false, .. } => {
            format!("the flows are copied into the yard; the save did not go: {err}")
        }
        _ => format!("the flows are copied into the yard; the save got no answer: {err}"),
    }
}

/// The way back, as the line under a stage file names it, where its button
/// stands beside it.
const RESTORE_WORDS: &str = "Restore Prior Text… puts back the text it replaced.";

/// What is said of a stage file's save the yard took: that it went,
/// that the depot's flows were copied first where they were, and where the
/// yard found the file's `## Ask` broken, that it keeps it all the same.
fn saved_words(copied: bool, warning: &str) -> String {
    match (copied, warning.is_empty()) {
        (false, true) => "Saved.".to_string(),
        (false, false) => {
            format!("Saved with a broken ## Ask, which the yard keeps all the same: {warning}")
        }
        (true, true) => {
            "The depot's flows are copied into the yard, and this stage file is saved.".to_string()
        }
        (true, false) => format!(
            "The depot's flows are copied into the yard, and this stage file is saved with a broken ## Ask, which the yard keeps all the same: {warning}"
        ),
    }
}

/// The same as the line under the stage file says it, with the way back. A
/// toast has the words alone: it stands where the button does not.
fn saved_line(copied: bool, warning: &str) -> String {
    let words = saved_words(copied, warning);
    match warning.is_empty() {
        true => format!("{words} {RESTORE_WORDS}"),
        false => words,
    }
}

/// What a toast says of a save over `at`, whose `answer` is in the words that
/// the editor or the line under it has.
fn answered_words(at: &EditAt, answer: &Result<String, String>) -> String {
    let of = capital(&at.words());
    match answer {
        Err(said) if said.starts_with("not saved: ") || said.starts_with("not filed: ") => {
            format!("{of} was {said}")
        }
        Ok(said) | Err(said) => format!("{of}: {said}"),
    }
}

/// What the line under a prompt says of a save the yard took: that it went,
/// where the text it replaced is kept (`prior_path`, as the yard names it:
/// the file stays on disk), that one more Edit with that text is the way
/// back, since there is no Restore, and that a session already running
/// keeps the prompt it started with.
fn saved_prompt_words(prior_path: &str) -> String {
    match prior_path.is_empty() {
        true => "Saved. A session already running keeps the prompt it started with.".to_string(),
        false => format!(
            "Saved. The text it replaced is kept in {}; to put it back, Edit and save that text again. A session already running keeps the prompt it started with.",
            model::line_path_words(prior_path)
        ),
    }
}

/// How a prompt's save that failed is said: a yard from before the call says
/// so, with the way on and no mail in its place, and any other failure as a
/// stage file's is.
fn prompt_failed_words(err: &Error) -> String {
    match model::put_prompt_too_old(err) {
        true => model::PUT_PROMPT_TOO_OLD.to_string(),
        false => failed_words("saved", err),
    }
}

/// What the head of the list says of where a prompt's file is read: the
/// stages that read it with the depots they stand in, then the crew
/// members that read it (`Used by: 3 stages in 2 depots, 1 crew member`).
fn reach_head(uses: &PromptUses) -> String {
    let (stages, crew) = (uses.stage_count(), uses.crew.len());
    let crew = plural(crew, "", "crew member", "crew members");
    let stages = format!(
        "{} in {}",
        plural(stages, "", "stage", "stages"),
        plural(uses.depot_count(), "", "depot", "depots")
    );
    match (uses.stages.is_empty(), uses.crew.is_empty()) {
        (true, true) => "Used by: no stage and no crew member".to_string(),
        (true, false) => format!("Used by: {crew}"),
        (false, true) => format!("Used by: {stages}"),
        (false, false) => format!("Used by: {stages}, {crew}"),
    }
}

/// How many of `total` rows of the list stand: the first few, or all of them
/// once "and K more" was pressed.
fn reach_shown(total: usize, all: bool) -> usize {
    match all {
        true => total,
        false => total.min(REACH_ROWS),
    }
}

/// What the control after the first rows says: how many stand behind it.
fn reach_more(left: usize) -> String {
    format!("and {left} more")
}

/// A depot whose line could not be read, or several for one reason, named
/// with the yard's words.
fn reach_unread(depots: &str, why: &str) -> String {
    format!("{depots}: not read ({why})")
}

/// The depots whose lines could not be read, the ones the yard gave one
/// reason for together, in the order they are first named.
fn unread_together(reads: &[(String, DepotRead)]) -> Vec<(Vec<&str>, &str)> {
    let mut together: Vec<(Vec<&str>, &str)> = Vec::new();
    for (name, read) in reads {
        let DepotRead::Failed(why) = read else {
            continue;
        };
        match together.iter_mut().find(|(_, said)| said == why) {
            Some((names, _)) => names.push(name),
            None => together.push((vec![name], why)),
        }
    }
    together
}

/// Which text an editor stands over: the file or prompt as the line read it,
/// by the digest a save names.
fn over_words(at: &EditAt, digest: &str) -> String {
    let thing = match at {
        EditAt::StageFile(_) => "file",
        EditAt::Prompt { .. } | EditAt::RoleFile { .. } => "prompt",
    };
    match digest {
        "" => format!("Over the {thing} as read."),
        digest => format!(
            "Over the {thing} as read (digest {}).",
            model::line_short_digest(digest)
        ),
    }
}

impl Footplate {
    /// The editor, while it stands over the stage file `at`.
    fn stage_edit_at(&self, at: &StageAt) -> Option<&StageEdit> {
        self.stage_edit
            .as_ref()
            .filter(|edit| edit.at.stage() == Some(at))
    }

    /// The editor, while it stands over `owner`'s prompt in `depot`'s line,
    /// a role file's as well as any other's.
    pub(crate) fn prompt_edit_at(&self, depot: &str, owner: &PromptOwner) -> Option<&StageEdit> {
        self.stage_edit
            .as_ref()
            .filter(|edit| edit.at.prompt_of() == Some((depot, owner)))
    }

    /// The editor whose field is `editor`, where it is: open, or kept with
    /// the yard it was left in ([`Footplate::leave_yard`]).
    fn edit_of(&mut self, editor: gpui::EntityId) -> Option<&mut StageEdit> {
        (self.stage_edit.iter_mut())
            .chain(self.kept_edits.values_mut())
            .find(|edit| edit.field.entity_id() == editor)
    }

    /// What became of a save whose yard was left before it was answered,
    /// `answer` in the words the editor or the line under it has: the toast
    /// says it there, since the editor may not be in view once the yard is
    /// back. One the yard took leaves no editor to come back to, since what is
    /// typed in it is saved; one that did not go leaves the text. Where the
    /// depot's flows were `copied` before it, the copy may hold another text
    /// than the one read: it is read again before another try, as in the open
    /// yard.
    fn save_answered_away(
        &mut self,
        session: u64,
        editor: gpui::EntityId,
        answer: Result<String, String>,
        copied: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = self.edit_of(editor) else {
            return;
        };
        let told = answered_words(&edit.at, &answer);
        match answer {
            Ok(_) => {
                self.stage_edit
                    .take_if(|edit| edit.field.entity_id() == editor);
                (self.kept_edits).retain(|_, edit| edit.field.entity_id() != editor);
                self.done_in(session, told, cx);
            }
            Err(said) => {
                edit.sending = false;
                edit.refresh_after_copy = copied;
                edit.said = Some(said);
                self.notice_in(session, told, cx);
            }
        }
    }

    /// What the toast says of the open editor's save, answered in the open
    /// yard with `answer`, where the person does not see what became of it:
    /// they were at another yard or place meanwhile, and the editor and the
    /// line under it are not in view. None where they are. A prompt that was
    /// saved from the Yard view is said by that view, whatever page is open
    /// (`sync_group_prompt`); why one was not stands in its editor alone.
    /// Build's sheet goes with a save that went, which the panel under it says
    /// only where it is of what was saved.
    fn save_unseen(&self, answer: &Result<String, String>) -> Option<model::Notice> {
        let at = &self.stage_edit.as_ref()?.at;
        let from_yard =
            self.group_prompt_opened(at) && (answer.is_ok() || self.group_prompt_shown());
        let in_build =
            self.stands(&[Layer::BuildEditor]) && (answer.is_err() || self.build_panel_is_of(at));
        if from_yard || in_build || self.context_shows(at) {
            return None;
        }
        let told = answered_words(at, answer);
        Some(match answer {
            Ok(_) => model::Notice::done(told),
            Err(_) => model::Notice::fault(told),
        })
    }

    /// What a toast says still of a save over `at` that did not go is said no
    /// longer: it is tried again, or it is seen to have gone after all.
    fn save_unsaid(&mut self, at: &EditAt) {
        let of = capital(&at.words());
        if let Some(model) = self.model.as_mut()
            && model.notice.fault
            && (model.notice.text.strip_prefix(&of)).is_some_and(|on| on.starts_with([' ', ':']))
        {
            model.notice = model::Notice::default();
        }
    }

    /// Whether the focus is in a field of the stage file's editor or of the
    /// copy's confirmation: their keys are text, as the prompt editor's are.
    pub(crate) fn stage_field_focused(&self, window: &Window, cx: &App) -> bool {
        self.stage_edit.as_ref().is_some_and(|edit| {
            edit.field.focus_handle(cx).is_focused(window)
                || edit.typeback.focus_handle(cx).is_focused(window)
        }) || self
            .stage_copy
            .as_ref()
            .is_some_and(|copy| copy.typeback.focus_handle(cx).is_focused(window))
    }

    /// Whether the review of an edit is what the person has at hand: it is
    /// in view, its save is not on its way, and the keys are in it or in the
    /// window, not in a line typed in beside it.
    pub(crate) fn stage_review_at_hand(&self, window: &Window, cx: &App) -> bool {
        let Some(edit) = self.stage_edit.as_ref() else {
            return false;
        };
        let building = self.model.as_ref().is_some_and(model::Model::building);
        edit.step == StageStep::Review
            && !edit.sending
            && (self.focus.is_focused(window) || edit.typeback.focus_handle(cx).is_focused(window))
            && (self.group_prompt_shown()
                || (!self.sheet_open()
                    && (self.context_shows(&edit.at) || (building && self.build_editor_stands()))))
    }

    /// The flow as the line reads it now, by its name and type. None where
    /// the line is not read at the moment, or the flow is gone from it.
    fn stage_flow_read(&self, at: &StageAt) -> Option<&LineFlow> {
        self.model
            .as_ref()?
            .line_now(&at.depot)?
            .flows
            .iter()
            .find(|flow| flow.name == at.flow && flow.flow_type == at.flow_type)
    }

    /// The stage as the line reads it now, by the name and type of its
    /// flow. None where the line is not read at the moment, or the flow or
    /// the stage is gone from it.
    fn stage_read(&self, at: &StageAt) -> Option<&LineStage> {
        self.stage_flow_read(at)?
            .stages
            .iter()
            .find(|stage| stage.stage == at.stage)
    }

    /// After each read of a depot's line: an editor over a stage file whose
    /// flow is gone from it goes on to the flow of the same bead type, which
    /// governs the same beads now, and never to one of another type, which the
    /// person did not open. Whether its file is still the one that was read is
    /// the digest's to say. One whose save is on its way stays where that is
    /// written.
    pub(crate) fn stage_editor_follows(&mut self, depot: &str) {
        let Some(at) = (self.stage_edit.as_ref())
            .filter(|edit| !edit.sending)
            .and_then(|edit| edit.at.stage())
            .filter(|at| at.depot == depot && self.stage_flow_read(at).is_none())
        else {
            return;
        };
        let now = (self.model.as_ref())
            .and_then(|m| m.line_now(depot))
            .and_then(|line| line.flows.iter().find(|f| f.flow_type == at.flow_type))
            .map(|flow| flow.name.clone());
        if let Some(name) = now
            && let Some(EditAt::StageFile(at)) = self.stage_edit.as_mut().map(|edit| &mut edit.at)
        {
            at.flow = name;
        }
    }

    /// Whether the open editor has no place of its own left, as `depot`'s line
    /// is read, whose flow Build shows: the flow of its stage file is gone, or
    /// no stage has the group whose prompt it is, or the crew has no such
    /// member, or the yard no such depot as its own. Build then draws it over
    /// whichever flow it shows, held as one that moved, since nothing else
    /// would, and an editor that is not drawn can be neither copied from nor
    /// left.
    pub(crate) fn editor_unplaced(&self, depot: &str) -> bool {
        let Some(at) = self.stage_edit.as_ref().map(|edit| &edit.at) else {
            return false;
        };
        if at.depot() != depot {
            return self.depot_gone(at.depot());
        }
        let Some(line) = self.model.as_ref().and_then(|m| m.line_read_for(depot)) else {
            return false;
        };
        match (at, at.prompt_of()) {
            (EditAt::StageFile(at), _) => !(line.flows.iter())
                .any(|flow| flow.name == at.flow && flow.flow_type == at.flow_type),
            (_, Some((_, owner))) => model::line_prompt_of(line, owner).is_none(),
            _ => false,
        }
    }

    /// Whether the yard serves other depots and not `depot`: one that is
    /// taken out of it. No line of it is read any more.
    pub(crate) fn depot_gone(&self, depot: &str) -> bool {
        (self.model.as_ref()).is_some_and(|m| !m.depots().is_empty() && m.depot(depot).is_none())
    }

    /// A copy succeeded but its save did not: the copied file may have
    /// changed between the read and the write. Keep what was typed, but
    /// stand the next review over the file the yard now holds.
    pub(crate) fn stage_line_read(&mut self, depot: &str, cx: &mut Context<Self>) {
        let Some(edit) = self
            .stage_edit
            .as_ref()
            .filter(|edit| edit.refresh_after_copy && edit.at.depot() == depot)
        else {
            return;
        };
        let Some(at) = edit.at.stage().cloned() else {
            return;
        };
        let proposed = edit.field.read(cx).value().to_string();
        let Some(stage) = self.stage_read(&at) else {
            return;
        };
        let file = stage
            .stage_file
            .as_ref()
            .map(|file| (file.digest.clone(), file.text.clone(), file.warning.clone()));
        let (digest, over_text, warning) = match &file {
            Some((digest, text, warning)) => (digest.clone(), text.clone(), warning.clone()),
            None => (STAGE_FILE_NONE.to_string(), String::new(), String::new()),
        };
        if file.as_ref().is_some_and(|(_, text, _)| text == &proposed) {
            // The words of its answer said that it did not go.
            let told = self.save_unseen(&Ok(saved_words(true, &warning)));
            self.save_unsaid(&EditAt::StageFile(at.clone()));
            if let Some(told) = told {
                self.say_in(self.session, told, cx);
            }
            self.stage_edit = None;
            self.stage_saved = Some(StageSaved {
                at: EditAt::StageFile(at),
                digest,
                words: saved_line(true, &warning),
                warning,
                bead: None,
            });
            let (focus, handle) = (self.focus.clone(), self.handle);
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
            });
        } else if let Some(edit) = self.stage_edit.as_mut() {
            edit.over_digest = digest;
            edit.over_text = over_text.clone();
            if edit.step == StageStep::Review {
                edit.review = Reviewed::of(&over_text, &proposed);
            }
            edit.refresh_after_copy = false;
        }
        cx.notify();
    }

    /// A fresh read could not answer after a copied save failed. The copy
    /// itself is known to have gone, so allow another guarded save over it;
    /// the yard still checks the digest before writing.
    pub(crate) fn stage_line_failed(&mut self, depot: &str, cx: &mut Context<Self>) {
        if let Some(edit) = self.stage_edit.as_mut()
            && edit.refresh_after_copy
            && edit.at.depot() == depot
        {
            edit.refresh_after_copy = false;
            cx.notify();
        }
    }

    /// Whether a save of the stage's file copies the depot's repository
    /// flows into the yard first: its flow is a repository's, as the line
    /// reads it now.
    fn stage_copies_first(&self, at: &StageAt) -> bool {
        self.stage_flow_read(at)
            .is_some_and(|flow| model::line_stage_source(flow).copies_first())
    }

    /// Whether Save of a stage file waits: the line is being read again, and
    /// whether the save copies the depot's repository flows first goes by the
    /// flow as the yard has it now.
    fn stage_save_waits(&self, edit: &StageEdit) -> bool {
        edit.at.stage().is_some()
            && (self.model.as_ref()).is_some_and(|m| m.line_stale() && m.line_notice().is_none())
    }

    /// Whether a save over `at` copies the depot's repository flows first:
    /// a stage file's does where its flow is a repository's, a prompt's
    /// never does, since a prompt is the yard's own whatever flow reads it.
    fn edit_copies_first(&self, at: &EditAt) -> bool {
        at.stage().is_some_and(|at| self.stage_copies_first(at))
    }

    /// Whether the line as read says the file or prompt `edit` was opened
    /// over is another now, or gone. A line not read at the moment (a read
    /// is on its way) says nothing, but where its depot is gone.
    fn stage_edit_moved(&self, edit: &StageEdit) -> bool {
        let Some(line) = self
            .model
            .as_ref()
            .and_then(|m| m.line_now(edit.at.depot()))
        else {
            return self.depot_gone(edit.at.depot());
        };
        match &edit.at {
            EditAt::StageFile(at) => {
                model::line_stage_file_moved(&edit.over_digest, self.stage_read(at))
            }
            // A role file has no digest to move: the yard sends none, and
            // the bead a save files tells the builder to keep both changes
            // of a file that changed since its commit. Only a prompt gone
            // from the line holds the save.
            EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                model::line_prompt_moved(&edit.over_digest, model::line_prompt_of(line, owner))
            }
        }
    }

    /// Opens the editor over the stage file `file` as the read named it
    /// (none where the stage has no file: the editor then makes one), with
    /// the text that stands in the field and the focus in it. With
    /// `restore` the editor opens in its review over the text the file
    /// stood as before its last save. One editor stands at a time: Edit on
    /// the stage that holds it only takes the focus back, and Edit
    /// elsewhere, while the one that stands holds typed text, says to
    /// finish or cancel that one first, so that no text typed is ever
    /// dropped for another's opening.
    pub(crate) fn edit_stage_file(
        &mut self,
        at: StageAt,
        file: Option<&LineStageFile>,
        restore: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A file drawn from before the last write is no text to edit over.
        if self.line_stale() {
            return;
        }
        let (over_digest, over_text, seed) = match (file, restore) {
            (Some(file), true) => (
                file.digest.clone(),
                file.text.clone(),
                file.prior_text.clone(),
            ),
            (Some(file), false) => (file.digest.clone(), file.text.clone(), file.text.clone()),
            (None, _) => (STAGE_FILE_NONE.to_string(), String::new(), String::new()),
        };
        let at = EditAt::StageFile(at);
        self.open_editor(at, over_digest, over_text, seed, restore, window, cx);
    }

    /// Opens the editor over `owner`'s prompt in `depot`'s line, as the read
    /// named it: the text that stands in the field, the focus in it, and the
    /// prompt's digest as the digest a save is held to. Opened as the stage
    /// file's is: one editor at a time, whichever it is over. Over a depot's
    /// own role file it is the role file's editor (`EditAt::over`), whose
    /// save files a bead and holds no digest.
    pub(crate) fn edit_prompt(
        &mut self,
        depot: &str,
        owner: &PromptOwner,
        over: &LinePrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.line_stale() {
            return;
        }
        let at = EditAt::over(depot, owner, over);
        let (digest, text) = (over.digest.clone(), over.text.clone());
        self.open_editor(at, digest, text.clone(), text, false, window, cx);
    }

    /// The editor of both, opened over `at` with `seed` typed in the field
    /// and the review standing over it where the editor opens with `review`.
    #[allow(clippy::too_many_arguments)]
    fn open_editor(
        &mut self,
        at: EditAt,
        over_digest: String,
        over_text: String,
        seed: String,
        review: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self.stage_edit.as_ref() {
            if open.at == at && !review {
                window.focus(&open.field.focus_handle(cx), cx);
                return;
            }
            if open.changed(cx) || open.sending {
                // A role file is told by the commit it was read at as well,
                // which any landing in its depot changes: the same prompt is
                // the same editor still, and its bead names the commit that
                // the text was typed over.
                if !review && at.prompt_of().is_some() && open.at.prompt_of() == at.prompt_of() {
                    window.focus(&open.field.focus_handle(cx), cx);
                    return;
                }
                let words = format!(
                    "finish or cancel the open edit of {} in {} first",
                    open.at.words(),
                    open.at.depot()
                );
                return self.notice(words, cx);
            }
        }
        let seed = model::line_breaks(&seed);
        let field = cx.new(|cx| TextareaState::new(window, cx).default_value(seed.clone()));
        field.update(cx, |line, cx| {
            // The text is read from its top, not from its end.
            line.set_cursor_position(Position::new(0, 0), window, cx);
        });
        // Save is dim while there is nothing to save: the window is drawn
        // again with what is typed.
        cx.subscribe_in(&field, window, |_, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let typeback = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&typeback, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(
                event,
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                }
            ) {
                this.confirm_stage_edit(cx);
            }
        })
        .detach();
        let (step, shown) = match review {
            true => (StageStep::Review, Reviewed::of(&over_text, &seed)),
            false => (StageStep::Edit, Reviewed::default()),
        };
        // A prompt is one file wherever it is read: the other depots' lines
        // are asked for now, once, to say where. A depot's own role file is
        // that depot's alone (`model::prompt_uses`), so no other depot's line
        // can add a use of it and none is asked for.
        let reach = match &at {
            EditAt::Prompt { depot, .. } => Some(self.read_reach(depot, field.entity_id(), cx)),
            EditAt::RoleFile { .. } => Some(PromptReach {
                reads: Vec::new(),
                all: false,
            }),
            EditAt::StageFile(_) => None,
        };
        self.stage_edit = Some(StageEdit {
            at: at.clone(),
            over_digest,
            over_text,
            field,
            step,
            review: shown,
            typeback,
            sending: false,
            refresh_after_copy: false,
            said: None,
            reach,
        });
        // What the last save of this stage file left is said again where the
        // editor is cancelled: its way back is still one.
        let kept =
            (self.stage_saved.as_ref()).is_some_and(|saved| at.stage().is_some() && saved.at == at);
        if !kept {
            self.stage_saved = None;
        }
        if review {
            self.show_stage_review(&at);
        }
        self.focus_stage_step(window, cx);
        self.notice(String::new(), cx);
    }

    /// Asks the yard for the line of every depot it serves but `own`, the
    /// depot the prompt was read in, whose line the model holds, so that the
    /// editor `editor` can say where the prompt is used. One `Line` call for
    /// each depot, at once and off the window's thread; an answer lands in
    /// the editor that asked, kept with its yard or open, and nowhere if that
    /// one is gone. Made as an editor opens and at no other time: there
    /// is no polling.
    fn read_reach(&self, own: &str, editor: gpui::EntityId, cx: &mut Context<Self>) -> PromptReach {
        let depots: Vec<String> = self
            .model
            .as_ref()
            .map(|model| {
                model
                    .depots()
                    .iter()
                    .map(|depot| depot.name.clone())
                    .filter(|name| name != own)
                    .collect()
            })
            .unwrap_or_default();
        let session = self.session;
        for depot in &depots {
            let asked = depot.clone();
            self.ask_in(
                session,
                cx,
                {
                    let depot = depot.clone();
                    move |client, _| client.line(&depot)
                },
                move |this, answered, cx| {
                    let Some(reach) = this.edit_of(editor).and_then(|edit| edit.reach.as_mut())
                    else {
                        return;
                    };
                    if let Some((_, read)) = reach.reads.iter_mut().find(|(name, _)| *name == asked)
                    {
                        *read = match answered {
                            Ok(line) => DepotRead::Read(line),
                            Err(err) => DepotRead::Failed(err.to_string()),
                        };
                    }
                    cx.notify();
                },
            );
        }
        PromptReach {
            reads: depots
                .into_iter()
                .map(|depot| (depot, DepotRead::Reading))
                .collect(),
            all: false,
        }
    }

    /// "and K more": the rest of the list of where the prompt is used stands.
    fn show_reach(&mut self, cx: &mut Context<Self>) {
        if let Some(reach) = self
            .stage_edit
            .as_mut()
            .and_then(|edit| edit.reach.as_mut())
        {
            reach.all = true;
            cx.notify();
        }
    }

    /// The review is the last of the drawer's tab, with its buttons under
    /// the change: where the drawer stands on what is edited, they come
    /// into view with it. A stage file's is the drawer's on its stage; a
    /// prompt's is the stage drawer's, where it names the group, or the
    /// crew drawer's on the member.
    fn show_stage_review(&self, at: &EditAt) {
        if self.context_shows(at) {
            self.context_scroll.scroll_to_bottom();
        }
    }

    /// Puts the focus where the step is typed: in the field while the text
    /// is edited, in the stage's name where the review takes it back, and
    /// in the window otherwise (where an unlock stands, and in a role file's
    /// review, which has no gate).
    fn focus_stage_step(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_ref() else {
            return;
        };
        match (edit.step, edit.at.gated() && !self.unlock_available()) {
            (StageStep::Edit, _) => window.focus(&edit.field.focus_handle(cx), cx),
            (StageStep::Review, true) => window.focus(&edit.typeback.focus_handle(cx), cx),
            (StageStep::Review, false) => window.focus(&self.focus.clone(), cx),
        }
    }

    /// Review…: the review of what the text typed changes, over the file or
    /// prompt as it was read. Held while a save is on its way, while it has
    /// moved under the editor, and while there is nothing to save.
    pub(crate) fn review_stage_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_ref() else {
            return;
        };
        let proposed = edit.field.read(cx).value().to_string();
        if edit.sending || self.stage_edit_moved(edit) || !sendable(&edit.over_text, &proposed) {
            return;
        }
        let (at, review) = (edit.at.clone(), Reviewed::of(&edit.over_text, &proposed));
        if let Some(edit) = self.stage_edit.as_mut() {
            edit.step = StageStep::Review;
            edit.review = review;
            edit.said = None;
        }
        self.show_stage_review(&at);
        self.focus_stage_step(window, cx);
        cx.notify();
    }

    /// Back to Edit: the review left for the field, with what was typed.
    pub(crate) fn back_to_stage_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.stage_edit.as_mut() {
            if edit.sending {
                return;
            }
            edit.step = StageStep::Edit;
            edit.review = Reviewed::default();
            edit.said = None;
        }
        self.focus_stage_step(window, cx);
        cx.notify();
    }

    /// Shuts the editor, and what was typed in it goes with it. A save
    /// that is on its way cannot be recalled: the editor stays while it is
    /// sending, so its guard keeps another confirm from writing again.
    pub(crate) fn cancel_stage_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage_edit.as_ref().is_some_and(|edit| edit.sending) {
            return;
        }
        if self.stage_edit.take().is_some() {
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// Save: writes the text typed over the file or prompt the
    /// editor was opened over, once, through the weighty gate. Held while a
    /// save is on its way, while the yard is reconnecting (nothing is
    /// queued, so a write sent as the connection broke cannot go twice),
    /// while the file or prompt has moved under the editor, and while there
    /// is nothing to save. Where the system offers no unlock the stage's,
    /// group's or crew member's name is typed back first, and anything else
    /// sends nothing. A save the yard took closes the editor and reads the
    /// line again; one it refused, or that got no answer, leaves the editor
    /// with the text and the yard's words. On a repository flow the one
    /// gate is for two writes: the copy of the depot's repository flows
    /// first, then the save over the copy (`copy_then_put_in`). A depot's own
    /// role file passes no gate and has no name to type back: its save files
    /// a bead, which changes nothing until a builder's commit of it has passed
    /// review (`file_role_file_in`).
    pub(crate) fn confirm_stage_edit(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting() {
            return;
        }
        if let Some(depot) = self
            .stage_copy
            .as_ref()
            .filter(|copy| copy.sending)
            .and_then(|copy| {
                self.stage_edit
                    .as_ref()
                    .filter(|edit| edit.at.stage().is_some_and(|at| at.depot == copy.at.depot))
                    .map(|_| copy.at.depot.clone())
            })
        {
            if let Some(edit) = self.stage_edit.as_mut() {
                edit.said = Some(format!(
                    "wait for the repository flow copy in {depot} to finish before saving this stage file"
                ));
            }
            return cx.notify();
        }
        let Some(edit) = self.stage_edit.as_ref() else {
            return;
        };
        let proposed = edit.field.read(cx).value().to_string();
        if edit.step != StageStep::Review
            || edit.sending
            || edit.refresh_after_copy
            || self.stage_edit_moved(edit)
            || self.stage_save_waits(edit)
            || !sendable(&edit.over_text, &proposed)
        {
            return;
        }
        let copies = self.edit_copies_first(&edit.at);
        let gated = edit.at.gated();
        let typed_back = gated && !self.unlock_available();
        if typed_back && edit.typeback.read(cx).value().trim() != edit.at.typeback_name() {
            let said = match &edit.at {
                EditAt::StageFile(at) => typeback_stage_mismatch(&at.stage, copies),
                EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                    typeback_prompt_mismatch(owner)
                }
            };
            if let Some(edit) = self.stage_edit.as_mut() {
                edit.said = Some(said);
            }
            return cx.notify();
        }
        let (at, over_digest) = (edit.at.clone(), edit.over_digest.clone());
        let (editor, typeback) = (edit.field.entity_id(), edit.typeback.clone());
        self.save_unsaid(&at);
        if let Some(edit) = self.stage_edit.as_mut() {
            edit.sending = true;
            edit.said = None;
        }
        cx.notify();
        let session = self.session;
        let reason = match &at {
            EditAt::StageFile(at) => match copies {
                true => unlock::copy_and_save_reason(&at.stage, &at.depot, &self.yard),
                false => unlock::stage_file_reason(&at.stage, &self.yard),
            },
            EditAt::Prompt { owner, .. } => {
                unlock::prompt_reason(owner.kind(), owner.name(), &self.yard)
            }
            // No gate stands before a role file's save: none is worded.
            EditAt::RoleFile { .. } => String::new(),
        };
        let go = move |this: &mut Self, session: u64, cx: &mut Context<Self>| match at {
            EditAt::StageFile(at) => match copies {
                true => this.copy_then_put_in(session, at, over_digest, proposed, editor, cx),
                false => {
                    this.put_stage_file_in(session, at, over_digest, proposed, editor, false, cx)
                }
            },
            EditAt::Prompt { depot, owner } => {
                this.put_prompt_in(session, depot, owner, over_digest, proposed, editor, cx)
            }
            EditAt::RoleFile {
                depot,
                owner,
                found,
                commit,
            } => this.file_role_file_in(session, depot, owner, found, commit, proposed, editor, cx),
        };
        match (gated, typed_back) {
            // A bead is filed with no gate: the builder's commit passes
            // review before any text applies.
            (false, _) => go(self, session, cx),
            // The name is used up: each weighty change asks again, as the
            // system's unlock does.
            (true, true) => {
                set_input_value(self.handle, &typeback, String::new(), cx);
                go(self, session, cx);
            }
            // The system's unlock first: its cancel sends nothing, and the
            // review stands as it was for another try.
            (true, false) => self.unlock_then(session, None, reason, cx, go, move |this, _, cx| {
                if let Some(edit) = this.edit_of(editor) {
                    edit.sending = false;
                }
                cx.notify();
            }),
        }
    }

    /// The first save on a repository flow, after its one gate: the copy of
    /// the depot's repository flows (`CopyRepoFlows`, `weighed`), then, on the
    /// flow the yard says it made of this one, the save (`PutStageFile`,
    /// `weighed`) over the digest the editor read, which the copy leaves as
    /// it was since it carries the repository's text. The copy that went is
    /// followed (`follow_copy`) whatever the save does, so that a save the
    /// yard refuses leaves the editor open on the copy with the text typed
    /// and the yard's words, and Review… over it is a plain save. A copy that
    /// did not go writes nothing, and the editor stays over the repository's
    /// flow with the text.
    #[allow(clippy::too_many_arguments)]
    fn copy_then_put_in(
        &mut self,
        session: u64,
        at: StageAt,
        over_digest: String,
        proposed: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        let depot = at.depot.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| client.copy_repo_flows(&depot, me, true),
            move |this, copied, cx| {
                // The yard was left meanwhile: the save goes on over the copy
                // all the same, and the editor kept there stands on it.
                if this.session != session {
                    let made = copied.as_ref().map(|copied| {
                        (copied.flows.iter())
                            .find(|made| made.flow_type == at.flow_type)
                            .map(|made| made.flow.clone())
                    });
                    let refused = match made {
                        Ok(Some(flow)) => {
                            if let Some(edit) = this.edit_of(editor)
                                && let EditAt::StageFile(at) = &mut edit.at
                            {
                                at.flow = flow.clone();
                            }
                            let now = StageAt { flow, ..at };
                            return this.put_stage_file_in(
                                session,
                                now,
                                over_digest,
                                proposed,
                                editor,
                                true,
                                cx,
                            );
                        }
                        Ok(None) => COPIED_WITHOUT_IT.to_string(),
                        Err(err) => copy_failed_words(err),
                    };
                    return this.save_answered_away(session, editor, Err(refused), false, cx);
                }
                let mine = |this: &Self| {
                    this.stage_edit
                        .as_ref()
                        .is_some_and(|edit| edit.field.entity_id() == editor)
                };
                let stopped = |this: &mut Self, said: String, cx: &mut Context<Self>| {
                    let answer = Err(said.clone());
                    if let Some(notice) = this.save_unseen(&answer) {
                        this.say_in(session, notice, cx);
                    }
                    if mine(this)
                        && let Some(edit) = this.stage_edit.as_mut()
                    {
                        edit.sending = false;
                        edit.said = Some(said);
                    }
                    cx.notify();
                };
                match copied {
                    Err(err) => stopped(this, copy_failed_words(&err), cx),
                    Ok(copied) => match this.follow_copy(session, &at, &copied, cx) {
                        Some(now) => this.put_stage_file_in(
                            session,
                            now,
                            over_digest,
                            proposed,
                            editor,
                            true,
                            cx,
                        ),
                        // The yard copied what it holds of the repository's,
                        // and none of it governs this bead type: the editor
                        // has nowhere to save over.
                        None => stopped(this, COPIED_WITHOUT_IT.to_string(), cx),
                    },
                }
            },
        );
    }

    /// Writes the file: the call is `PutStageFile` with the gate passed
    /// (`weighed`), over the digest the editor read it at. What the yard
    /// answers is the file as it now stands, with its warning where its
    /// `## Ask` is broken: the save went all the same. `copied` is whether
    /// the depot's flows were copied just before, which the words of the
    /// save and of a refusal of it say.
    #[allow(clippy::too_many_arguments)]
    fn put_stage_file_in(
        &mut self,
        session: u64,
        at: StageAt,
        over_digest: String,
        proposed: String,
        editor: gpui::EntityId,
        copied: bool,
        cx: &mut Context<Self>,
    ) {
        let (flow, stage) = (at.flow.clone(), at.stage.clone());
        self.ask_in(
            session,
            cx,
            move |client, me| {
                client.put_stage_file(&flow, &stage, &proposed, &over_digest, me, true)
            },
            move |this, saved, cx| {
                let answer = match &saved {
                    Ok(file) => Ok(saved_words(copied, &file.warning)),
                    Err(err) if copied => Err(save_after_copy_failed_words(err)),
                    Err(err) => Err(failed_words("saved", err)),
                };
                // A yard that is not open any more is told of it in its toast.
                if this.session != session {
                    return this.save_answered_away(session, editor, answer, copied, cx);
                }
                if let Some(notice) = this.save_unseen(&answer) {
                    this.say_in(session, notice, cx);
                }
                let mine = |this: &Self| {
                    this.stage_edit
                        .as_ref()
                        .is_some_and(|edit| edit.field.entity_id() == editor)
                };
                match saved {
                    Ok(file) => {
                        if mine(this) {
                            this.stage_edit = None;
                            // The field held the focus and is not drawn any
                            // more: esc is the window's.
                            let (focus, handle) = (this.focus.clone(), this.handle);
                            cx.defer(move |cx| {
                                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                            });
                        }
                        this.stage_saved = Some(StageSaved {
                            digest: file.digest,
                            words: saved_line(copied, &file.warning),
                            warning: file.warning,
                            at: EditAt::StageFile(at.clone()),
                            bead: None,
                        });
                        // The line as the yard holds it now: the file, its
                        // digest, the text it replaced and its warning.
                        this.change_in(session, cx, |m| m.reread_line(&at.depot));
                    }
                    Err(_) => {
                        if mine(this)
                            && let Some(edit) = this.stage_edit.as_mut()
                        {
                            edit.sending = false;
                            edit.said = answer.err();
                            edit.refresh_after_copy = copied;
                        }
                        if copied {
                            let depot = at.depot.clone();
                            this.change_in(session, cx, |m| m.reread_line(&depot));
                        }
                        cx.notify();
                    }
                }
            },
        );
    }

    /// Writes the prompt: the call is `PutPrompt` with the gate passed
    /// (`weighed`), over the digest the editor read it at. What the yard
    /// answers is the prompt as it now stands, with the file it kept the old
    /// text in: the save went, and the line says where that text is. One it
    /// refuses, a yard that has no such call among them, leaves the editor
    /// open with the text and the yard's words.
    #[allow(clippy::too_many_arguments)]
    fn put_prompt_in(
        &mut self,
        session: u64,
        depot: String,
        owner: PromptOwner,
        over_digest: String,
        proposed: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        let call_owner = owner.clone();
        // A group's prompt is read for a depot, a crew member's for none: the
        // depot goes with the call for the first alone.
        let call_depot = match &owner {
            PromptOwner::Group(_) => depot.clone(),
            PromptOwner::Crew(_) => String::new(),
        };
        self.ask_in(
            session,
            cx,
            move |client, me| {
                let (group, crew) = match &call_owner {
                    PromptOwner::Group(name) => (name.as_str(), ""),
                    PromptOwner::Crew(name) => ("", name.as_str()),
                };
                client.put_prompt(&call_depot, group, crew, &proposed, &over_digest, me, true)
            },
            move |this, saved, cx| {
                let answer = match &saved {
                    Ok(prompt) => Ok(saved_prompt_words(&prompt.prior_path)),
                    Err(err) => Err(prompt_failed_words(err)),
                };
                // A yard that is not open any more is told of it in its toast.
                if this.session != session {
                    return this.save_answered_away(session, editor, answer, false, cx);
                }
                if let Some(notice) = this.save_unseen(&answer) {
                    this.say_in(session, notice, cx);
                }
                let mine = |this: &Self| {
                    this.stage_edit
                        .as_ref()
                        .is_some_and(|edit| edit.field.entity_id() == editor)
                };
                match saved {
                    Ok(prompt) => {
                        if mine(this) {
                            this.stage_edit = None;
                            // The field held the focus and is not drawn any
                            // more: esc is the window's.
                            let (focus, handle) = (this.focus.clone(), this.handle);
                            cx.defer(move |cx| {
                                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                            });
                        }
                        this.stage_saved = Some(StageSaved {
                            at: EditAt::Prompt {
                                depot: depot.clone(),
                                owner,
                            },
                            digest: prompt.digest,
                            words: saved_prompt_words(&prompt.prior_path),
                            warning: String::new(),
                            bead: None,
                        });
                        // The line as the yard holds it now: the prompt, its
                        // digest and the file it is read from.
                        this.change_in(session, cx, |m| m.reread_line(&depot));
                    }
                    Err(_) => {
                        if mine(this)
                            && let Some(edit) = this.stage_edit.as_mut()
                        {
                            edit.sending = false;
                            edit.said = answer.err();
                        }
                        cx.notify();
                    }
                }
            },
        );
    }

    /// Files the bead that carries a depot's own role file's new text: the
    /// call is `FileBead` in the depot, titled by the file's path and bodied
    /// as `model::role_file_body` says, for a builder to commit; nothing is
    /// written to the yard's prompt, which the yard would refuse. The yard
    /// answers the bead filed: the editor closes, the prompt keeps the text
    /// the line read, which is the text in force, and the line under it
    /// says which bead was filed and that the new text applies once it
    /// lands. The line is not read again, since nothing the yard holds of
    /// the prompt changed. One the yard refuses, or that got no answer (which
    /// may have filed it, as the words say), leaves the editor open with the
    /// text and the yard's words.
    #[allow(clippy::too_many_arguments)]
    fn file_role_file_in(
        &mut self,
        session: u64,
        depot: String,
        owner: PromptOwner,
        found: String,
        commit: String,
        proposed: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        let title = model::role_file_title(&found);
        let body = model::role_file_body(&found, &commit, &proposed);
        let project = depot.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| client.file_bead(&title, &body, &project, me),
            move |this, filed, cx| {
                let answer = match &filed {
                    Ok(bead) => Ok(filed_words(&bead.id, &depot)),
                    Err(err) => Err(failed_words("filed", err)),
                };
                // A yard that is not open any more is told of it in its toast.
                if this.session != session {
                    return this.save_answered_away(session, editor, answer, false, cx);
                }
                if let Some(notice) = this.save_unseen(&answer) {
                    this.say_in(session, notice, cx);
                }
                let mine = |this: &Self| {
                    this.stage_edit
                        .as_ref()
                        .is_some_and(|edit| edit.field.entity_id() == editor)
                };
                match filed {
                    Ok(bead) => {
                        if mine(this) {
                            this.stage_edit = None;
                            // The field held the focus and is not drawn any
                            // more: esc is the window's.
                            let (focus, handle) = (this.focus.clone(), this.handle);
                            cx.defer(move |cx| {
                                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                            });
                        }
                        this.stage_saved = Some(StageSaved {
                            words: filed_words(&bead.id, &depot),
                            at: EditAt::RoleFile {
                                depot,
                                owner,
                                found,
                                commit,
                            },
                            digest: String::new(),
                            warning: String::new(),
                            bead: Some(bead.id),
                        });
                    }
                    Err(_) => {
                        if mine(this)
                            && let Some(edit) = this.stage_edit.as_mut()
                        {
                            edit.sending = false;
                            edit.said = answer.err();
                        }
                    }
                }
                cx.notify();
            },
        );
    }

    /// Copy Flows into Yard…: opens the confirmation of copying the depot's
    /// repository flows, under the top line of the flow it was asked from.
    /// One stands at a time.
    pub(crate) fn ask_copy_flow(
        &mut self,
        at: StageAt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.stage_copy.as_ref().is_some_and(|copy| copy.sending) {
            return;
        }
        let typeback = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&typeback, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(
                event,
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                }
            ) {
                this.confirm_copy_flow(cx);
            }
        })
        .detach();
        if !self.unlock_available() {
            window.focus(&typeback.focus_handle(cx), cx);
        }
        self.stage_copy = Some(StageCopy {
            at,
            typeback,
            sending: false,
            said: None,
        });
        self.stage_saved = None;
        cx.notify();
    }

    /// Cancel: the confirmation shut, and nothing copied. A copy that is
    /// on its way cannot be recalled.
    pub(crate) fn cancel_copy_flow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage_copy.as_ref().is_some_and(|copy| copy.sending) {
            return;
        }
        if self.stage_copy.take().is_some() {
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// Copy Flows: the depot's repository flows copied into the yard's
    /// store, once, through the weighty gate, with the depot's name typed
    /// back first where the system offers no unlock. A copy the yard made
    /// moves the drawer and Build to the store flow it made of the flow
    /// they stood on, and reads the line again, so that its stages edit in
    /// place; one it refused leaves the confirmation with the yard's words.
    pub(crate) fn confirm_copy_flow(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting() {
            return;
        }
        let Some(copy) = self.stage_copy.as_ref() else {
            return;
        };
        if copy.sending {
            return;
        }
        let busy_stage = self
            .stage_edit
            .as_ref()
            .filter(|edit| edit.sending)
            .and_then(|edit| edit.at.stage())
            .filter(|at| at.depot == copy.at.depot)
            .map(|at| at.stage.clone());
        if let Some(stage) = busy_stage {
            if let Some(copy) = self.stage_copy.as_mut() {
                copy.said = Some(format!(
                    "wait for the stage file save of {stage} in {} to finish before copying repository flows",
                    copy.at.depot
                ));
            }
            return cx.notify();
        }
        let typed_back = !self.unlock_available();
        if typed_back && copy.typeback.read(cx).value().trim() != copy.at.depot {
            let said = typeback_depot_mismatch(&copy.at.depot);
            if let Some(copy) = self.stage_copy.as_mut() {
                copy.said = Some(said);
            }
            return cx.notify();
        }
        let (at, typeback) = (copy.at.clone(), copy.typeback.clone());
        if let Some(copy) = self.stage_copy.as_mut() {
            copy.sending = true;
            copy.said = None;
        }
        cx.notify();
        let session = self.session;
        let reason = unlock::copy_flows_reason(&at.depot, &self.yard);
        let go = move |this: &mut Self, session: u64, cx: &mut Context<Self>| {
            this.copy_repo_flows_in(session, at, cx)
        };
        match typed_back {
            true => {
                set_input_value(self.handle, &typeback, String::new(), cx);
                go(self, session, cx);
            }
            false => self.unlock_then(session, None, reason, cx, go, |this, session, cx| {
                if session == this.session
                    && let Some(copy) = this.stage_copy.as_mut()
                {
                    copy.sending = false;
                }
                cx.notify();
            }),
        }
    }

    /// Copies the flows: the call is `CopyRepoFlows` with the gate passed
    /// (`weighed`). The yard answers each flow it copied by the bead type it
    /// governs and the store flow it is now, which the window follows
    /// (`follow_copy`).
    fn copy_repo_flows_in(&mut self, session: u64, at: StageAt, cx: &mut Context<Self>) {
        let depot = at.depot.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| client.copy_repo_flows(&depot, me, true),
            move |this, copied, cx| {
                if this.session != session {
                    return;
                }
                match copied {
                    Ok(copied) => {
                        let mut copy = this.stage_copy.take();
                        // An answer with no flow in it copied nothing: the
                        // confirmation says so and stands.
                        if copied.flows.is_empty() {
                            if let Some(copy) = copy.as_mut() {
                                copy.sending = false;
                                copy.said =
                                    Some("The yard had no repository flows to copy.".into());
                            }
                            this.stage_copy = copy;
                            return cx.notify();
                        }
                        this.follow_copy(session, &at, &copied, cx);
                    }
                    Err(err) => {
                        if let Some(copy) = this.stage_copy.as_mut() {
                            copy.sending = false;
                            copy.said = Some(failed_words("copied", &err));
                        }
                        cx.notify();
                    }
                }
            },
        );
    }

    /// What the line read says of the copies this window holds, which it
    /// asks after every read: a held answer goes once the read carries
    /// `shadows` for its flow, since the read says the copy itself, with the
    /// file and the source as well. What stays is a copy that no read says,
    /// a yard that sends no `shadows` (yardr-449y).
    pub(crate) fn copies_read(&mut self, depot: &str) {
        let Some(line) = self.model.as_ref().and_then(|model| model.line_now(depot)) else {
            return;
        };
        self.flows_copied.retain(|held| {
            held.depot != depot
                || !line.flows.iter().any(|flow| {
                    flow.name == held.flow
                        && flow.flow_type == held.flow_type
                        && flow.shadows.is_some()
                })
        });
    }

    /// What a copy the yard made changes in the window, for the flow `at`
    /// stood on and the others: the store flow each repository flow became
    /// is held for its top line, with the command that goes back, for a yard
    /// whose read will not say the copy (yardr-449y, `copies_read`), and the
    /// picks follow the flow of the same bead type to its copy, since the
    /// copy renames it: the drawer's, Build's and its pane's, and an editor
    /// open over a repository flow of the depot, which stays open over the
    /// copy with its text (the copy carries the repository's, so its digest
    /// holds). The line is read again to show the copy. Gives the stage as
    /// it stands on the copy, none where the yard made none of `at`'s bead
    /// type.
    fn follow_copy(
        &mut self,
        session: u64,
        at: &StageAt,
        copied: &CopiedFlows,
        cx: &mut Context<Self>,
    ) -> Option<StageAt> {
        // An editor over the flow the person stood on, or over another flow
        // of the depot that the line does not read as the yard's own, follows
        // it to its copy. The yard tells of each flow it copied before it
        // answers, so the line may have been read again already, without the
        // old name.
        let own = |edit: &StageAt| {
            (self
                .model
                .as_ref()
                .and_then(|m| m.line_read_for(&edit.depot)))
            .is_some_and(|line| {
                line.flows.iter().any(|flow| {
                    flow.name == edit.flow
                        && flow.flow_type == edit.flow_type
                        && !model::line_stage_source(flow).copies_first()
                })
            })
        };
        let editing = self
            .stage_edit
            .as_ref()
            .and_then(|edit| edit.at.stage().cloned())
            .filter(|edit| {
                edit.depot == at.depot
                    && ((edit.flow == at.flow && edit.flow_type == at.flow_type) || !own(edit))
            });
        for made in &copied.flows {
            let held = FlowCopied {
                depot: at.depot.clone(),
                flow_type: made.flow_type.clone(),
                flow: made.flow.clone(),
                back: made.back.clone(),
            };
            match self.flows_copied.iter_mut().find(|had| {
                (&had.depot, &had.flow_type, &had.flow)
                    == (&held.depot, &held.flow_type, &held.flow)
            }) {
                Some(had) => *had = held,
                None => self.flows_copied.push(held),
            }
            if let Some(edit) = self.stage_edit.as_mut()
                && let EditAt::StageFile(at) = &mut edit.at
                && editing
                    .as_ref()
                    .is_some_and(|was| *at == *was && was.flow_type == made.flow_type)
            {
                at.flow = made.flow.clone();
            }
        }
        // The flow the person stood on is now the store flow of the same
        // bead type: the drawer follows it.
        let made = copied
            .flows
            .iter()
            .find(|made| made.flow_type == at.flow_type);
        let mut now = at.clone();
        if let Some(made) = made {
            now.flow = made.flow.clone();
            if let Some(open) = self.context.as_mut()
                && let model::ContextSubject::Stage {
                    depot,
                    flow,
                    flow_type,
                    ..
                } = &mut open.subject
                && *depot == at.depot
                && *flow_type == at.flow_type
                && *flow == at.flow
            {
                *flow = made.flow.clone();
            }
        }
        let (depot, flow_type, from, to) = (
            at.depot.clone(),
            at.flow_type.clone(),
            at.flow.clone(),
            now.flow.clone(),
        );
        // Build's pick and pane follow it as well.
        if let Some(pick) = self.build_pick.as_mut()
            && pick.depot == depot
            && pick.flow_type == flow_type
            && pick.flow == from
        {
            pick.flow = to.clone();
        }
        self.change_in(session, cx, move |m| {
            m.rename_context_flow(&depot, &flow_type, &from, &to);
            m.rename_selected_flow(&depot, &flow_type, &from, &to);
            m.rename_line_flow(&depot, &flow_type, &from, &to);
            m.reread_line(&depot)
        });
        made.map(|_| now)
    }

    /// One control of a stage file's section: a small button the test finds
    /// by `selector`.
    fn stage_control(
        selector: String,
        text: &str,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Button {
        ui::button_bezel(selector, text.to_string()).on_click(click)
    }

    /// A line of the section's words, in the size of a pane's text.
    fn stage_words(words: impl IntoElement, selector: String, color: gpui::Rgba) -> Div {
        div()
            .debug_selector(move || selector.clone())
            .text_size(rems(TYPE_BODY))
            .text_color(color)
            .child(words)
    }

    /// What went wrong, whole and as it was said, behind the mark of a fault.
    fn stage_fault(words: String, selector: String, palette: Palette) -> Div {
        div()
            .flex()
            .items_start()
            .gap_2()
            .child(
                div()
                    .h(select::line_of(TYPE_BODY))
                    .flex_none()
                    .flex()
                    .items_center()
                    .child(ui::status_mark(
                        ui::MarkShape::Triangle,
                        palette.warn,
                        palette,
                    )),
            )
            .child(
                Self::stage_words(words, selector, palette.warn)
                    .flex_1()
                    .min_w_0(),
            )
    }

    /// A file or a command on the `code` ground, in the code face, as a path
    /// stands on Build's sheet.
    fn code_chip(text: String, selector: String, palette: Palette, cx: &mut Context<Self>) -> Div {
        let mut chip = div()
            .debug_selector(move || selector.clone())
            .flex_none()
            .px(px(6.))
            .rounded(px(RADIUS_CONTROL))
            .bg(palette.code)
            .text_color(palette.text)
            .text_size(rems(TYPE_CODE))
            .child(text);
        if let Some(mono) = select::mono(cx) {
            chip = chip.font_family(mono);
        }
        chip
    }

    /// What a stage's file section says and offers, whole: the yard's warning
    /// of its `## Ask`, where it has one, in warn; where the yard says the
    /// store flow differs from the repository's, a line saying so; the
    /// controls — Edit…, or Add Stage File… where none stands, on every flow
    /// whose source the window knows (a repository's too: its first save
    /// copies the depot's flows, which the review says), and Restore Prior
    /// Text… where the yard kept the text before the last save; and what the
    /// last save left. Where the flow's stage files come from is not said
    /// here: it is said once, on the flow's top line (`flow_source_line`).
    /// `selector` is where the section's parts are found. The context drawer and Build
    /// draw it, each over its own head and text.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stage_file_source(
        &self,
        at: &StageAt,
        flow: &LineFlow,
        stage: &LineStage,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (warning, rest) = self.stage_file_parts(at, flow, stage, selector, true, palette, cx);
        let section: Vec<AnyElement> = warning.into_iter().chain(rest).collect();
        (!section.is_empty()).then(|| div().flex().flex_col().gap_2().children(section))
    }

    /// The section's parts: the warning, which has its place first, and the
    /// rest in the order they stand. Where `open` is false the rest is left
    /// out, and with it the line of a save, which could have said the
    /// warning in its stead.
    #[allow(clippy::too_many_arguments)]
    fn stage_file_parts(
        &self,
        at: &StageAt,
        flow: &LineFlow,
        stage: &LineStage,
        selector: &str,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Vec<AnyElement>) {
        let source = model::line_stage_source(flow);
        let file = stage.stage_file.as_ref();
        let saved = self.stage_saved_at(at, stage);
        // The warning right under the head, unless the line of the save
        // that was just made says it already, and stands where it is read.
        let mut warning = None;
        if let Some(file) = file
            && !file.warning.is_empty()
            && !(open && saved.is_some_and(|saved| saved.warning == file.warning))
        {
            warning = Some(
                Self::stage_fault(file.warning.clone(), format!("{selector} warning"), palette)
                    .into_any_element(),
            );
        }
        if !open {
            return (warning, Vec::new());
        }
        let mut section: Vec<AnyElement> = Vec::new();
        // In the pane's own text and not in warn: a difference is no error,
        // and the line offers nothing to do about it here.
        if let Some(words) = model::line_drift_words(flow, stage) {
            section.push(
                Self::stage_words(words, format!("{selector} drift"), palette.text)
                    .into_any_element(),
            );
        }
        let editing = self.stage_edit_at(at).is_some();
        if source.editable() && !editing {
            let mut controls = div().flex().flex_row().flex_wrap().gap_2();
            let held = self.line_stale();
            let (opens, shown) = (at.clone(), file.cloned());
            match file {
                Some(_) => {
                    controls = controls.child(
                        Self::stage_control(
                            format!("{selector} edit"),
                            "Edit…",
                            cx.listener(move |this, _, window, cx| {
                                this.edit_stage_file(
                                    opens.clone(),
                                    shown.as_ref(),
                                    false,
                                    window,
                                    cx,
                                )
                            }),
                        )
                        .disabled(held),
                    );
                }
                None => {
                    controls = controls.child(
                        Self::stage_control(
                            format!("{selector} add"),
                            "Add Stage File…",
                            cx.listener(move |this, _, window, cx| {
                                this.edit_stage_file(opens.clone(), None, false, window, cx)
                            }),
                        )
                        .disabled(held),
                    );
                }
            }
            if let Some(file) = file
                && !file.prior_text.is_empty()
                && file.prior_text != file.text
            {
                let (opens, shown) = (at.clone(), file.clone());
                controls = controls.child(
                    Self::stage_control(
                        format!("{selector} restore"),
                        RESTORE,
                        cx.listener(move |this, _, window, cx| {
                            this.edit_stage_file(opens.clone(), Some(&shown), true, window, cx)
                        }),
                    )
                    .disabled(held),
                );
            }
            section.push(controls.into_any_element());
        }
        section.extend(self.stage_file_saved(at, stage, selector, palette));
        (warning, section)
    }

    /// The last save, while the stage's file is the one it saved and no editor
    /// stands over it.
    fn stage_saved_at(&self, at: &StageAt, stage: &LineStage) -> Option<&StageSaved> {
        self.stage_saved.as_ref().filter(|saved| {
            saved.at.stage() == Some(at)
                && self.stage_edit_at(at).is_none()
                && (stage.stage_file.as_ref()).is_some_and(|file| file.digest == saved.digest)
        })
    }

    /// What the last save left, in a line under the file it saved: in the
    /// drawer's section, and under Build's read of the file.
    pub(crate) fn stage_file_saved(
        &self,
        at: &StageAt,
        stage: &LineStage,
        selector: &str,
        palette: Palette,
    ) -> Option<AnyElement> {
        let saved = self.stage_saved_at(at, stage)?;
        let (words, at) = (saved.words.clone(), format!("{selector} saved"));
        Some(match saved.warning.is_empty() {
            true => Self::stage_words(words, at, palette.faint).into_any_element(),
            false => Self::stage_fault(words, at, palette).into_any_element(),
        })
    }

    /// The top line of a flow: where its stage files come from, in a few
    /// words, said once for the flow (`model::line_source`), drawn in
    /// Build's head with the flow's name. A repository's flow has Copy Flows
    /// into Yard… beside it, which opens the copy's confirmation under the line; a store flow
    /// that the read says stands in front of a repository file says it is a
    /// copy of it, with the source and the command the yard names for going
    /// back, whichever window made the copy. A yard that sends no `shadows`
    /// (yardr-449y) is told by the copy this window made, held in
    /// `flows_copied`. `selector` names its parts for a test. None where
    /// nothing is claimed of the flow's source.
    pub(crate) fn flow_source_line(
        &self,
        depot: &str,
        flow: &LineFlow,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let copied = self
            .flows_copied
            .iter()
            .find(|held| {
                held.depot == depot && held.flow == flow.name && held.flow_type == flow.flow_type
            })
            .map(|held| held.back.as_str());
        let said = model::line_source(flow, depot, copied)?;
        let source = model::line_stage_source(flow);
        let at = StageAt::of(depot, flow, "");
        let copying = self.stage_copy.as_ref().filter(|copy| copy.at == at);
        let mut line = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(
                Self::stage_words(said.words, format!("{selector} words"), palette.faint)
                    .text_size(rems(TYPE_META)),
            );
        // The repository file a copy stands in front of and the yard's command
        // for going back stay as a person types them: in the code face, as a
        // path is on Build's sheet, with the words after the file between.
        if let Some(file) = said.file {
            line = line.child(Self::code_chip(
                file,
                format!("{selector} file"),
                palette,
                cx,
            ));
        }
        if !said.then.is_empty() {
            line = line.child(
                Self::stage_words(said.then, format!("{selector} then"), palette.faint)
                    .text_size(rems(TYPE_META)),
            );
        }
        if let Some(back) = said.back {
            line = line.child(Self::code_chip(
                back,
                format!("{selector} back"),
                palette,
                cx,
            ));
        }
        if source.copies_first() && copying.is_none() {
            line = line.child(Self::stage_control(
                format!("{selector} copy"),
                "Copy Flows Into Yard…",
                cx.listener(move |this, _, win, cx| this.ask_copy_flow(at.clone(), win, cx)),
            ));
        }
        let mut block = div().flex().flex_col().gap_2().child(line);
        if let Some(copy) = copying {
            block = block.child(self.stage_copy_block(copy, selector, palette, cx));
        }
        Some(block)
    }

    /// The confirmation of Copy Flows into Yard…: what moves, what the yard
    /// does not do, the weighty line, the depot's name to type back where
    /// no unlock is offered, why the last try did not go, and Cancel and
    /// Copy Flows.
    fn stage_copy_block(
        &self,
        copy: &StageCopy,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let selector = format!("{selector} copy");
        let mut block = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(Self::stage_words(
                COPY_WORDS,
                format!("{selector} words"),
                palette.faint,
            ))
            .child(Self::stage_weight(
                model::weight_line("code", COPY_WEIGHT),
                format!("{selector} weight"),
                palette,
            ));
        if !self.unlock_available() {
            block = block.child(self.stage_typeback(
                &copy.typeback,
                typeback_depot_line(&copy.at.depot),
                &copy.at.depot,
                &selector,
                palette,
                cx,
            ));
        }
        if let Some(said) = &copy.said {
            block = block.child(Self::stage_fault(
                begun(said),
                format!("{selector} said"),
                palette,
            ));
        }
        let label = match copy.sending {
            true => "Copying…",
            false => "Copy Flows",
        };
        let click =
            (!copy.sending).then(|| cx.listener(|this, _, _, cx| this.confirm_copy_flow(cx)));
        block.child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(Self::stage_control(
                    format!("{selector} cancel"),
                    "Cancel",
                    cx.listener(|this, _, window, cx| this.cancel_copy_flow(window, cx)),
                ))
                .child(
                    ui::button_filled(format!("{selector} confirm"), label)
                        .disabled(click.is_none())
                        .when_some(click, |el, click| el.on_click(click)),
                ),
        )
    }

    /// What a write weighs, in the yard's words: it stands with the button
    /// that makes it, as strong as a card's weight line.
    fn stage_weight(words: String, selector: String, palette: Palette) -> Div {
        Self::stage_words(words, selector, palette.text).font_weight(FontWeight::SEMIBOLD)
    }

    /// The name typed back where this window has no gate: what to type and
    /// why, and the field that takes it, the name and what is typed both in
    /// the code face, where each letter is told from its like. The name is no
    /// secret: it is the stage's or the depot's own, drawn as typed.
    fn stage_typeback(
        &self,
        input: &Entity<InputState>,
        words: String,
        name: &str,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mono = select::mono(cx);
        let named = typeback_name_at(&words, name);
        // The highlight makes the name a run of its own, which the face is
        // then given to.
        let line = StyledText::new(words)
            .with_highlights(named.clone().map(|at| {
                let style = HighlightStyle {
                    color: Some(palette.text.into()),
                    ..HighlightStyle::default()
                };
                (at, style)
            }))
            .with_font_family_overrides(named.zip(mono.clone()));
        let field = kit_input(input).bg(palette.raised);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Self::stage_words(
                line,
                format!("{selector} typeback words"),
                palette.faint,
            ))
            .child(
                div()
                    .debug_selector({
                        let selector = format!("{selector} typeback");
                        move || selector.clone()
                    })
                    .child(match mono {
                        Some(mono) => field.font_family(mono),
                        None => field,
                    }),
            )
    }

    /// The editor under a stage file's section, where it stands over this
    /// stage: while the text is edited, the field over the file as it was
    /// read, what Review… does, why saving is held where the file moved, why
    /// the last save did not go, and Cancel and Review…; in the review, what
    /// changes line by line, on a repository's flow that the save copies the
    /// depot's flows first, the weighty line (the copy's beside the save's),
    /// the stage's name to type back where no unlock is offered, and Cancel,
    /// Back to Edit and Save. Review… and Save are held while the text is
    /// blank or is what stands, while a save is on its way and while the file
    /// has moved under the editor. None where no editor stands over the
    /// stage. A prompt's editor (`prompt_editor`) has the same parts over the
    /// prompt, with the group's or the crew member's name for the gate.
    pub(crate) fn stage_file_editor(
        &self,
        at: &StageAt,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.stage_editor(&EditAt::StageFile(at.clone()), selector, false, palette, cx)
    }

    /// The same editor for a sheet, whose column has a height of its own: the
    /// field, and the change in the review, take the room that is left over
    /// the foot, and scroll in it. What the save weighs and the buttons are
    /// that foot, which stays in view: only where a pane at the window's
    /// floor has no room for all of it does the sheet scroll whole, and the
    /// buttons are then its last, past what they weigh.
    pub(crate) fn stage_file_sheet(
        &self,
        at: &StageAt,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.stage_editor(&EditAt::StageFile(at.clone()), selector, true, palette, cx)
    }

    /// The editor of `owner`'s prompt, where it stands over that prompt in
    /// `depot`'s line: the drawer's tab draws it as a stage file's under its
    /// text. The words and buttons are the stage
    /// file's, over the prompt as read, with the group's or the crew
    /// member's name where the stage's would stand.
    pub(crate) fn prompt_editor(
        &self,
        depot: &str,
        owner: &PromptOwner,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let at = self.prompt_edit_at(depot, owner)?.at.clone();
        self.stage_editor(&at, selector, false, palette, cx)
    }

    /// The prompt's editor for Build's sheet, as `stage_file_sheet` is the
    /// stage file's.
    pub(crate) fn prompt_sheet(
        &self,
        depot: &str,
        owner: &PromptOwner,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let at = self.prompt_edit_at(depot, owner)?.at.clone();
        self.stage_editor(&at, selector, true, palette, cx)
    }

    /// What stands under a prompt after a save the yard took, while the
    /// prompt still reads as the one that was saved (its digest is the one
    /// the yard answered): that it went, where the text it replaced is kept,
    /// the way back and that a session already running keeps the prompt it
    /// started with. After a depot's own role file's save it is the bead that
    /// was filed instead, its id a link that opens the bead, and that the new
    /// text applies once it lands: the prompt still reads as the text in
    /// force, and the line stands while the line reads it at the commit the
    /// bead was filed from. None where no save stands or the prompt has
    /// changed since.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prompt_saved(
        &self,
        depot: &str,
        owner: &PromptOwner,
        prompt: &LinePrompt,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let saved = self.stage_saved.as_ref().filter(|saved| match &saved.at {
            EditAt::Prompt {
                depot: at,
                owner: whose,
            } => at == depot && whose == owner && saved.digest == prompt.digest,
            EditAt::RoleFile {
                depot: at,
                owner: whose,
                found,
                commit,
            } => {
                at == depot
                    && whose == owner
                    && *found == prompt.found
                    && *commit == prompt.commit
                    && model::prompt_is_role_file(prompt)
            }
            EditAt::StageFile(_) => false,
        })?;
        let selector = format!("{selector} saved");
        let Some(bead) = saved.bead.as_ref() else {
            return Some(Self::stage_words(
                saved.words.clone(),
                selector,
                palette.faint,
            ));
        };
        // The id stands as a bead's does in mail: in the code face on the
        // code ground, in the link colour, and pressed it opens the bead.
        let opens = bead.clone();
        let link = Self::code_chip(bead.clone(), format!("{selector} bead"), palette, cx)
            .text_color(palette.link)
            .id(SharedString::from(format!("{selector} bead")))
            .hover(|style| style.underline())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_reference(
                    select::RefTarget::Bead {
                        bead: opens.clone(),
                    },
                    window,
                    cx,
                )
            }));
        let line = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_x_1()
            .text_color(palette.faint)
            .debug_selector(move || selector.clone())
            .child("Filed")
            .child(link)
            .child(filed_after(depot));
        Some(line.text_size(rems(TYPE_BODY)))
    }

    /// The editor of the entries above: `grows` is whether it stands in a
    /// column of a height of its own, which the field and the change then
    /// fill.
    fn stage_editor(
        &self,
        at: &EditAt,
        selector: &str,
        grows: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let edit = self.stage_edit.as_ref().filter(|edit| edit.at == *at)?;
        let selector = format!("{selector} editor");
        let proposed = edit.field.read(cx).value().to_string();
        let moved = self.stage_edit_moved(edit);
        let enabled = !edit.sending
            && !edit.refresh_after_copy
            && !moved
            && sendable(&edit.over_text, &proposed);
        // What is read or typed, which gives way, and under it what the act
        // weighs with its buttons, which never does.
        let mut body = div()
            .id(SharedString::from(format!("{selector} body")))
            .flex()
            .flex_col()
            .gap_2()
            .when(grows, |el| {
                el.flex_1().min_h(rems(FIELD_LEAST)).overflow_y_scroll()
            });
        let mut foot = div().flex_none().flex().flex_col().gap_2();
        let mut buttons = div()
            .flex()
            .justify_end()
            .gap_2()
            .child(Self::stage_control(
                format!("{selector} cancel"),
                "Cancel",
                cx.listener(|this, _, window, cx| this.cancel_stage_edit(window, cx)),
            ));
        match edit.step {
            StageStep::Edit => {
                // What a save of a prompt reaches stands over the text, so
                // that it is read before the text is typed and before Review….
                if let Some(reach) =
                    self.reach_view(edit, &format!("{selector} reach"), palette, cx)
                {
                    body = body.child(reach);
                }
                // A box of a few lines at the least, whose text scrolls in
                // it: in a sheet it takes what is left, so that what it asks
                // of its column is those lines and not the rows the text has.
                let field_box = div().flex().flex_col();
                let field_box = match grows {
                    true => field_box
                        .flex_grow(1.)
                        .flex_shrink(1.)
                        .flex_basis(rems(FIELD_LEAST))
                        .min_h(rems(FIELD_LEAST))
                        .overflow_hidden()
                        .child(kit_textarea(&edit.field).h_full()),
                    false => field_box
                        .h(rems(FIELD_DRAWER))
                        .child(kit_textarea(&edit.field).h_full()),
                };
                body = body.child(field_box.debug_selector({
                    let selector = selector.clone();
                    move || selector.clone()
                }));
                let says = match at.gated() {
                    true => EDITOR_WORDS,
                    false => ROLE_FILE_EDITOR_WORDS,
                };
                let words_id = format!("{selector} words");
                let words = div().id(SharedString::from(words_id.clone()));
                foot = foot.child(match edit.over_digest.as_str() {
                    STAGE_FILE_NONE => words.child(Self::stage_words(
                        format!("No file stands for this stage yet. {says}"),
                        words_id,
                        palette.faint,
                    )),
                    // Which text it stands over is the yard's to check, and
                    // under the pointer for who wants its digest.
                    digest => ui::tipped_row(
                        words.child(Self::stage_words(says, words_id.clone(), palette.faint)),
                        &words_id,
                        ui::tip_words(over_words(at, digest)),
                    ),
                });
                let click = enabled
                    .then(|| cx.listener(|this, _, window, cx| this.review_stage_edit(window, cx)));
                buttons = buttons.child(
                    ui::button_filled(format!("{selector} save"), REVIEW)
                        .disabled(click.is_none())
                        .when_some(click, |el, click| el.on_click(click)),
                );
            }
            StageStep::Review => {
                let enabled = enabled && !self.stage_save_waits(edit);
                let copies = self.edit_copies_first(at);
                let restores = !proposed.is_empty()
                    && at
                        .stage()
                        .and_then(|at| self.stage_read(at))
                        .and_then(|stage| stage.stage_file.as_ref())
                        .is_some_and(|file| file.prior_text == proposed);
                body = body.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .gap_x_2()
                        .child(
                            div()
                                .text_size(rems(TYPE_SECTION))
                                .font_weight(FontWeight::SEMIBOLD)
                                .debug_selector({
                                    let selector = selector.clone();
                                    move || format!("{selector} review")
                                })
                                .child("Review Change"),
                        )
                        .child(Self::stage_words(
                            match restores {
                                true => format!(
                                    "Puts back the text the file stood as before its last save: {}",
                                    edit.review.words()
                                ),
                                false => edit.review.words(),
                            },
                            format!("{selector} review count"),
                            palette.faint,
                        )),
                );
                // In a sheet the change fills the room, as the field did
                // before it, and a long one scrolls in its own box.
                let change = self.stage_diff(&edit.review, &selector, palette, cx);
                body = match grows {
                    true => body.child(
                        change
                            .id(SharedString::from(format!("{selector} change")))
                            .flex_grow(1.)
                            .flex_shrink(1.)
                            .flex_basis(rems(FIELD_LEAST))
                            .min_h(rems(FIELD_LEAST))
                            .overflow_y_scroll(),
                    ),
                    false => body.child(change),
                };
                // What the save reaches, over what it weighs: the save is
                // confirmed with both in view.
                if let Some(reach) =
                    self.reach_view(edit, &format!("{selector} review reach"), palette, cx)
                {
                    body = body.child(reach);
                }
                // A save on a repository's flow copies the depot's flows
                // first, which the review says once, under the change, with
                // the copy's weight beside the save's.
                if copies {
                    foot = foot.child(Self::stage_words(
                        save_copies_words(at.depot()),
                        format!("{selector} review copies"),
                        palette.faint,
                    ));
                }
                // A role file's line stands in the weight's place and says
                // what the save does, with no weighty class: a bead is
                // filed, and no gate stands before it.
                let weight = match at {
                    EditAt::StageFile(_) => model::weight_line("code", SAVE_WEIGHT),
                    EditAt::Prompt { owner, .. } => {
                        model::weight_line("code", &prompt_weight(owner))
                    }
                    EditAt::RoleFile { depot, .. } => role_file_weight(depot),
                };
                foot = foot.child(Self::stage_weight(
                    weight,
                    format!("{selector} review weight"),
                    palette,
                ));
                if copies {
                    foot = foot.child(Self::stage_weight(
                        model::weight_line("code", COPY_WEIGHT),
                        format!("{selector} review copy weight"),
                        palette,
                    ));
                }
                if at.gated() && !self.unlock_available() {
                    let line = match at {
                        EditAt::StageFile(at) => typeback_stage_line(&at.stage, copies),
                        EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                            typeback_prompt_line(owner)
                        }
                    };
                    foot = foot.child(self.stage_typeback(
                        &edit.typeback,
                        line,
                        at.typeback_name(),
                        &format!("{selector} review"),
                        palette,
                        cx,
                    ));
                }
                buttons = buttons
                    .child(
                        Self::stage_control(
                            format!("{selector} back"),
                            "Back to Edit",
                            cx.listener(|this, _, window, cx| this.back_to_stage_edit(window, cx)),
                        )
                        .disabled(edit.sending),
                    )
                    .child(
                        ui::button_filled(
                            format!("{selector} confirm"),
                            at.save_label(edit.sending),
                        )
                        .disabled(!enabled)
                        .when(enabled, |el| {
                            el.on_click(cx.listener(|this, _, _, cx| this.confirm_stage_edit(cx)))
                        }),
                    );
            }
        }
        if moved {
            foot = foot.child(Self::stage_words(
                match at {
                    EditAt::StageFile(_) => EDITOR_MOVED,
                    EditAt::Prompt { .. } | EditAt::RoleFile { .. } => PROMPT_MOVED,
                },
                format!("{selector} moved"),
                palette.text,
            ));
        }
        // A long refusal scrolls in a few lines of a sheet's foot, so that it
        // never pushes the buttons out of a low window.
        if let Some(said) = &edit.said {
            foot = foot.child(
                div()
                    .id(SharedString::from(format!("{selector} said box")))
                    .when(grows, |el| el.max_h(rems(SAID_MOST)).overflow_y_scroll())
                    .child(Self::stage_fault(
                        begun(said),
                        format!("{selector} said"),
                        palette,
                    )),
            );
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .when(grows, |el| el.flex_1().min_h_0())
                .child(body)
                .child(foot.child(buttons)),
        )
    }

    /// What a save of a prompt reaches, which the editor shows over its field
    /// and the review over what the save weighs: whose the prompt is, and every
    /// stage and crew member that reads the same file, in every depot
    /// (`model::prompt_uses`, over the open depot's line as the model holds
    /// it now and the other depots' as they were read). The first rows stand
    /// and the rest wait behind "and K more". Until every other depot has
    /// answered it says that it is reading; a depot whose line was not read
    /// is named under the list, and the rest still show. None over a stage
    /// file.
    fn reach_view(
        &self,
        edit: &StageEdit,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (depot, owner) = edit.at.prompt_of()?;
        let reach = edit.reach.as_ref().filter(|_| !self.depot_gone(depot))?;
        let line = self.model.as_ref().and_then(|model| model.line_now(depot));
        let mut view = div().flex().flex_col().gap_1();
        if let Some(line) = line {
            view = view.child(Self::stage_words(
                model::prompt_assigned_words(line, owner),
                format!("{selector} assigned"),
                palette.text,
            ));
        }
        // The open depot's line is read again after a save or a copy, and
        // stands unread meanwhile: nothing is said of the uses then.
        let Some(line) = line.filter(|_| !reach.reading()) else {
            return Some(view.child(Self::stage_words(
                REACH_READING,
                format!("{selector} reading"),
                palette.faint,
            )));
        };
        if let Some(prompt) = model::line_prompt_of(line, owner) {
            let mut reads = vec![(depot, line)];
            reads.extend(reach.reads.iter().filter_map(|(name, read)| match read {
                DepotRead::Read(line) => Some((name.as_str(), line)),
                _ => None,
            }));
            let uses = model::prompt_uses(prompt, depot, &reads);
            let rows = uses.rows();
            let (total, shown) = (rows.len(), reach_shown(rows.len(), reach.all));
            view = view.child(Self::stage_words(
                reach_head(&uses),
                format!("{selector} uses"),
                palette.text,
            ));
            // The whole of a long list scrolls in the room the first rows had.
            let mut list = div()
                .id(SharedString::from(format!("{selector} list")))
                .flex()
                .flex_col()
                .gap_1()
                .when(reach.all, |el| {
                    el.max_h(rems(REACH_MOST)).overflow_y_scroll()
                });
            for (n, row) in rows.into_iter().take(shown).enumerate() {
                list = list.child(
                    Self::stage_words(row, format!("{selector} use {n}"), palette.faint)
                        .flex_none()
                        .pl_3(),
                );
            }
            view = view.child(list);
            let left = total - shown;
            if left > 0 {
                view = view.child(
                    div().flex().child(
                        ui::in_row(ui::button_plain(
                            format!("{selector} more"),
                            reach_more(left),
                        ))
                        // Its words stand under the rows'.
                        .ml(px(4.))
                        .on_click(cx.listener(|this, _, _, cx| this.show_reach(cx))),
                    ),
                );
            }
        }
        for (names, why) in unread_together(&reach.reads) {
            view = view.child(Self::stage_fault(
                reach_unread(&names.join(", "), why),
                format!("{selector} unread {}", names[0]),
                palette,
            ));
        }
        Some(view)
    }

    /// The change line by line, as the review draws it (`change_box`).
    fn stage_diff(
        &self,
        review: &Reviewed,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        change_box(
            &review.rows,
            &format!("{selector} review"),
            select::mono(cx),
            palette,
        )
    }
}

/// The change line by line, as an editor's review draws it: lines taken out in
/// warn behind a `-`, lines put in in ok behind a `+`, the lines around them as
/// they stand, and a run of lines left out counted. A last line with no break says so, since it
/// differs from one with it. A test finds the box by `selector diff` and its
/// rows by `selector <kind> <n>`.
pub(crate) fn change_box(
    rows: &[DiffRow],
    selector: &str,
    mono: Option<SharedString>,
    palette: Palette,
) -> Div {
    let mut box_ = div()
        .flex()
        .flex_col()
        .py_1()
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .border_color(palette.line)
        .bg(palette.raised)
        .text_size(rems(TYPE_CODE))
        .debug_selector({
            let selector = format!("{selector} diff");
            move || selector.clone()
        });
    for (n, row) in rows.iter().cloned().enumerate() {
        let (kind, mark, color, text) = match row {
            DiffRow::Folded(count) => {
                let words = match count {
                    1 => "1 unchanged line".to_string(),
                    count => format!("{count} unchanged lines"),
                };
                box_ = box_.child(
                    // In the text's own column, past the marks.
                    div()
                        .flex_none()
                        .py_1()
                        .pl(px(8. + 10. + 8.))
                        .pr_2()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .debug_selector({
                            let selector = format!("{selector} folded {n}");
                            move || selector.clone()
                        })
                        .child(words),
                );
                continue;
            }
            DiffRow::Line(LineDiff::Same(text)) => ("same", " ", palette.faint, text),
            DiffRow::Line(LineDiff::Removed(text)) => ("removed", "-", palette.warn, text),
            DiffRow::Line(LineDiff::Added(text)) => ("added", "+", palette.ok, text),
        };
        let (body, ended) = match text.strip_suffix('\n') {
            Some(body) => (body.to_string(), true),
            None => (text, false),
        };
        let body = match (body.is_empty(), ended) {
            (true, true) => " ".to_string(),
            (_, true) => body,
            (_, false) => format!("{body}  (no line break at the end)"),
        };
        let mut line = div()
            .flex_none()
            .flex()
            .flex_row()
            .gap_2()
            .px_2()
            .text_color(color)
            .debug_selector({
                let selector = format!("{selector} {kind} {n}");
                move || selector.clone()
            });
        if let Some(mono) = &mono {
            line = line.font_family(mono.clone());
        }
        box_ = box_.child(
            line.child(div().flex_none().w(px(10.)).child(mark))
                .child(div().flex_1().min_w_0().child(body)),
        );
    }
    box_
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The button says what its press does: a save of the text, or a bead
    /// filed over a depot's own role file, which the yard does not write.
    #[test]
    fn the_review_s_button_says_whether_it_saves_or_files() {
        let stage = EditAt::StageFile(StageAt {
            depot: "web".into(),
            flow: "default".into(),
            flow_type: String::new(),
            stage: "review".into(),
        });
        let owner = PromptOwner::Group("builders".into());
        let role = EditAt::RoleFile {
            depot: "web".into(),
            owner: owner.clone(),
            found: ".yardr/roles/builders.md".into(),
            commit: "9f1c2ab".into(),
        };
        for at in [&stage, &EditAt::prompt("web", &owner)] {
            assert_eq!(at.save_label(false), SAVE);
            assert_eq!(at.save_label(true), "Saving…");
        }
        assert_eq!(role.save_label(false), FILE_BEAD);
        assert_eq!(role.save_label(true), "Filing…");
    }

    /// Each line that asks for a name typed back sets the name off where the
    /// window finds it, so that it is drawn in the code face as it is typed.
    #[test]
    fn the_name_to_type_back_is_found_in_its_line() {
        let owner = PromptOwner::Crew("type".into());
        for (line, name) in [
            (typeback_stage_line("new", false), "new"),
            (typeback_stage_line("stage's", true), "stage's"),
            (typeback_prompt_line(&owner), "type"),
            (typeback_depot_line("the"), "the"),
        ] {
            let at = typeback_name_at(&line, name).unwrap_or_else(|| panic!("{line}"));
            assert_eq!(&line[at.clone()], name);
            assert!(line[..at.start].ends_with("name, "), "{line}");
        }
        assert_eq!(typeback_name_at("no name here", "new"), None);
    }

    /// Depots that could not be read for one reason stand in one line with
    /// it, each named; another reason has a line of its own.
    #[test]
    fn unread_depots_are_named_together_by_their_reason() {
        let failed = |why: &str| DepotRead::Failed(why.to_string());
        let reads = vec![
            ("api".to_string(), failed("no such method Line")),
            ("docs".to_string(), DepotRead::Reading),
            ("web".to_string(), failed("store busy")),
            ("yard".to_string(), failed("no such method Line")),
        ];
        assert_eq!(
            unread_together(&reads),
            [
                (vec!["api", "yard"], "no such method Line"),
                (vec!["web"], "store busy")
            ]
        );
    }

    /// A prompt's words name whose it is: what the review says the save
    /// weighs, the name typed back where no unlock is offered (the group's
    /// or the crew member's, never the stage's), what the line under it says
    /// of a save (where the old text is kept, and the way back, since there
    /// is no Restore), and how a yard without the call is said.
    #[test]
    fn a_prompt_s_words_name_its_owner_and_say_the_way_back() {
        let group = PromptOwner::Group("builders".into());
        let crew = PromptOwner::Crew("yardmaster".into());
        assert_eq!(
            model::weight_line("code", &prompt_weight(&group)),
            "WEIGHTY · code: changes what every new session of builders reads"
        );
        assert_eq!(
            model::weight_line("code", &prompt_weight(&crew)),
            "WEIGHTY · code: changes what every new session of yardmaster reads"
        );
        assert_eq!(
            typeback_prompt_line(&group),
            "Type the group's name, builders, to save this weighty change"
        );
        assert_eq!(
            typeback_prompt_line(&crew),
            "Type the crew member's name, yardmaster, to save this weighty change"
        );
        assert_eq!(
            typeback_prompt_mismatch(&crew),
            "the crew member's name, yardmaster, was not typed back, so nothing was saved"
        );
        // The gate takes back the name of what is edited.
        let at = EditAt::prompt("yardr", &group);
        assert_eq!((at.typeback_name(), at.depot()), ("builders", "yardr"));
        assert_eq!(at.words(), "the prompt of group builders");
        assert_eq!(at.stage(), None);
        let file = EditAt::StageFile(StageAt {
            depot: "yardr".into(),
            flow: "default".into(),
            flow_type: String::new(),
            stage: "review".into(),
        });
        assert_eq!(file.typeback_name(), "review");
        assert_eq!(file.words(), "the stage file of review");
        // A prompt that is a depot's own role file has the role file's
        // editor, over the prompt of its owner and the commit the line read
        // it at, and is held to no gate; the prompt a directory depot reads
        // (no commit) and any other has the prompt's. Where a prompt's
        // review says what it weighs, the role file's says it files a bead,
        // and the line after names the bead.
        let read = LinePrompt {
            path: "roles/builders.md".into(),
            source: "depot".into(),
            found: ".yardr/roles/builders.md".into(),
            commit: "9f1c2ab".into(),
            ..Default::default()
        };
        let role = EditAt::over("yardr", &group, &read);
        assert_eq!(
            role,
            EditAt::RoleFile {
                depot: "yardr".into(),
                owner: group.clone(),
                found: ".yardr/roles/builders.md".into(),
                commit: "9f1c2ab".into(),
            }
        );
        let dir = LinePrompt {
            commit: String::new(),
            ..read.clone()
        };
        assert_eq!(EditAt::over("yardr", &group, &dir), at);
        assert_eq!(
            (role.depot(), role.prompt_of(), role.stage()),
            ("yardr", Some(("yardr", &group)), None)
        );
        assert_eq!(at.prompt_of(), Some(("yardr", &group)));
        assert_eq!(file.prompt_of(), None);
        assert!(at.gated() && file.gated() && !role.gated());
        assert_eq!(role.words(), "the prompt of group builders");
        assert_eq!(
            role_file_weight("yardr"),
            "Files a bead in yardr: applies after a builder commits it and it lands"
        );
        assert_eq!(
            filed_words("yd-role", "yardr"),
            "Filed yd-role in yardr: the new text applies once it lands."
        );
        assert_eq!(
            failed_words(
                "filed",
                &Error::Refused {
                    code: "error".into(),
                    message: "no such project".into()
                }
            ),
            "not filed: no such project"
        );
        // A save names the file the old text is kept in, with the digest in
        // its name said short, and that one more Edit with it is the way
        // back; a session already running keeps what it started with.
        let digest = "c34328a2b18796ffa525e37ab5a91bb12a4c43108f583a5fce0e2a4a92f83be1";
        assert_eq!(
            saved_prompt_words(&format!("/home/jo/.yardr/roles/keepers.{digest}.md")),
            "Saved. The text it replaced is kept in /home/jo/.yardr/roles/keepers.c34328a2b187….md; to put it back, Edit and save that text again. A session already running keeps the prompt it started with."
        );
        assert_eq!(
            saved_prompt_words(""),
            "Saved. A session already running keeps the prompt it started with."
        );
        // A yard from before the call says what to do and offers no mail;
        // any other refusal is the yard's own words, whole.
        let refused = |message: &str| Error::Refused {
            code: "error".into(),
            message: message.into(),
        };
        assert_eq!(
            prompt_failed_words(&refused("no such method PutPrompt")),
            "This yard is older than saving a prompt in place; update yardr"
        );
        assert_eq!(
            prompt_failed_words(&refused("group builders: it changed since it was read")),
            "not saved: group builders: it changed since it was read"
        );
        // Where the prompt is read: the head counts the stages and the
        // depots they stand in, with the crew members that read it after
        // them or alone, and says so where nothing does.
        let at = |depot: &str, stage: &str| model::PromptUse {
            depot: depot.into(),
            flow: "default".into(),
            flow_type: String::new(),
            stage: stage.into(),
            group: "builders".into(),
        };
        let mut uses = PromptUses {
            stages: vec![
                at("other", "build"),
                at("yardr", "new"),
                at("yardr", "ship"),
            ],
            crew: vec![],
        };
        assert_eq!(reach_head(&uses), "Used by: 3 stages in 2 depots");
        uses.stages.truncate(1);
        assert_eq!(reach_head(&uses), "Used by: 1 stage in 1 depot");
        uses.crew = vec!["yardmaster".into(), "signalman".into()];
        assert_eq!(
            reach_head(&uses),
            "Used by: 1 stage in 1 depot, 2 crew members"
        );
        uses.stages.clear();
        assert_eq!(reach_head(&uses), "Used by: 2 crew members");
        uses.crew.truncate(1);
        assert_eq!(reach_head(&uses), "Used by: 1 crew member");
        uses.crew.clear();
        assert_eq!(reach_head(&uses), "Used by: no stage and no crew member");
        // Four rows stand and the rest wait behind "and K more", until it
        // is pressed; a depot the yard did not answer for is named with its
        // words.
        assert_eq!(
            [(3, false), (8, false), (9, false), (20, false), (20, true)]
                .map(|(total, all)| reach_shown(total, all)),
            [3, 4, 4, 4, 20]
        );
        assert_eq!(reach_more(12), "and 12 more");
        assert_eq!(
            reach_unread("other", "store busy"),
            "other: not read (store busy)"
        );
    }
}
