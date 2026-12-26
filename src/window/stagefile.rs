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
//! A stage file or the flow's own file of a depot's repository is edited
//! where it is: Edit reads the file itself (`DepotFile`), and Save, after the
//! same review and behind the same gate, is one commit on the depot's base,
//! over the commit it was read at (`save_repo_file_in`). A save the yard
//! refuses, and a yard with no such call, leave a bead with the text as the
//! way on (`file_repo_bead`). A directory depot's files are edited in its
//! folder, which the section names. Where the flows come from is said once,
//! on the flow's top line (`flow_source_line`), which also has Edit Flow
//! File…. Restore Prior Text… puts back the text a file stood as before its
//! last save, through the same review and gate: a repository's as a new commit
//! over the one that save made (`restore_repo_file`).

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, Focusable, FontWeight, HighlightStyle,
    SharedString, StyledText, Window, div, prelude::*, px, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Disableable as _, Icon,
    button::Button,
    input::{InputEvent, InputState, Position, TextareaState},
};

use super::Footplate;
use super::build::BuildPick;
use super::layer::Layer;
use super::line::sendable;
use super::metrics::RADIUS_CONTROL;
use super::ui::{self, input as kit_input, set_input_value, textarea as kit_textarea};
use super::words::{begun, capital, plural};
use crate::api::{
    Client, DepotFile, DepotFileSaved, Error, Line, LineFlow, LinePrompt, LineShadow, LineStage,
    LineStageFile,
};
use crate::line_draft;
use crate::model::{
    self, DiffRow, LineDiff, PromptOwner, PromptUses, STAGE_FILE_NONE, StageSource,
};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_META, TYPE_SECTION, TYPE_TITLE};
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
pub(crate) const EDITOR_MOVED: &str = "This file changed since you read it, so saving is held. Copy your text if you want it, cancel, and edit again over the text that stands now.";

/// What the editor says of a prompt that changed under it, as a stage file's
/// does.
pub(crate) const PROMPT_MOVED: &str = "This prompt changed since you read it, so saving is held. Copy your text if you want it, cancel, and edit again over the text that stands now.";

/// The editor's button to its review, which its sentences name.
pub(crate) const REVIEW: &str = "Review…";

/// The review's button where the yard writes the text.
pub(crate) const SAVE: &str = "Save";

/// The same button where other changes of the line wait for its one save.
const ADD_TO_CHANGES: &str = "Add to Changes";

/// The review's button over a depot's own role file, which writes no prompt.
pub(crate) const FILE_BEAD: &str = "File Bead";

/// What an Edit says while its file is read from the repository.
pub(crate) const READING: &str = "Reading…";

/// The button beside a repository flow's source, over the flow's own file.
pub(crate) const EDIT_FLOW: &str = "Edit Flow File…";

/// The button that opens the review over the text a file stood as before its
/// last save, which the line of a save names.
pub(crate) const RESTORE: &str = "Restore Prior Text…";

/// Why a save was refused that an earlier one, with no answer, stood in the
/// way of: that one had gone.
const WENT_BEFORE: &str = "not saved: an earlier save had gone by then, with no answer. What you typed since is kept, and Save puts it over that one.";

/// The words of a flow's source, and where they stand in `panel_spots`.
pub(crate) const SOURCE_SPOT: &str = "build source";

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

/// The same for a flow's own file.
const FLOW_WEIGHT: &str = "changes the stages and moves of every bead in this flow";

/// The same for a prompt, which each session of its group or crew member
/// reads when it starts: one already running keeps the prompt it started
/// with.
fn prompt_weight(owner: &PromptOwner) -> String {
    format!("changes what every new session of {} reads", owner.name())
}

/// The file of a repository that holds a depot's flows where they have no
/// file of their own.
const LINE_FILE: &str = ".yardr/line.yaml";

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

/// One stage of one flow of one depot: what an editor and a saved line
/// stand over. With no stage it is the flow.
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
    /// The file of the depot's repository a flow is read from, at `path`:
    /// the flow's own, or the `line.yaml` that holds them all. `at` is the
    /// flow, with no stage.
    FlowFile {
        at: StageAt,
        path: String,
    },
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
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => &at.depot,
            EditAt::Prompt { depot, .. } | EditAt::RoleFile { depot, .. } => depot,
        }
    }

    /// The stage a stage file's editor is over; none for any other's.
    pub(crate) fn stage(&self) -> Option<&StageAt> {
        match self {
            EditAt::StageFile(at) => Some(at),
            _ => None,
        }
    }

    /// The stage of a stage file's editor, or the flow of a flow file's;
    /// none for a prompt's.
    pub(crate) fn file(&self) -> Option<&StageAt> {
        match self {
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => Some(at),
            EditAt::Prompt { .. } | EditAt::RoleFile { .. } => None,
        }
    }

    /// Whose prompt in which depot's line an editor over a prompt stands
    /// over, whichever kind of prompt it is; none for a file's.
    pub(crate) fn prompt_of(&self) -> Option<(&str, &PromptOwner)> {
        match self {
            EditAt::StageFile(_) | EditAt::FlowFile { .. } => None,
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
            EditAt::FlowFile { at, .. } => format!("the flow file of {}", at.flow),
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

    /// The name the gate takes back where this window has no unlock, after
    /// the word for what it names: the stage's, the flow's, or the group's or
    /// the crew member's.
    fn typeback_name(&self) -> (&'static str, &str) {
        match self {
            EditAt::StageFile(at) => ("stage", &at.stage),
            EditAt::FlowFile { at, .. } => ("flow", &at.flow),
            EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                let noun = match owner {
                    PromptOwner::Group(_) => "group",
                    PromptOwner::Crew(_) => "crew member",
                };
                (noun, owner.name())
            }
        }
    }

    /// What the review says over its field where this window has no gate:
    /// what to type and why, in the terminal's words.
    pub(crate) fn typeback_line(&self) -> String {
        let (noun, name) = self.typeback_name();
        format!("Type the {noun}'s name, {name}, to save this weighty change")
    }

    /// What the editor says where the field holds anything but that name:
    /// nothing was written.
    pub(crate) fn typeback_mismatch(&self) -> String {
        let (noun, name) = self.typeback_name();
        format!("the {noun}'s name, {name}, was not typed back, so nothing was saved")
    }
}

/// The file of a depot's repository an open editor stands over, as
/// `DepotFile` read it.
#[derive(Clone)]
pub(crate) struct RepoFile {
    pub(crate) path: String,
    /// The commit the text was read at, which a save is held to.
    pub(crate) read_at: String,
    /// Whether the file existed when it was read. An empty file and a missing
    /// one have the same text but are different states of a repository.
    found: bool,
    /// The flow's source as the line said it when the file was read: the
    /// line read again at another has the file read again too.
    pub(crate) source: String,
    /// The yard's flow stands in front of the file and stays in force: the
    /// save only brings the file to it (Build's Apply).
    applies: bool,
    /// The yard has the call: one from before it reads and saves no file.
    saves: bool,
    /// The file read again differs in existence or text from what the
    /// editor stands over.
    moved: bool,
    /// The last save was refused, so a bead is offered beside another try.
    refused: bool,
    /// The text of a save that got no answer: a file that reads as it has it.
    sent: Option<String>,
    /// The read that was to settle such a save failed too: the next read of
    /// the line has the file read again.
    pub(super) unsettled: bool,
    /// How many times the file was asked for again: an answer to any but the
    /// last is dropped.
    asked: u64,
}

impl RepoFile {
    fn offers_bead(&self) -> bool {
        self.refused || !self.saves
    }

    /// The file `read` that a flow of the yard's stands in front of, for the
    /// save that brings it to that flow.
    pub(crate) fn applied(read: crate::api::DepotFile, source: String) -> Self {
        Self {
            path: read.path,
            read_at: read.commit,
            found: read.found,
            source,
            applies: true,
            saves: true,
            moved: false,
            refused: false,
            sent: None,
            unsettled: false,
            asked: 0,
        }
    }

    /// Whether this is still the file `at` is read from, whose flow may be
    /// another one since.
    fn is_of(&self, at: &StageAt) -> bool {
        match at.stage.is_empty() {
            true => self.path == LINE_FILE || self.path == model::line_flow_file(&at.flow),
            false => self.path == model::line_stage_file_path(&at.flow, &at.stage),
        }
    }
}

/// An Edit that waits for its file to be read, or, with `said`, why it was
/// not.
pub(crate) struct RepoOpening {
    pub(crate) at: StageAt,
    /// The text of a file given for it, which the editor reviews over the one
    /// that is read; none for an Edit.
    proposed: Option<String>,
    pub(crate) said: Option<String>,
}

/// A stage file the yardmaster proposed, on its way to its review: the flow
/// may have to be opened first, its line read, and a repository's file too.
pub(crate) struct StageProposal {
    at: StageAt,
    text: String,
    /// The editor was asked to open for it: it is asked once.
    asked: bool,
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
/// made again changes) with what became of its `Line` call.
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
    /// The file is a repository's; none for the yard's own files and for
    /// prompts.
    pub(crate) repo: Option<RepoFile>,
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
    /// Why the last save did not go, in the yard's words, with what was
    /// typed still in the field.
    pub(crate) said: Option<String>,
    /// Where else the prompt is read, for an editor over a prompt; none over
    /// a stage file.
    pub(crate) reach: Option<PromptReach>,
}

impl StageEdit {
    /// Whether a Save stands in the review, behind the weighty gate.
    fn gated(&self) -> bool {
        self.at.gated() && self.repo.as_ref().is_none_or(|repo| repo.saves)
    }

    /// Whether it is over the first prompt of a group that names none, whose
    /// save is the yardr's of this machine (`Footplate::add_prompt_in`).
    fn adds_prompt(&self) -> bool {
        matches!(self.at, EditAt::Prompt { .. }) && self.over_digest == STAGE_FILE_NONE
    }

    /// Whether the field holds more than the text the editor opened over.
    pub(crate) fn changed(&self, cx: &App) -> bool {
        self.field.read(cx).value() != model::line_breaks(&self.over_text)
    }
}

/// What the last save left under its stage file or prompt, in words: that it
/// went and what the yard said of it. It stands while the file or prompt is
/// the one that was saved.
pub(crate) struct StageSaved {
    pub(crate) at: EditAt,
    /// The digest of the file or prompt as saved; empty where the words name
    /// a bead or a commit, which stay true of whatever the file reads since.
    pub(crate) digest: String,
    pub(crate) words: String,
    /// The yard's warning of the file saved, which the line says in warn;
    /// a prompt has none.
    pub(crate) warning: String,
    /// The bead filed with the text of a role file, or of a repository's
    /// file that was not saved, whose id the line draws as a
    /// link: the save wrote nothing but that bead.
    pub(crate) bead: Option<String>,
    /// The way back of a save in a repository, where the file held a text
    /// before it.
    pub(crate) prior: Option<RepoPrior>,
}

/// What puts back a repository's file as it was before a save: its text then,
/// in a new commit over the one the save made, so that a file changed since
/// is refused.
#[derive(Clone)]
pub(crate) struct RepoPrior {
    path: String,
    /// The text the save replaced.
    text: String,
    /// The text it wrote, and the commit it made.
    now: String,
    commit: String,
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

/// The way back, as the line under a stage file names it, where its button
/// stands beside it.
const RESTORE_WORDS: &str = "Restore Prior Text… puts back the text it replaced.";

/// What the line of a save in a repository says after its words: the way back
/// to the text that stood, or that there is none to put back.
fn repo_back_words(found: bool, prior: &str) -> &'static str {
    match (found, prior.trim().is_empty()) {
        (true, false) => RESTORE_WORDS,
        (true, true) => "The file was blank before, so there is no prior text to put back.",
        (false, _) => "The file was not there before, so there is no prior text to put back.",
    }
}

/// What is said of a stage file's save the yard took: that it went, and where
/// the yard found the file's `## Ask` broken, that it keeps it all the same.
fn saved_words(warning: &str) -> String {
    match warning.is_empty() {
        true => "Saved.".to_string(),
        false => {
            format!("Saved with a broken ## Ask, which the yard keeps all the same: {warning}")
        }
    }
}

/// The same as the line under the stage file says it, with the way back. A
/// toast has the words alone: it stands where the button does not.
fn saved_line(warning: &str) -> String {
    let words = saved_words(warning);
    match warning.is_empty() {
        true => format!("{words} {RESTORE_WORDS}"),
        false => words,
    }
}

/// The first digits of a commit, as the window names one.
fn short_commit(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// What the line under a file of `depot`'s repository says of a save: the
/// commit, where it went, whether the yard's own base has it yet, and what
/// the yard warns of.
fn repo_saved_words(saved: &DepotFileSaved, depot: &str) -> String {
    let went = match saved.pushed_to.as_str() {
        "" => "on this yard only".to_string(),
        remote => format!("pushed to {remote}"),
    };
    let mut words = format!(
        "Saved: commit {} on {} of {depot}, {went}.",
        short_commit(&saved.commit),
        saved.base
    );
    if saved.behind {
        words.push_str(" The yard follows it from its next fetch.");
    }
    if !saved.warning.is_empty() {
        words.push(' ');
        words.push_str(&capital(&saved.warning));
    }
    words
}

/// The file a flow is read from: its own, else the depot's `line.yaml`. The
/// answer is the last one read, `found` false where neither is there.
fn read_flow_file(client: &Client, depot: &str, flow: &str) -> Result<DepotFile, Error> {
    let own = client.depot_file(depot, &model::line_flow_file(flow))?;
    match own.found {
        true => Ok(own),
        false => client.depot_file(depot, LINE_FILE),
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
pub(crate) fn saved_prompt_words(prior_path: &str) -> String {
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
/// by the digest a save names, or a repository's file, by its commit.
fn over_words(edit: &StageEdit) -> String {
    let thing = match edit.at.file() {
        Some(_) => "file",
        None => "prompt",
    };
    match (&edit.repo, edit.over_digest.as_str()) {
        (Some(repo), _) => {
            let commit = short_commit(&repo.read_at);
            format!("Over the {thing} as read at commit {commit}.")
        }
        (None, "") => format!("Over the {thing} as read."),
        (None, digest) => format!(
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
    pub(crate) fn edit_of(&mut self, editor: gpui::EntityId) -> Option<&mut StageEdit> {
        (self.stage_edit.iter_mut())
            .chain(self.kept_edits.values_mut())
            .find(|edit| edit.field.entity_id() == editor)
    }

    /// What became of a save whose yard was left before it was answered,
    /// `answer` in the words the editor or the line under it has: the toast
    /// says it there, since the editor may not be in view once the yard is
    /// back. One the yard took leaves no editor to come back to, since what is
    /// typed in it is saved; one that did not go leaves the text.
    pub(crate) fn save_answered_away(
        &mut self,
        session: u64,
        editor: gpui::EntityId,
        answer: Result<String, String>,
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
    pub(crate) fn save_unseen(&self, answer: &Result<String, String>) -> Option<model::Notice> {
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

    /// Whether the focus is in a field of the editor: its keys are text.
    pub(crate) fn stage_field_focused(&self, window: &Window, cx: &App) -> bool {
        self.stage_edit.as_ref().is_some_and(|edit| {
            edit.field.focus_handle(cx).is_focused(window)
                || edit.typeback.focus_handle(cx).is_focused(window)
        })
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
    pub(crate) fn stage_flow_read(&self, at: &StageAt) -> Option<&LineFlow> {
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
    pub(crate) fn stage_read(&self, at: &StageAt) -> Option<&LineStage> {
        self.stage_flow_read(at)?
            .stages
            .iter()
            .find(|stage| stage.stage == at.stage)
    }

    /// After each read of a depot's line: an editor over a file whose
    /// flow is gone from it goes on to the flow of the same bead type, which
    /// governs the same beads now, and never to one of another type, which the
    /// person did not open. Whether its file is still the one that was read is
    /// the digest's to say. One whose save is on its way stays where that is
    /// written.
    pub(crate) fn stage_editor_follows(&mut self, depot: &str) {
        let Some(at) = (self.stage_edit.as_ref())
            .filter(|edit| !edit.sending)
            .and_then(|edit| edit.at.file())
            .filter(|at| at.depot == depot && self.stage_flow_read(at).is_none())
        else {
            return;
        };
        let now = (self.model.as_ref())
            .and_then(|m| m.line_now(depot))
            .and_then(|line| line.flows.iter().find(|f| f.flow_type == at.flow_type))
            .map(|flow| flow.name.clone());
        if let Some(name) = now
            && let Some(EditAt::StageFile(at) | EditAt::FlowFile { at, .. }) =
                self.stage_edit.as_mut().map(|edit| &mut edit.at)
        {
            at.flow = name;
        }
    }

    /// Whether the open editor has no place of its own left, as `depot`'s line
    /// is read, whose flow Build shows: the flow of its file is gone, or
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
        let adds = self.stage_edit.as_ref().is_some_and(StageEdit::adds_prompt);
        match (at, at.prompt_of()) {
            (_, Some((_, owner))) if adds => model::line_group(line, owner.name()).is_none(),
            (EditAt::StageFile(at) | EditAt::FlowFile { at, .. }, _) => !(line.flows.iter())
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

    /// The line of `depot` was read. Where the open editor stands over a file
    /// of its repository and the repository moved on since, or a save of it
    /// was not settled yet, the file is read again, to say whether it changed
    /// with it.
    pub(crate) fn repo_line_read(&mut self, depot: &str, cx: &mut Context<Self>) {
        let Some(edit) =
            (self.stage_edit.as_ref()).filter(|edit| edit.at.depot() == depot && !edit.sending)
        else {
            return;
        };
        let Some((repo, at)) = edit.repo.as_ref().zip(edit.at.file()) else {
            return;
        };
        let Some(source) = self.stage_flow_read(at).map(|flow| flow.source.clone()) else {
            return;
        };
        // A flow of the yard's own took its place: the editor is held as moved,
        // and the repository's file says nothing of that one.
        if !self.flow_of_repo(at) && !repo.applies {
            return;
        }
        if repo.saves && (repo.unsettled || source != repo.source) {
            let editor = edit.field.entity_id();
            self.read_repo_again(self.session, editor, Some(source), cx);
        }
    }

    /// Reads the file of a repository again that `editor` stands over, open or
    /// kept with the yard it was left in: for the line's new `source`, or with
    /// none after a save that got no answer, which it settles. A file that
    /// reads as it did moves the commit a save is held to; one that reads as
    /// the save that got no answer has it was saved; any other text holds
    /// Save.
    fn read_repo_again(
        &mut self,
        session: u64,
        editor: gpui::EntityId,
        source: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = self.edit_of(editor) else {
            return;
        };
        let at = edit.at.clone();
        let Some(repo) = edit.repo.as_mut() else {
            return;
        };
        repo.asked += 1;
        let (asked, path, depot) = (repo.asked, repo.path.clone(), at.depot().to_string());
        self.ask_in(
            session,
            cx,
            move |client, _| client.depot_file(&depot, &path),
            move |this, read, cx| {
                let Some(edit) = this.edit_of(editor) else {
                    return;
                };
                let typed = edit.field.read(cx).value().to_string();
                let Some(repo) = edit.repo.as_mut().filter(|repo| repo.asked == asked) else {
                    return;
                };
                let (settles, answered) = (source.is_none(), read.is_ok());
                match read {
                    Ok(file) => {
                        let now = model::line_breaks(&file.text);
                        if file.found && repo.sent.as_ref() == Some(&now) {
                            if now == typed {
                                let words = format!(
                                    "Saved: {} of {} reads as you wrote it, at commit {}.",
                                    file.path,
                                    at.depot(),
                                    short_commit(&file.commit)
                                );
                                let saved = (file.commit, now, String::new());
                                return this.repo_saved(session, editor, at, words, saved, cx);
                            }
                            // It went, and more was typed since: that is over
                            // what it wrote.
                            (repo.found, repo.sent, repo.refused) = (true, None, false);
                            edit.over_digest = String::new();
                            edit.over_text = file.text;
                            edit.said = settles.then(|| WENT_BEFORE.to_string());
                            if edit.step == StageStep::Review {
                                edit.review = Reviewed::of(&edit.over_text, &typed);
                            }
                        }
                        repo.unsettled = false;
                        repo.moved =
                            file.found != repo.found || now != model::line_breaks(&edit.over_text);
                        if !repo.moved {
                            repo.read_at = file.commit;
                        }
                        if let Some(source) = source {
                            repo.source = source;
                        }
                    }
                    Err(_) => repo.unsettled |= settles,
                }
                if settles {
                    edit.sending = false;
                    let answer = Err(edit.said.clone().unwrap_or_default());
                    if this.session != session {
                        return this.save_answered_away(session, editor, answer, cx);
                    }
                    if let Some(notice) = this.save_unseen(&answer) {
                        this.say_in(session, notice, cx);
                    }
                    // Where this got no answer either, the next line read asks.
                    if answered {
                        this.repo_line_read(at.depot(), cx);
                    }
                }
                cx.notify();
            },
        );
    }

    /// A file of a repository was saved: the editor shuts, `words` stand under
    /// the file, with the way back to the text it held, and the line is read
    /// again. `saved` is the commit made, the text written and the yard's
    /// warning. A yard that is not open any more is told of it in its toast.
    fn repo_saved(
        &mut self,
        session: u64,
        editor: gpui::EntityId,
        at: EditAt,
        words: String,
        saved: (String, String, String),
        cx: &mut Context<Self>,
    ) {
        let (commit, now, warning) = saved;
        let answer = Ok(words.clone());
        if self.session != session {
            return self.save_answered_away(session, editor, answer, cx);
        }
        let told = self.save_unseen(&answer);
        self.save_unsaid(&at);
        if let Some(notice) = told {
            self.say_in(session, notice, cx);
        }
        let was = self.edit_of(editor).and_then(|edit| {
            let repo = edit.repo.as_ref()?;
            Some((repo.path.clone(), repo.found, edit.over_text.clone()))
        });
        let (words, prior) = match was {
            None => (words, None),
            Some((path, found, text)) => {
                let words = format!("{words} {}", repo_back_words(found, &text));
                let prior = (found && !text.trim().is_empty()).then_some(RepoPrior {
                    path,
                    text,
                    now,
                    commit,
                });
                (words, prior)
            }
        };
        self.shut_editor(editor, cx);
        let depot = at.depot().to_string();
        self.stage_saved = Some(StageSaved {
            at,
            digest: String::new(),
            words,
            warning,
            bead: None,
            prior,
        });
        self.change_in(session, cx, |m| m.reread_line(&depot));
        cx.notify();
    }

    /// Shuts the editor `editor`, where it still is the open one, after its
    /// save went. The field held the focus and is not drawn any more: esc is
    /// the window's.
    pub(crate) fn shut_editor(&mut self, editor: gpui::EntityId, cx: &mut Context<Self>) {
        if (self.stage_edit)
            .take_if(|edit| edit.field.entity_id() == editor)
            .is_none()
        {
            return;
        }
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
    }

    /// Whether the flow of `at` is a git depot's own, as the line reads it
    /// now: its files are read and saved in the repository.
    fn flow_of_repo(&self, at: &StageAt) -> bool {
        (self.stage_flow_read(at))
            .is_some_and(|flow| matches!(model::line_stage_source(flow), StageSource::Repo(_)))
    }

    /// Whether the yard takes a text of a stage of that flow with its line's
    /// save, wherever the flow is read from now.
    fn saves_line(&self, at: &StageAt) -> bool {
        (self.stage_flow_read(at)).is_some_and(line_draft::saves_whole)
    }

    /// Whether the text in `edit` goes with the changes of its line that wait,
    /// and not to the yard by itself.
    fn joins_draft(&self, edit: &StageEdit) -> bool {
        let at = edit.at.stage().filter(|_| edit.repo.is_none());
        at.is_some_and(|at| self.text_waits(&at.depot, &at.flow_type))
    }

    /// Whether Save of a file waits: the line is being read again, and where
    /// the save is written, the yard's copy or the repository's file, goes by
    /// the flow as the yard has it now. A first prompt is a write of Build's,
    /// and waits for the others as they do for it.
    fn stage_save_waits(&self, edit: &StageEdit) -> bool {
        if edit.adds_prompt() {
            return self.line_held();
        }
        edit.at.file().is_some()
            && (self.model.as_ref()).is_some_and(|m| m.line_stale() && m.line_notice().is_none())
    }

    /// Whether the line as read says the file or prompt `edit` was opened
    /// over is another now, or gone. A line not read at the moment (a read
    /// is on its way) says nothing, but where its depot is gone.
    fn stage_edit_moved(&self, edit: &StageEdit) -> bool {
        if edit.repo.as_ref().is_some_and(|repo| repo.moved) {
            return true;
        }
        let Some(line) = self
            .model
            .as_ref()
            .and_then(|m| m.line_now(edit.at.depot()))
        else {
            return self.depot_gone(edit.at.depot());
        };
        match &edit.at {
            // The line's text of a repository's file has the operator's name
            // filled in, so it is no measure of the file (`repo_line_read`
            // reads that): only a flow that is the repository's no more, or is
            // read from another file, or a stage gone from it holds the save.
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } if let Some(repo) = &edit.repo => {
                if repo.applies {
                    return self.stage_flow_read(at).is_none();
                }
                !self.flow_of_repo(at)
                    || !repo.is_of(at)
                    || (!at.stage.is_empty() && self.stage_read(at).is_none())
            }
            // The yard's own copy that gave way to the repository's file is
            // not written any more.
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => {
                let gone = (self.stage_flow_read(at)).is_some_and(|flow| {
                    !line_draft::saves_whole(flow)
                        && matches!(
                            model::line_stage_source(flow),
                            StageSource::Repo(_) | StageSource::Directory
                        )
                });
                gone || model::line_stage_file_moved(&edit.over_digest, self.stage_read(at))
            }
            // A role file has no digest to move: the yard sends none, and
            // the bead a save files tells the builder to keep both changes
            // of a file that changed since its commit. Only a prompt gone
            // from the line holds the save.
            EditAt::Prompt { owner, .. } if edit.adds_prompt() => {
                model::line_group(line, owner.name()).is_none_or(|group| group.prompt.is_some())
            }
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
    /// dropped for another's opening. A repository's file is read first
    /// (`edit_repo_file`).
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
        if self.flow_of_repo(&at) && !self.saves_line(&at) {
            return self.edit_repo_file(at, window, cx);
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
        self.open_editor(at, over_digest, over_text, seed, restore, None, window, cx);
    }

    /// The text of a file given for the stage `at`, as a change of its stage
    /// file: the editor opens at the review of it, over the file as the line
    /// reads it now, or over none.
    pub(crate) fn propose_stage_file(
        &mut self,
        at: StageAt,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.flow_of_repo(&at) && !self.saves_line(&at) {
            return self.open_repo_file(at, Some(text), window, cx);
        }
        let Some(stage) = self.stage_read(&at) else {
            return;
        };
        let (digest, over) = stage.stage_file.as_ref().map_or_else(
            || (STAGE_FILE_NONE.to_string(), String::new()),
            |file| (file.digest.clone(), file.text.clone()),
        );
        let at = EditAt::StageFile(at);
        self.open_editor(at, digest, over, text, true, None, window, cx);
        self.sheet_from_top();
    }

    /// The same for the prompt of `group`, as `depot`'s line reads it now, or
    /// for its first one where it names none.
    pub(crate) fn propose_prompt(
        &mut self,
        depot: &str,
        group: &str,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let read = (self.model.as_ref())
            .and_then(|model| model.line_now(depot))
            .and_then(|line| model::line_group(line, group));
        let Some(read) = read else {
            return;
        };
        let owner = PromptOwner::Group(group.to_string());
        let (at, digest, over) = match &read.prompt {
            Some(prompt) => (
                EditAt::over(depot, &owner, prompt),
                prompt.digest.clone(),
                prompt.text.clone(),
            ),
            None => (
                EditAt::prompt(depot, &owner),
                STAGE_FILE_NONE.to_string(),
                String::new(),
            ),
        };
        self.open_editor(at, digest, over, text, true, None, window, cx);
        self.sheet_from_top();
    }

    /// Add Prompt…: the editor over nothing, for the first prompt of a group
    /// that names none.
    pub(crate) fn add_prompt(
        &mut self,
        depot: &str,
        group: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.line_stale() {
            return;
        }
        let at = EditAt::prompt(depot, &PromptOwner::Group(group.to_string()));
        let (digest, none) = (STAGE_FILE_NONE.to_string(), String::new());
        self.open_editor(at, digest, none.clone(), none, false, None, window, cx);
        self.sheet_from_top();
    }

    /// The review of `seed` over the file of a repository that the yard's flow
    /// stands in front of: its save is a commit there, and the yard's flow
    /// stays in force.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_repo_review(
        &mut self,
        at: EditAt,
        text: String,
        seed: String,
        repo: RepoFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let digest = match repo.found {
            true => String::new(),
            false => STAGE_FILE_NONE.to_string(),
        };
        self.open_editor(at, digest, text, seed, true, Some(repo), window, cx);
        self.sheet_from_top();
    }

    /// Edit on a stage file of a depot's repository, or, where `at` names no
    /// stage, on the flow's own file: the file is read at the tip of the
    /// depot's base, and the editor opens on that text, which is the
    /// repository's own, where the line's has names filled in and a flow's no
    /// comments. A stage file that is not there opens empty. A yard with no
    /// `DepotFile` opens on what the line read, and its review offers a bead.
    /// Another Edit pressed meanwhile drops this one, and so does the person
    /// going elsewhere: no editor takes the keys of what they went to.
    pub(crate) fn edit_repo_file(
        &mut self,
        at: StageAt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_repo_file(at, None, window, cx)
    }

    /// The same with `proposed`, the text of a file given for it: the editor
    /// opens at the review of that text over the repository's.
    fn open_repo_file(
        &mut self,
        at: StageAt,
        proposed: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if proposed.is_none()
            && (self.stage_edit.as_ref()).is_some_and(|open| open.at.file() == Some(&at))
        {
            return self.focus_stage_step(window, cx);
        }
        let Some(flow) = self.stage_flow_read(&at) else {
            return;
        };
        let StageSource::Repo(commit) = model::line_stage_source(flow) else {
            return;
        };
        if self.repo_reading(&at) {
            return;
        }
        let source = flow.source.clone();
        let flow_file = at.stage.is_empty();
        // What a yard with no such call has of the file.
        let (read_here, found_here) = match flow_file {
            true => (model::line_flow_file_text(&flow.stages), true),
            false => {
                let file = (self.stage_read(&at)).and_then(|stage| stage.stage_file.as_ref());
                (
                    file.map_or(String::new(), |file| file.text.clone()),
                    file.is_some(),
                )
            }
        };
        if self.editor_holds(cx) {
            return;
        }
        self.repo_opening = Some(RepoOpening {
            at: at.clone(),
            proposed,
            said: None,
        });
        cx.notify();
        let (session, handle) = (self.session, self.handle);
        let (depot, flow, stage) = (at.depot.clone(), at.flow.clone(), at.stage.clone());
        self.ask_in(
            session,
            cx,
            move |client, _| match flow_file {
                true => read_flow_file(client, &depot, &flow),
                false => client.depot_file(&depot, &model::line_stage_file_path(&flow, &stage)),
            },
            move |this, read, cx| {
                let Some(opening) = this
                    .repo_opening
                    .as_mut()
                    .filter(|open| this.session == session && open.at == at && open.said.is_none())
                else {
                    return;
                };
                cx.notify();
                let (path, read_at, text, found, saves) = match read {
                    Ok(file) if file.found || !flow_file => {
                        (file.path, file.commit, file.text, file.found, true)
                    }
                    Ok(_) => {
                        opening.said = Some(format!(
                            "Not opened: {} has neither {} nor {LINE_FILE} now",
                            at.depot,
                            model::line_flow_file(&at.flow)
                        ));
                        return;
                    }
                    Err(err) if model::line_too_old(&err) => {
                        let path = match flow_file {
                            true => model::line_flow_file(&at.flow),
                            false => model::line_stage_file_path(&at.flow, &at.stage),
                        };
                        (path, commit, read_here, found_here, false)
                    }
                    Err(err) => {
                        opening.said = Some(format!("Not opened: {err}"));
                        return;
                    }
                };
                let proposed = opening.proposed.take();
                this.repo_opening = None;
                if !this.opens_in_view(&at) {
                    return;
                }
                let at = match flow_file {
                    true => EditAt::FlowFile {
                        at,
                        path: path.clone(),
                    },
                    false => EditAt::StageFile(at),
                };
                let repo = RepoFile {
                    path,
                    read_at,
                    found,
                    source,
                    applies: false,
                    saves,
                    moved: false,
                    refused: false,
                    sent: None,
                    unsettled: false,
                    asked: 0,
                };
                let digest = match found {
                    true => String::new(),
                    false => STAGE_FILE_NONE.to_string(),
                };
                let view = cx.entity();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        view.update(cx, |this, cx| {
                            if this.session != session {
                                return;
                            }
                            let review = proposed.is_some();
                            let seed = proposed.unwrap_or_else(|| text.clone());
                            let repo = Some(repo);
                            this.open_editor(at, digest, text, seed, review, repo, window, cx);
                            this.sheet_from_top();
                            #[cfg(all(debug_assertions, unix))]
                            this.shot_repo_file(window, cx);
                        })
                    });
                });
            },
        );
    }

    /// The way back that the last save of the repository's file `at` left,
    /// while no editor stands over that file.
    pub(crate) fn repo_prior(&self, at: &StageAt) -> Option<&RepoPrior> {
        let saved = (self.stage_saved.as_ref()).filter(|saved| saved.at.file() == Some(at))?;
        let edited = (self.stage_edit.as_ref()).is_some_and(|edit| edit.at.file() == Some(at));
        saved.prior.as_ref().filter(|_| !edited)
    }

    /// Restore Prior Text… of a repository's file: the review of the text it
    /// held before its last save, over what that save wrote. Its save is a new
    /// commit held to the one that save made, which the yard refuses where the
    /// file changed since.
    pub(crate) fn restore_repo_file(
        &mut self,
        at: &StageAt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.line_stale() || !self.flow_of_repo(at) {
            return;
        }
        let Some((prior, over)) = (self.repo_prior(at).cloned())
            .zip(self.stage_saved.as_ref().map(|saved| saved.at.clone()))
        else {
            return;
        };
        let source = (self.stage_flow_read(at)).map_or(String::new(), |flow| flow.source.clone());
        let repo = RepoFile {
            path: prior.path,
            read_at: prior.commit,
            found: true,
            source,
            applies: false,
            saves: true,
            moved: false,
            refused: false,
            sent: None,
            unsettled: false,
            asked: 0,
        };
        let (now, text) = (prior.now, prior.text);
        self.open_editor(over, String::new(), now, text, true, Some(repo), window, cx);
        self.sheet_from_top();
    }

    /// The button of that way back under Build's read of a stage file and in
    /// its head, at the words' own edge.
    pub(crate) fn repo_restore(
        &self,
        at: &StageAt,
        selector: &str,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.repo_prior(at)?;
        let at = at.clone();
        let restore = ui::button_plain(format!("{selector} restore"), RESTORE)
            .ml(px(-12.))
            .disabled(self.line_stale())
            .on_click(
                cx.listener(move |this, _, window, cx| this.restore_repo_file(&at, window, cx)),
            );
        Some(div().flex().child(restore))
    }

    /// Build's sheet opens at its top, however far down the page its button
    /// was.
    fn sheet_from_top(&self) {
        if self.stands(&[Layer::BuildEditor]) {
            self.decision.set_offset(gpui::point(px(0.), px(0.)));
        }
    }

    /// Whether the place an Edit over `at` was pressed in is in view still,
    /// with nothing over it: the drawer on the stage, or Build on the flow.
    pub(crate) fn opens_in_view(&self, at: &StageAt) -> bool {
        let build = (self.model.as_ref()).is_some_and(|model| {
            let flow =
                model::Selected::Flow(at.depot.clone(), at.flow.clone(), at.flow_type.clone());
            model.building() && model.selected() == Some(&flow)
        }) && !self.sheet_open();
        (build || self.context_shows(&EditAt::StageFile(at.clone())))
            && matches!(
                self.layer_over(),
                None | Some(Layer::ContextPage | Layer::BuildEditor)
            )
    }

    /// Whether an Edit pressed at `at` waits for its file to be read.
    pub(crate) fn repo_reading(&self, at: &StageAt) -> bool {
        (self.repo_opening.as_ref()).is_some_and(|open| open.at == *at && open.said.is_none())
    }

    /// Whether the open editor holds typed text, or a save on its way, so
    /// that no other opens over it: the window then says which to finish or
    /// cancel first.
    fn editor_holds(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(open) = (self.stage_edit.as_ref()).filter(|open| open.changed(cx) || open.sending)
        else {
            return false;
        };
        let words = format!(
            "finish or cancel the open edit of {} in {} first",
            open.at.words(),
            open.at.depot()
        );
        self.notice(words, cx);
        true
    }

    /// Edit Flow File…, by its key: the file of the flow Build shows, where a
    /// repository holds it and no editor stands over the flow.
    pub(crate) fn edit_flow_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref().filter(|model| model.building()) else {
            return;
        };
        let Some(model::Selected::Flow(depot, flow, flow_type)) = model.selected() else {
            return;
        };
        let at = StageAt {
            depot: depot.clone(),
            flow: flow.clone(),
            flow_type: flow_type.clone(),
            stage: String::new(),
        };
        if !self.build_editor_stands() {
            self.edit_repo_file(at, window, cx);
        }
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
        self.open_editor(at, digest, text.clone(), text, false, None, window, cx);
    }

    /// The editor of all, opened over `at` with `seed` typed in the field
    /// and the review standing over it where the editor opens with `review`;
    /// `repo` is the repository's file it is over, where it is one.
    #[allow(clippy::too_many_arguments)]
    fn open_editor(
        &mut self,
        at: EditAt,
        over_digest: String,
        over_text: String,
        seed: String,
        review: bool,
        repo: Option<RepoFile>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.repo_opening = None;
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
                self.editor_holds(cx);
                return;
            }
        }
        let seed = model::line_breaks(&seed);
        if review && !sendable(&over_text, &seed) {
            let words = format!("nothing to change: {} reads as that text does", at.words());
            return self.notice(words, cx);
        }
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
            EditAt::Prompt { depot, .. } if over_digest != STAGE_FILE_NONE => {
                Some(self.read_reach(depot, field.entity_id(), cx))
            }
            // No file yet: nothing else can read it.
            EditAt::Prompt { .. } | EditAt::RoleFile { .. } => Some(PromptReach {
                reads: Vec::new(),
                all: false,
            }),
            EditAt::StageFile(_) | EditAt::FlowFile { .. } => None,
        };
        self.stage_edit = Some(StageEdit {
            at: at.clone(),
            repo,
            over_digest,
            over_text,
            field,
            step,
            review: shown,
            typeback,
            sending: false,
            said: None,
            reach,
        });
        // What the last save of this file left is said again where the
        // editor is cancelled: its way back is still one.
        let kept =
            (self.stage_saved.as_ref()).is_some_and(|saved| at.file().is_some() && saved.at == at);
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
        match (edit.step, edit.gated() && !self.unlock_available()) {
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

    /// Ask Yardmaster, in the sheet's head: the yardmaster's line has the
    /// stage, the text as the field has it and how to answer, for the person to
    /// say what they want and send ([`model::stage_draft_words`]).
    pub(crate) fn ask_stage_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_ref() else {
            return;
        };
        let Some((at, stage)) = (edit.at.stage())
            .and_then(|at| Some((at, self.stage_read(at)?)))
            .filter(|_| !edit.sending)
        else {
            return;
        };
        let path = match &edit.repo {
            Some(repo) => repo.found.then_some(repo.path.as_str()),
            None => stage.stage_file.as_ref().map(|file| file.path.as_str()),
        };
        let words = model::stage_draft_words(
            &model::Discussed {
                depot: &at.depot,
                flow: &at.flow,
                stage: &at.stage,
                path,
                works: &model::build_works(stage).1,
                quote: None,
            },
            &edit.field.read(cx).value(),
        );
        if !self.show_line_chat(window, cx) {
            return;
        }
        let typed = self.line.read(cx).value().to_string();
        self.set_line_in_window(model::build_discuss_line(&typed, &words), Some(window), cx);
        window.focus(&self.line.focus_handle(cx), cx);
    }

    /// Review Change…, under a mail of the yardmaster's that holds a stage's
    /// file: Build on that flow, where the sheet opens at the review of the
    /// change it makes. Nothing is written before that review's Save.
    pub(crate) fn open_stage_draft(
        &mut self,
        draft: model::StageDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let Some(to) = model.draft_flow(&draft) else {
            return;
        };
        let model::Selected::Flow(depot, flow, flow_type) = to.clone() else {
            return;
        };
        let at = StageAt {
            depot,
            flow,
            flow_type,
            stage: draft.stage,
        };
        if !model.building() || model.selected() != Some(&to) || self.sheet_open() {
            self.next_act();
            self.set_mode(model::Mode::Timetable, window, cx);
            self.select(to, window, cx);
            self.set_flow_view(model::FlowView::Build, cx);
            // The conversation the press was in stands beside it, to go on
            // with, where the window has the room.
            self.change_in_window(Some(window), cx, |m| m.set_build_chat(true));
        }
        // The panel under the sheet is the stage's, where none of this flow's
        // is picked: what the save leaves is said there.
        let picked = (self.build_pick.as_ref()).is_some_and(|pick| {
            (&pick.depot, &pick.flow, &pick.flow_type) == (&at.depot, &at.flow, &at.flow_type)
        });
        if !picked {
            self.build_pick = Some(BuildPick {
                depot: at.depot.clone(),
                flow: at.flow.clone(),
                flow_type: at.flow_type.clone(),
                stage: at.stage.clone(),
            });
        }
        self.source_details = None;
        self.stage_proposal = Some(StageProposal {
            at,
            text: draft.text,
            asked: false,
        });
        cx.notify();
    }

    /// Brings a proposed stage file to its review once its editor can open: at
    /// each frame, since the line, and a repository's file, may have to be read
    /// first. It is let go as the person goes elsewhere or opens something over
    /// Build, so that no editor takes the keys of what they went to, where a form
    /// of Build's has them, which the window says, and where a read failed, which
    /// its own place says.
    pub(crate) fn sync_stage_proposal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(StageProposal { at, text, asked }) = self.stage_proposal.take() else {
            return;
        };
        let Some(model) = self.model.as_ref().filter(|model| {
            let flow =
                model::Selected::Flow(at.depot.clone(), at.flow.clone(), at.flow_type.clone());
            model.building() && model.selected() == Some(&flow)
        }) else {
            return;
        };
        if !self.opens_in_view(&at) {
            if self.layer_over().is_some_and(Layer::beside_talk) {
                let words = format!("finish or cancel the open form of {} first", at.flow);
                self.notice(words, cx);
            }
            return;
        }
        let waits = StageProposal {
            at: at.clone(),
            text: text.clone(),
            asked,
        };
        if model.line_now(&at.depot).is_none() {
            if model.line_notice().is_none() && !model.line_unserved() {
                self.stage_proposal = Some(waits);
            }
            return;
        }
        if self.repo_reading(&at) {
            self.stage_proposal = Some(waits);
            return;
        }
        if let Some(edit) = self.stage_edit_at(&at) {
            let typed = model::StageDraft {
                depot: at.depot.clone(),
                flow: at.flow.clone(),
                stage: at.stage.clone(),
                text: edit.field.read(cx).value().to_string(),
            };
            let kept = !edit.changed(cx) || model.holds_draft(&typed);
            if edit.sending || !kept {
                self.editor_holds(cx);
                return;
            }
            if !self.stage_edit_moved(edit) {
                return self.review_proposal(text, window, cx);
            }
            // The file is another by now: the change is to that one.
            self.stage_edit = None;
        }
        if asked {
            return;
        }
        let Some((editable, file)) = self.stage_flow_read(&at).map(|flow| {
            let stage = flow.stages.iter().find(|stage| stage.stage == at.stage);
            let editable = line_draft::texts_change(flow) && stage.is_some();
            (editable, stage.and_then(|stage| stage.stage_file.clone()))
        }) else {
            return;
        };
        if !editable {
            let words = format!("the stage file of {} cannot be changed here", at.stage);
            return self.notice(words, cx);
        }
        self.edit_stage_file(at.clone(), file.as_ref(), false, window, cx);
        if self.stage_edit_at(&at).is_some() {
            return self.review_proposal(text, window, cx);
        }
        self.stage_proposal = Some(StageProposal {
            asked: true,
            ..waits
        });
        cx.notify();
    }

    /// Puts a proposed text in the open editor, at the review of what it
    /// changes. One that changes nothing leaves the editor as it is.
    fn review_proposal(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_mut() else {
            return;
        };
        if !sendable(&edit.over_text, &text) {
            let words = "the proposed text is the one that stands".to_string();
            return self.notice(words, cx);
        }
        // The name typed for an earlier review does not confirm this text.
        edit.typeback
            .update(cx, |input, cx| input.set_value(String::new(), window, cx));
        edit.step = StageStep::Edit;
        edit.field.update(cx, |field, cx| {
            field.set_value(text, window, cx);
            field.set_cursor_position(Position::new(0, 0), window, cx);
        });
        self.review_stage_edit(window, cx);
        self.sheet_from_top();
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
    /// with the text and the yard's words. A repository's file is saved as a
    /// commit (`save_repo_file_in`), where the yard has that call. A depot's own
    /// role file passes no gate and has no name to type back: its save files
    /// a bead, which changes nothing until a builder's commit of it has passed
    /// review (`file_role_file_in`).
    pub(crate) fn confirm_stage_edit(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting() {
            return;
        }
        let Some(edit) = self.stage_edit.as_ref() else {
            return;
        };
        let proposed = edit.field.read(cx).value().to_string();
        if edit.step != StageStep::Review
            || edit.sending
            || (edit.repo.as_ref()).is_some_and(|repo| !repo.saves)
            || self.stage_edit_moved(edit)
            || self.stage_save_waits(edit)
            || !sendable(&edit.over_text, &proposed)
        {
            return;
        }
        if self.joins_draft(edit) {
            if self.line_filing {
                return;
            }
            let Some(at) = edit.at.stage().cloned() else {
                return;
            };
            let editor = edit.field.entity_id();
            self.shut_editor(editor, cx);
            let step = line_draft::Step::Text {
                stage: at.stage,
                text: proposed,
            };
            return self.draft_take(&at.depot, &at.flow_type, step, cx);
        }
        // The yardr of the yard that is open now: another may be by the time
        // the unlock is answered.
        let cli = match edit.adds_prompt() {
            false => None,
            true => {
                let held = match (model::first_prompt_held(&proposed), self.station_cli()) {
                    (None, Some(cli)) => Ok(cli),
                    (Some(why), _) => Err(format!("not saved: {why}")),
                    (None, None) => Err("not saved: no yardr of the yard's machine is here".into()),
                };
                match held {
                    Ok(cli) => Some(cli),
                    Err(said) => {
                        if let Some(edit) = self.stage_edit.as_mut() {
                            edit.said = Some(said);
                        }
                        return cx.notify();
                    }
                }
            }
        };
        let gated = edit.at.gated();
        let typed_back = gated && !self.unlock_available();
        if typed_back && edit.typeback.read(cx).value().trim() != edit.at.typeback_name().1 {
            let said = edit.at.typeback_mismatch();
            if let Some(edit) = self.stage_edit.as_mut() {
                edit.said = Some(said);
            }
            return cx.notify();
        }
        let (at, repo) = (edit.at.clone(), edit.repo.clone());
        let over_digest = edit.over_digest.clone();
        let (editor, typeback) = (edit.field.entity_id(), edit.typeback.clone());
        self.save_unsaid(&at);
        if let Some(edit) = self.stage_edit.as_mut() {
            edit.sending = true;
            edit.said = None;
        }
        cx.notify();
        let session = self.session;
        let reason = match &at {
            EditAt::StageFile(at) => unlock::stage_file_reason(&at.stage, &self.yard),
            EditAt::FlowFile { at, .. } => {
                unlock::flow_file_reason(&at.flow, &at.depot, &self.yard)
            }
            EditAt::Prompt { owner, .. } => {
                unlock::prompt_reason(owner.kind(), owner.name(), &self.yard)
            }
            // No gate stands before a role file's save: none is worded.
            EditAt::RoleFile { .. } => String::new(),
        };
        let go = move |this: &mut Self, session: u64, cx: &mut Context<Self>| match at {
            _ if let Some(repo) = repo => {
                this.save_repo_file_in(session, at, repo, proposed, editor, cx)
            }
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => {
                this.put_stage_file_in(session, at, over_digest, proposed, editor, cx)
            }
            EditAt::Prompt { depot, owner } => match cli {
                Some(cli) => {
                    let at = (depot, owner.name().to_string());
                    this.add_prompt_in(session, cli, at, proposed, editor, cx)
                }
                None => {
                    this.put_prompt_in(session, depot, owner, over_digest, proposed, editor, cx)
                }
            },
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
                    // A line read under the prompt had no file read again.
                    let depot = edit.at.depot().to_string();
                    this.repo_line_read(&depot, cx);
                }
                cx.notify();
            }),
        }
    }

    /// Saves a file of a repository, after the gate: the call is `DepotFile`
    /// with the text, `weighed`, over the commit the file was read at. A save
    /// the yard refuses keeps the editor with the text and the yard's words,
    /// and offers a bead. One that got no answer may have gone, so the file is
    /// read again, which says (`read_repo_again`). So it is after a refusal
    /// where an earlier save got no answer: that one may have landed since, and
    /// be what the yard refuses this one for.
    fn save_repo_file_in(
        &mut self,
        session: u64,
        at: EditAt,
        repo: RepoFile,
        proposed: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        let depot = at.depot().to_string();
        let sent = proposed.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| {
                client.save_depot_file(&depot, &repo.path, &proposed, &repo.read_at, me, true)
            },
            move |this, saved, cx| {
                let err = match saved {
                    Ok(saved) => {
                        let words = repo_saved_words(&saved, at.depot());
                        let saved = (saved.commit, sent, saved.warning);
                        return this.repo_saved(session, editor, at, words, saved, cx);
                    }
                    Err(err) => err,
                };
                let lost = model::answer_lost(&err);
                // A yard opened anew since is followed as another session, and
                // this one has no read left to settle the save by: the next
                // read of the line there does.
                let followed = this.session == session
                    || (this.held.values()).any(|held| held.session == session);
                let mut unsure = lost;
                let said = match lost {
                    true => format!("This may have been saved, no answer came: {err}"),
                    false => failed_words("saved", &err),
                };
                if let Some(edit) = this.edit_of(editor) {
                    edit.said = Some(said.clone());
                    if let Some(repo) = edit.repo.as_mut() {
                        repo.refused = !lost;
                        // A refusal leaves what an earlier save sent that got
                        // no answer.
                        if lost {
                            repo.sent = Some(sent);
                        }
                        unsure = repo.sent.is_some();
                        repo.unsettled |= unsure && !followed;
                    }
                    // Such a save is out still, until the file says.
                    edit.sending = unsure && followed;
                }
                cx.notify();
                if unsure && followed {
                    return this.read_repo_again(session, editor, None, cx);
                }
                if lost {
                    return this.repo_line_read(at.depot(), cx);
                }
                let answer = Err(said);
                // A yard that is not open any more is told of it in its toast.
                if this.session != session {
                    return this.save_answered_away(session, editor, answer, cx);
                }
                if let Some(notice) = this.save_unseen(&answer) {
                    this.say_in(session, notice, cx);
                }
                this.repo_line_read(at.depot(), cx);
            },
        );
    }

    /// File a Bead Instead: the text typed for a file of a repository, to be
    /// committed by a builder and reviewed, where the yard refused the save or
    /// has no call for it. Nothing changes until it has landed, so it passes
    /// no gate.
    fn file_repo_bead(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting() {
            return;
        }
        let Some(edit) = self.stage_edit.as_mut().filter(|edit| !edit.sending) else {
            return;
        };
        let Some(repo) = edit.repo.as_ref().filter(|repo| repo.offers_bead()) else {
            return;
        };
        let proposed = edit.field.read(cx).value().to_string();
        if !sendable(&edit.over_text, &proposed) {
            return;
        }
        let (path, flow_file) = (&repo.path, edit.at.stage().is_none());
        let title = match flow_file {
            true => format!("Update the flow in {path}"),
            false => format!("Update stage instructions in {path}"),
        };
        let mut body = model::repo_file_opening(path, &repo.read_at);
        if flow_file && !repo.saves {
            body.push_str(" The draft was written from the flow's stages, without the file's comments: keep those.");
        }
        body.push_str("\n\n");
        body.push_str(&model::markdown_block(&proposed));
        let (at, editor, session) = (edit.at.clone(), edit.field.entity_id(), self.session);
        edit.sending = true;
        edit.said = None;
        self.save_unsaid(&at);
        cx.notify();
        self.file_text_in(session, at, title, body, editor, cx);
    }

    /// Writes the file: the call is `PutStageFile` with the gate passed
    /// (`weighed`), over the digest the editor read it at. What the yard
    /// answers is the file as it now stands, with its warning where its
    /// `## Ask` is broken: the save went all the same.
    fn put_stage_file_in(
        &mut self,
        session: u64,
        at: StageAt,
        over_digest: String,
        proposed: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        let (flow, stage) = (at.flow.clone(), at.stage.clone());
        // A yard that takes a line whole takes the text with it, whatever the
        // flow is read from: it is the yard's own from then on.
        let whole = (self.model_in(session))
            .and_then(|m| m.flow_as_read(&at.depot, &at.flow_type))
            .filter(|flow| line_draft::saves_whole(flow))
            .map(|flow| line_draft::text_save(&at.depot, flow, &stage, &proposed, &over_digest));
        self.ask_in(
            session,
            cx,
            move |client, me| match whole {
                Some(save) => {
                    let flow = client.put_depot_flow(&save, me, true)?.unwrap_or_default();
                    let file = (flow.stages.into_iter())
                        .find(|at| at.stage == stage)
                        .and_then(|at| at.stage_file);
                    Ok((file.unwrap_or_default(), flow.name))
                }
                None => client
                    .put_stage_file(&flow, &stage, &proposed, &over_digest, me, true)
                    .map(|file| (file, String::new())),
            },
            move |this, saved, cx| {
                // The first save of a repository's flow makes the yard's own
                // of it, by another name.
                let named = saved.as_ref().ok().map(|(_, name)| name.clone());
                let named = named.filter(|name| !name.is_empty() && *name != at.flow);
                let saved = saved.map(|(file, _)| file);
                let answer = match &saved {
                    Ok(file) => Ok(saved_words(&file.warning)),
                    Err(err) => Err(failed_words("saved", err)),
                };
                // A yard that is not open any more is told of it in its toast.
                if this.session != session {
                    return this.save_answered_away(session, editor, answer, cx);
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
                        this.shut_editor(editor, cx);
                        this.stage_saved = Some(StageSaved {
                            digest: file.digest,
                            words: saved_line(&file.warning),
                            warning: file.warning,
                            at: EditAt::StageFile(StageAt {
                                flow: named.clone().unwrap_or_else(|| at.flow.clone()),
                                ..at.clone()
                            }),
                            bead: None,
                            prior: None,
                        });
                        if let (Some(name), Some(m)) = (&named, this.model.as_mut()) {
                            m.follow_rename(&at.flow, name);
                        }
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
                    return this.save_answered_away(session, editor, answer, cx);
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
                        this.shut_editor(editor, cx);
                        this.stage_saved = Some(StageSaved {
                            at: EditAt::Prompt {
                                depot: depot.clone(),
                                owner,
                            },
                            digest: prompt.digest,
                            words: saved_prompt_words(&prompt.prior_path),
                            warning: String::new(),
                            bead: None,
                            prior: None,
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
        let at = EditAt::RoleFile {
            depot,
            owner,
            found,
            commit,
        };
        self.file_text_in(session, at, title, body, editor, cx);
    }

    /// Files the bead that carries the text `editor` has for the file `at` of
    /// a repository, and says what became of it, as a save is said.
    fn file_text_in(
        &mut self,
        session: u64,
        at: EditAt,
        title: String,
        body: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        let depot = at.depot().to_string();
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
                    return this.save_answered_away(session, editor, answer, cx);
                }
                if let Some(notice) = this.save_unseen(&answer) {
                    this.say_in(session, notice, cx);
                }
                match filed {
                    Ok(bead) => {
                        this.shut_editor(editor, cx);
                        this.stage_saved = Some(StageSaved {
                            words: filed_words(&bead.id, &depot),
                            at,
                            digest: String::new(),
                            warning: String::new(),
                            bead: Some(bead.id),
                            prior: None,
                        });
                    }
                    Err(_) => {
                        if let Some(edit) = this.edit_of(editor) {
                            edit.sending = false;
                            edit.said = answer.err();
                        }
                        this.repo_line_read(at.depot(), cx);
                    }
                }
                cx.notify();
            },
        );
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
    pub(crate) fn stage_words(words: impl IntoElement, selector: String, color: gpui::Rgba) -> Div {
        div()
            .debug_selector(move || selector.clone())
            .text_size(rems(TYPE_BODY))
            .text_color(color)
            .child(words)
    }

    /// What went wrong, whole and as it was said, behind the mark of a fault.
    pub(crate) fn stage_fault(words: String, selector: String, palette: Palette) -> Div {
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
    /// controls — Edit…, or Add Instructions… where none stands, on every flow
    /// whose source the window knows (a repository's too, whose file is read
    /// first; a directory depot's names the file in its folder instead), and
    /// Restore Prior Text… where the yard kept the text before the last save;
    /// what the last save left; and why an Edit did not open. Where the flow's stage files come from is not said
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
        if source == StageSource::Directory && !line_draft::saves_whole(flow) {
            let path = model::line_stage_file_path(&flow.name, &stage.stage);
            section.push(
                Self::stage_words(
                    model::directory_file_words(flow, &path),
                    format!("{selector} folder"),
                    palette.faint,
                )
                .into_any_element(),
            );
        }
        let editing = self.stage_edit_at(at).is_some();
        let reading = self.repo_reading(at);
        if line_draft::texts_change(flow) && !editing {
            let mut controls = div().flex().flex_row().flex_wrap().gap_2();
            let held = self.line_stale() || reading;
            let (opens, shown) = (at.clone(), file.cloned());
            match file {
                Some(_) => {
                    controls = controls.child(
                        Self::stage_control(
                            format!("{selector} edit"),
                            if reading { READING } else { "Edit…" },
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
                            if reading {
                                READING
                            } else {
                                "Add Instructions…"
                            },
                            cx.listener(move |this, _, window, cx| {
                                this.edit_stage_file(opens.clone(), None, false, window, cx)
                            }),
                        )
                        .disabled(held),
                    );
                }
            }
            if let Some(file) = file
                && (line_draft::saves_whole(flow) || !matches!(source, StageSource::Repo(_)))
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
            if self.repo_prior(at).is_some() {
                let opens = at.clone();
                controls = controls.child(
                    Self::stage_control(
                        format!("{selector} restore"),
                        RESTORE,
                        cx.listener(move |this, _, window, cx| {
                            this.restore_repo_file(&opens, window, cx)
                        }),
                    )
                    .disabled(held),
                );
            }
            section.push(controls.into_any_element());
        }
        section.extend(self.stage_file_saved(at, stage, selector, palette, cx));
        (warning, section)
    }

    /// The last save, while the stage's file is the one it saved and no editor
    /// stands over it.
    fn stage_saved_at(&self, at: &StageAt, stage: &LineStage) -> Option<&StageSaved> {
        self.stage_saved.as_ref().filter(|saved| {
            saved.at.stage() == Some(at)
                && self.stage_edit_at(at).is_none()
                && (saved.digest.is_empty()
                    || (stage.stage_file.as_ref()).is_some_and(|file| file.digest == saved.digest))
        })
    }

    /// What the last save left, in a line under the file it saved, or why the
    /// file of an Edit was not read: in the drawer's section, and under
    /// Build's read of the file.
    pub(crate) fn stage_file_saved(
        &self,
        at: &StageAt,
        stage: &LineStage,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(unread) = self.repo_unread(at, selector, palette) {
            return Some(unread);
        }
        let saved = self.stage_saved_at(at, stage)?;
        Some(self.saved_said(saved, selector, palette, cx))
    }

    /// The line `saved` leaves: its words, with the yard's warning as one, or
    /// the bead that was filed, its id a link that opens it.
    fn saved_said(
        &self,
        saved: &StageSaved,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selector = format!("{selector} saved");
        let Some(bead) = saved.bead.as_ref() else {
            let words = saved.words.clone();
            return match saved.warning.is_empty() {
                true => Self::stage_words(words, selector, palette.faint).into_any_element(),
                false => Self::stage_fault(words, selector, palette).into_any_element(),
            };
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
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_x_1()
            .text_color(palette.faint)
            .debug_selector(move || selector.clone())
            .child("Filed")
            .child(link)
            .child(filed_after(saved.at.depot()))
            .text_size(rems(TYPE_BODY))
            .into_any_element()
    }

    /// Why the file of an Edit pressed at `at` was not read.
    fn repo_unread(&self, at: &StageAt, selector: &str, palette: Palette) -> Option<AnyElement> {
        let open = self.repo_opening.as_ref().filter(|open| open.at == *at)?;
        let selector = format!("{selector} unread");
        Some(Self::stage_fault(open.said.clone()?, selector, palette).into_any_element())
    }

    /// Where the flow is read from, in a few words: the same beside its name,
    /// on the narrow page and on the editor's sheet.
    pub(crate) fn editor_source(&self, flow: &LineFlow) -> String {
        model::line_source(flow).unwrap_or_else(|| match flow.source.is_empty() {
            true => "Source unknown".into(),
            false => capital(&flow.source),
        })
    }

    /// Whether the flow's source has more to say: a file it is read from, or
    /// one it stands in front of.
    fn has_line_details(flow: &LineFlow) -> bool {
        flow.shadows.is_some()
            || matches!(
                model::line_stage_source(flow),
                StageSource::Repo(_) | StageSource::Directory
            )
    }

    /// The flow Build stands on, where no editor is over it.
    fn building_flow(&self) -> Option<StageAt> {
        let model = self.model.as_ref().filter(|model| model.building())?;
        if self.build_editor_stands() || self.new_line_form().is_some() {
            return None;
        }
        match model.selected()? {
            model::Selected::Flow(depot, flow, flow_type) => Some(StageAt {
                depot: depot.clone(),
                flow: flow.clone(),
                flow_type: flow_type.clone(),
                stage: String::new(),
            }),
            _ => None,
        }
    }

    /// Whether what is said of the source of the flow that shows stands over
    /// Build.
    pub(crate) fn source_stands(&self) -> bool {
        // The sheet over a line has the same place, and the same keys.
        self.line_sheet_stands()
            || self.source_details.is_some()
                && self.building_flow().is_some_and(|at| {
                    self.source_details.as_ref() == Some(&at)
                        && self
                            .stage_flow_read(&at)
                            .is_some_and(Self::has_line_details)
                })
    }

    /// A press on the source, and its key: says where the flow is read from,
    /// or how its two sources differ, and, pressed again, shuts it.
    pub(crate) fn toggle_line_source(&mut self, cx: &mut Context<Self>) {
        if self.line_sheet_stands() {
            return;
        }
        let Some(at) = self.building_flow() else {
            return;
        };
        if (self.stage_flow_read(&at)).is_some_and(Self::has_line_details) {
            self.source_details = (self.source_details.as_ref() != Some(&at)).then_some(at);
            cx.notify();
        }
    }

    pub(crate) fn shut_line_source(&mut self, cx: &mut Context<Self>) {
        self.source_details = None;
        self.shut_line_sheet(cx);
        cx.notify();
    }

    /// The words of the flow's source, which say more at a press where there
    /// is more.
    pub(crate) fn source_trigger(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = div()
            .id(SOURCE_SPOT)
            .flex()
            .items_center()
            .gap_1()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(
                div()
                    .debug_selector(|| "build source words".into())
                    .child(self.editor_source(flow)),
            );
        if !Self::has_line_details(flow) || self.build_editor_stands() || self.line_sheet_stands() {
            return row.into_any_element();
        }
        let open = self.source_details.as_ref() == Some(&StageAt::of(depot, flow, ""));
        let title = match flow.shadows.is_some() {
            true => "Compare Sources",
            false => "Line Source",
        };
        let key = super::keys::spell("alt-s", super::MAC);
        let mark = match open {
            true => IconName::ChevronUp,
            false => IconName::ChevronDown,
        };
        let row = ui::tipped_row(row, SOURCE_SPOT, ui::tip_of(title, Some(key)))
            .debug_selector(|| "build source details".into())
            .hover(|style| style.text_color(palette.text))
            .child(Icon::new(mark).size(rems(TYPE_META)))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_line_source(cx)));
        // Where it stands is noted for the open float, which leaves a press
        // here to it. The float itself is Build's to place.
        let spots = &self.panel_spots;
        super::agents::kit_hang(div().child(row), SOURCE_SPOT.into(), spots, None)
            .into_any_element()
    }

    /// Under the flow's name: where it is read from, the Edit of its own file
    /// where that is a repository's (⌥F), and what the flow holds. Under
    /// that, for a directory depot's, the file in its folder; and what the
    /// last save of the flow's file left, with its way back, or why it was
    /// not read.
    pub(crate) fn flow_source_line(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let source = model::line_stage_source(flow);
        let at = StageAt::of(depot, flow, "");
        let edit = matches!(source, StageSource::Repo(_)).then(|| {
            let reading = self.repo_reading(&at);
            let held = reading || self.line_stale() || self.build_editor_stands();
            let opens = at.clone();
            let label = if reading { READING } else { EDIT_FLOW };
            let edit = ui::in_row(Self::stage_control(
                "build flow edit".into(),
                label,
                cx.listener(move |this, _, window, cx| {
                    this.edit_repo_file(opens.clone(), window, cx)
                }),
            ))
            .disabled(held);
            let key = super::keys::spell("alt-f", super::MAC);
            ui::tipped(edit, "build flow edit", ui::tip_of(EDIT_FLOW, Some(key)))
        });
        let quiet = |words: String| {
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        let line = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(self.source_trigger(depot, flow, palette, cx))
            .children(edit)
            .child(quiet("·".into()))
            .child(quiet(model::build_meta(flow)).debug_selector(|| "build meta".into()));
        let folder = (source == StageSource::Directory).then(|| {
            let file = model::line_flow_file(&flow.name);
            Self::stage_words(
                model::directory_file_words(flow, &file),
                "build flow folder".into(),
                palette.faint,
            )
        });
        let left = self.repo_unread(&at, "build flow", palette).or_else(|| {
            let saved = (self.stage_saved.as_ref()).filter(
                |saved| matches!(&saved.at, EditAt::FlowFile { at: of, .. } if *of == at),
            )?;
            Some(self.saved_said(saved, "build flow", palette, cx))
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(line)
            .children(folder)
            .children(left)
            .children(self.repo_restore(&at, "build flow", cx))
    }

    /// What a press on the flow's source says: which file of which depot it
    /// is, or where the yard keeps a copy in front of a file, how the two
    /// differ. None while it is shut.
    pub(crate) fn source_panel(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let at = StageAt::of(depot, flow, "");
        if self.source_details.as_ref() != Some(&at) || !Self::has_line_details(flow) {
            return None;
        }
        let heading = match flow.shadows.is_some() {
            true => "Compare Sources",
            false => "Line Source",
        };
        let key = super::keys::spell("escape", super::MAC);
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .text_size(rems(TYPE_TITLE))
            .font_weight(FontWeight::SEMIBOLD)
            .child(heading)
            .child(
                ui::in_row(ui::button_symbol(
                    "build compare close",
                    IconName::Close,
                    ui::tip_of("Close", Some(key)),
                ))
                .on_click(cx.listener(|this, _, _, cx| this.shut_line_source(cx))),
            );
        let body = div().flex().flex_col().min_h_0().gap_3().child(head);
        if let Some(shadow) = &flow.shadows {
            return Some(body.child(self.compare_source(depot, flow, shadow, palette, cx)));
        }
        let row = |title: &'static str, value: Div| {
            div()
                .flex()
                .items_baseline()
                .gap_3()
                .child(
                    div()
                        .w(rems(5.))
                        .flex_none()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(title),
                )
                .child(value.flex_1().min_w_0())
        };
        let code = |words: String, id: &'static str| {
            div()
                .debug_selector(move || id.into())
                .text_size(rems(TYPE_CODE))
                .when_some(select::mono(cx), |el, font| el.font_family(font))
                .child(words)
        };
        let (kind, revision) = match model::line_stage_source(flow) {
            StageSource::Repo(commit) => ("Repository", Some(commit)),
            _ => ("Directory", None),
        };
        let file = model::line_flow_file(&flow.name);
        Some(
            body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(row(
                        kind,
                        div().text_size(rems(TYPE_BODY)).child(depot.to_owned()),
                    ))
                    .child(row("File", code(file, "build source file")))
                    .children(
                        revision.map(|commit| row("Revision", code(commit, "build source origin"))),
                    ),
            ),
        )
    }

    /// Use This Text…, on a stage of the comparison: the review of the
    /// original's instructions over the yard copy's, as any other change of
    /// them. Nothing is written to the directory or the repository, and
    /// nothing at all before that review's Save.
    fn adopt_stage(&mut self, at: StageAt, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage_edit.is_some() || self.line_stale() {
            return;
        }
        let Some(flow) =
            (self.stage_flow_read(&at)).filter(|flow| flow.in_store() && flow.shadows.is_some())
        else {
            return;
        };
        let Some(seed) = (flow.repository_stages.iter())
            .find(|stage| stage.stage == at.stage)
            .and_then(|stage| stage.stage_file.as_ref())
            .map(|file| file.text.clone())
        else {
            return;
        };
        let Some(stage) = self.stage_read(&at) else {
            return;
        };
        let (digest, over) = stage.stage_file.as_ref().map_or_else(
            || (STAGE_FILE_NONE.to_string(), String::new()),
            |file| (file.digest.clone(), file.text.clone()),
        );
        if !sendable(&over, &seed) {
            return;
        }
        self.source_details = None;
        self.open_editor(
            EditAt::StageFile(at),
            digest,
            over,
            seed,
            true,
            None,
            window,
            cx,
        );
        self.sheet_from_top();
        cx.notify();
    }

    /// Shows the yardmaster's conversation: in its column beside Build where
    /// the window has the room, else as the row it has in Crew. Whether it is
    /// the conversation the line writes to now.
    pub(crate) fn show_line_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(model) = (self.model.as_ref()).filter(|model| model.can_write(model::YARDMASTER))
        else {
            return false;
        };
        self.source_details = None;
        if model.building() && model.room() {
            if !model.beside() {
                self.change_in_window(Some(window), cx, |m| m.set_build_chat(true));
            }
        } else {
            self.set_mode(model::Mode::Chat, window, cx);
            let to = model::Selected::Conversation(model::YARDMASTER.into());
            self.select(to, window, cx);
        }
        (self.model.as_ref()).is_some_and(|model| model.thread_name() == Some(model::YARDMASTER))
    }

    /// The yardmaster's conversation with `request` in its draft, under what
    /// is typed there already, and the keys in the line. Nothing is sent.
    pub(crate) fn open_line_chat(
        &mut self,
        request: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.show_line_chat(window, cx) {
            return;
        }
        let draft = self.line.read(cx).value().to_string();
        if !request.is_empty() && !draft.contains(&request) {
            let parted = if draft.is_empty() { "" } else { "\n\n" };
            self.set_line_in_window(format!("{draft}{parted}{request}"), Some(window), cx);
        }
        window.focus(&self.line.focus_handle(cx), cx);
        cx.notify();
    }

    /// How the yard's copy of a flow reads beside the file it stands in front
    /// of: the line and each stage's instructions, change by change, each of
    /// the latter with Use This Text…; and the two things to ask the
    /// yardmaster for, which only put words in its draft.
    fn compare_source(
        &self,
        depot: &str,
        flow: &LineFlow,
        shadow: &LineShadow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let quiet = |words: String, at: &'static str| {
            Self::stage_words(words, at.to_string(), palette.faint).text_size(rems(TYPE_META))
        };
        let (file, source) = (&shadow.file, &shadow.source);
        let target = match source == "repo (directory)" {
            true => "directory",
            false => "repository",
        };
        let available = !flow.repository_stages.is_empty();
        let summary = match (flow.differs_from_repo, available) {
            (false, _) => format!(
                "The files match. The yard copy stays active until you switch back to the {target}."
            ),
            (true, true) => {
                format!("Removed lines are in the yard copy. Added lines are in the {target}.")
            }
            (true, false) => format!(
                "The yard reports differences with the {target}. This yard version does not provide the original text."
            ),
        };
        let mut list = div()
            .id("compare sources")
            .debug_selector(|| "build compare".into())
            .flex_auto()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .text_size(rems(TYPE_BODY))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(Self::code_chip(
                        file.clone(),
                        "build source file".into(),
                        palette,
                        cx,
                    ))
                    .child(quiet(source.clone(), "build source origin")),
            )
            .child(quiet(summary, "build source summary"));
        if available {
            let local = model::line_flow_file_text(&flow.stages);
            let original = model::line_flow_file_text(&flow.repository_stages);
            if local != original {
                list = list.child("Line").child(self.stage_diff(
                    &Reviewed::of(&local, &original),
                    "build structure",
                    palette,
                    cx,
                ));
            }
        }
        for stage in flow.stages.iter().filter(|stage| stage.differs_from_repo) {
            let name = &stage.stage;
            let original = (flow.repository_stages.iter())
                .find(|of| of.stage == *name)
                .and_then(|of| of.stage_file.as_ref());
            let yard_text = stage.stage_file.as_ref().map_or("", |file| &file.text);
            let incoming = original.map_or("", |file| &file.text);
            let adopts =
                available && sendable(yard_text, incoming) && flow.in_store() && original.is_some();
            let adopt = adopts.then(|| {
                let at = StageAt::of(depot, flow, name);
                ui::in_row(Self::stage_control(
                    format!("build adopt {name}"),
                    "Use This Text…",
                    cx.listener(move |this, _, window, cx| {
                        this.adopt_stage(at.clone(), window, cx)
                    }),
                ))
                .disabled(self.line_stale())
            });
            list = list.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(format!("{name} · Stage instructions"))
                    .children(adopt),
            );
            if available {
                list = list.child(self.stage_diff(
                    &Reviewed::of(yard_text, incoming),
                    &format!("build incoming {name}"),
                    palette,
                    cx,
                ));
            }
        }
        // Where the yard takes a line whole, the row under the flow's source has
        // the ways between the two, and no command is needed.
        let whole = line_draft::saves_whole(flow);
        if !shadow.back.is_empty() && !whole {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(quiet("Restore with".into(), "build source restore"))
                    .child(Self::code_chip(
                        shadow.back.clone(),
                        "build source back".into(),
                        palette,
                        cx,
                    )),
            );
        }
        let asks = !whole && (self.model.as_ref()).is_some_and(|m| m.can_write(model::YARDMASTER));
        let ask = |at: &str, words: &str, request: String, cx: &mut Context<Self>| {
            ui::in_row(Self::stage_control(
                at.into(),
                words,
                cx.listener(move |this, _, window, cx| {
                    this.open_line_chat(request.clone(), window, cx)
                }),
            ))
        };
        let name = &flow.name;
        let adopt = (asks && flow.differs_from_repo).then(|| {
            let request = format!(
                "Please compare the yard line {name} in {depot} with {file} at {source}. Propose adopting its changes into the yard copy through Decide. Preserve unrelated local edits and keep the yard override active."
            );
            ask("build adopt request", "Adopt Entire Line…", request, cx)
        });
        let restore = (asks && !shadow.back.is_empty()).then(|| {
            let request = format!(
                "Please propose restoring {depot}’s {name} line to follow {file} at {source} again. Show the impact on open beads and ask for my approval in Decide before switching. Keep the current yard copy for recovery. The yard suggests `{}`.",
                shadow.back
            );
            ask("build restore request", "Restore Original Line…", request, cx)
        });
        if adopt.is_some() || restore.is_some() {
            list = list
                .child(
                    div()
                        .border_t_1()
                        .border_color(palette.line)
                        .pt_3()
                        .child("Ask Yardmaster"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(adopt)
                        .children(restore),
                )
                .child(quiet(
                    "These actions prepare a draft in chat for you to review and send.".into(),
                    "build source draft",
                ));
        }
        list
    }

    /// What a write weighs, in the yard's words: it stands with the button
    /// that makes it, as strong as a card's weight line.
    pub(crate) fn stage_weight(words: String, selector: String, palette: Palette) -> Div {
        Self::stage_words(words, selector, palette.text).font_weight(FontWeight::SEMIBOLD)
    }

    /// The name typed back where this window has no gate: what to type and
    /// why, and the field that takes it, the name and what is typed both in
    /// the code face, where each letter is told from its like. The name is no
    /// secret: it is the stage's, the flow's, the group's or the crew member's
    /// own, drawn as typed.
    pub(crate) fn stage_typeback(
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
    /// changes line by line, the weighty line (on a repository's flow with the
    /// commit the save makes), the stage's name to type back where no unlock is
    /// offered, and Cancel, Back to Edit and Save, with File a Bead Instead
    /// where a repository's file was refused or the yard cannot save one.
    /// Review… and Save are held while the text is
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
    /// buttons are then its last, past what they weigh. A flow file's is the
    /// same.
    pub(crate) fn file_sheet(
        &self,
        at: &EditAt,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.stage_editor(at, selector, true, palette, cx)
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

    /// The prompt's editor for Build's sheet, as `file_sheet` is the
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
    ) -> Option<AnyElement> {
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
            EditAt::StageFile(_) | EditAt::FlowFile { .. } => false,
        })?;
        Some(self.saved_said(saved, selector, palette, cx))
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
        let enabled = !edit.sending && !moved && sendable(&edit.over_text, &proposed);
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
        let mut buttons = self
            .clear_of_toast(div())
            .flex()
            .flex_wrap()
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
                        match at {
                            EditAt::Prompt { .. } => {
                                format!("This group has no prompt yet. {says}")
                            }
                            _ => format!("No file stands for this stage yet. {says}"),
                        },
                        words_id,
                        palette.faint,
                    )),
                    // Which text it stands over is the yard's to check, and
                    // under the pointer for who wants its digest.
                    _ => ui::tipped_row(
                        words.child(Self::stage_words(says, words_id.clone(), palette.faint)),
                        &words_id,
                        ui::tip_words(over_words(edit)),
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
                let restores = !proposed.is_empty()
                    && match &edit.repo {
                        Some(_) => (self.stage_saved.as_ref())
                            .filter(|saved| saved.at == *at)
                            .and_then(|saved| saved.prior.as_ref())
                            .is_some_and(|prior| model::line_breaks(&prior.text) == proposed),
                        None => (at.stage().and_then(|at| self.stage_read(at)))
                            .and_then(|stage| stage.stage_file.as_ref())
                            .is_some_and(|file| file.prior_text == proposed),
                    };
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
                // A role file's line stands in the weight's place and says
                // what the save does, with no weighty class: a bead is
                // filed, and no gate stands before it.
                // A repository's file names the commit it makes beside what it
                // weighs, and a yard that cannot save it says so there.
                let weighs = match at {
                    EditAt::StageFile(_) => SAVE_WEIGHT.to_string(),
                    EditAt::FlowFile { .. } => FLOW_WEIGHT.to_string(),
                    EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                        prompt_weight(owner)
                    }
                };
                let weight = match (&edit.repo, at) {
                    (_, EditAt::RoleFile { depot, .. }) => role_file_weight(depot),
                    (Some(repo), _) if !repo.saves => model::DEPOT_FILE_TOO_OLD.to_string(),
                    (Some(repo), _) => model::weight_line(
                        "code",
                        &format!(
                            "commits {} to the repository of {}, and {weighs}",
                            repo.path,
                            at.depot()
                        ),
                    ),
                    (None, _) => model::weight_line("code", &weighs),
                };
                // One that joins the changes of its line writes nothing yet:
                // the line's own save has the gate.
                let joins = self.joins_draft(edit);
                foot = foot.child(match joins {
                    true => Self::stage_words(
                        "Waits with the other changes of the line, until they are saved together.",
                        format!("{selector} review joins"),
                        palette.faint,
                    ),
                    false => {
                        Self::stage_weight(weight, format!("{selector} review weight"), palette)
                    }
                });
                let gated = edit.gated();
                if gated && !joins && !self.unlock_available() {
                    foot = foot.child(self.stage_typeback(
                        &edit.typeback,
                        at.typeback_line(),
                        at.typeback_name().1,
                        &format!("{selector} review"),
                        palette,
                        cx,
                    ));
                }
                buttons = buttons.child(
                    Self::stage_control(
                        format!("{selector} back"),
                        "Back to Edit",
                        cx.listener(|this, _, window, cx| this.back_to_stage_edit(window, cx)),
                    )
                    .disabled(edit.sending),
                );
                // Where the yard cannot save the file the bead is the one act.
                let saves = gated || !at.gated();
                if edit.repo.as_ref().is_some_and(RepoFile::offers_bead) {
                    let id = format!("{selector} bead");
                    let label = match (edit.sending, saves) {
                        (true, false) => "Filing…",
                        _ => "File a Bead Instead",
                    };
                    let button = match saves {
                        true => ui::button_bezel(id, label),
                        false => ui::button_filled(id, label),
                    };
                    buttons = buttons.child(
                        button
                            .disabled(edit.sending)
                            .on_click(cx.listener(|this, _, _, cx| this.file_repo_bead(cx))),
                    );
                }
                if saves {
                    buttons = buttons.child(
                        ui::button_filled(
                            format!("{selector} confirm"),
                            match joins {
                                true => ADD_TO_CHANGES,
                                false => at.save_label(edit.sending),
                            },
                        )
                        .disabled(!enabled)
                        .when(enabled, |el| {
                            el.on_click(cx.listener(|this, _, _, cx| this.confirm_stage_edit(cx)))
                        }),
                    );
                }
            }
        }
        if moved {
            foot = foot.child(Self::stage_words(
                match at {
                    EditAt::StageFile(_) | EditAt::FlowFile { .. } => EDITOR_MOVED,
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
        // The open depot's line is read again after a save, and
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
            line.child(div().flex_none().w(px(10.)).child(mark)).child(
                div()
                    .flex_1()
                    .min_w_0()
                    // The green is a mark's, and too light for words.
                    .when(kind == "added", |el| el.text_color(palette.text))
                    .child(body),
            ),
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
        let of = |flow: &str, stage: &str| StageAt {
            depot: "web".into(),
            flow: flow.into(),
            flow_type: String::new(),
            stage: stage.into(),
        };
        let flow = EditAt::FlowFile {
            at: of("the", ""),
            path: LINE_FILE.into(),
        };
        for (at, name) in [
            (EditAt::StageFile(of("default", "new")), "new"),
            (EditAt::StageFile(of("default", "stage's")), "stage's"),
            (
                EditAt::prompt("web", &PromptOwner::Crew("type".into())),
                "type",
            ),
            (flow, "the"),
        ] {
            let line = at.typeback_line();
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
            EditAt::prompt("yardr", &group).typeback_line(),
            "Type the group's name, builders, to save this weighty change"
        );
        assert_eq!(
            EditAt::prompt("yardr", &crew).typeback_line(),
            "Type the crew member's name, yardmaster, to save this weighty change"
        );
        assert_eq!(
            EditAt::prompt("yardr", &crew).typeback_mismatch(),
            "the crew member's name, yardmaster, was not typed back, so nothing was saved"
        );
        // The gate takes back the name of what is edited.
        let at = EditAt::prompt("yardr", &group);
        assert_eq!(
            (at.typeback_name(), at.depot()),
            (("group", "builders"), "yardr")
        );
        assert_eq!(at.words(), "the prompt of group builders");
        assert_eq!(at.stage(), None);
        let file = EditAt::StageFile(StageAt {
            depot: "yardr".into(),
            flow: "default".into(),
            flow_type: String::new(),
            stage: "review".into(),
        });
        assert_eq!(file.typeback_name(), ("stage", "review"));
        assert_eq!(file.words(), "the stage file of review");
        // A flow's own file is told by its flow, and is no stage's.
        let flow = EditAt::FlowFile {
            at: StageAt {
                stage: String::new(),
                ..file.stage().unwrap().clone()
            },
            path: ".yardr/flows/default.flow".into(),
        };
        assert_eq!(flow.typeback_name(), ("flow", "default"));
        assert_eq!(flow.words(), "the flow file of default");
        assert_eq!((flow.stage(), flow.prompt_of()), (None, None));
        assert!(flow.gated() && flow.file().is_some());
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

    /// The line after a save of a repository's file names the commit, its
    /// base and where it went, and says where the yard's own base is behind
    /// it and what the yard warns of.
    #[test]
    fn a_repository_save_names_its_commit_and_where_it_went() {
        let mut saved = DepotFileSaved {
            commit: "4f2c1ab9".repeat(5),
            base: "main".into(),
            pushed_to: "origin".into(),
            ..Default::default()
        };
        assert_eq!(
            repo_saved_words(&saved, "web"),
            "Saved: commit 4f2c1ab on main of web, pushed to origin."
        );
        saved.behind = true;
        saved.warning = "main has uncommitted changes".into();
        assert_eq!(
            repo_saved_words(&saved, "web"),
            "Saved: commit 4f2c1ab on main of web, pushed to origin. The yard follows it from its next fetch. Main has uncommitted changes"
        );
        let local = DepotFileSaved {
            commit: "4f2c1ab".into(),
            base: "trunk".into(),
            ..Default::default()
        };
        assert_eq!(
            repo_saved_words(&local, "web"),
            "Saved: commit 4f2c1ab on trunk of web, on this yard only."
        );
    }
}
