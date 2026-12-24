//! A stage file or a prompt edited in place, in the context drawer's tabs
//! and in Build's sheet: where a stage file's text comes from, what the
//! yard found wrong with its `## Ask`, and the one editor both draw. A stage
//! file is saved in the yard wherever it came from, with no mail, no card and
//! no commit (`PutDepotFlow` with that text alone): the editor's Review
//! changes shows the change line by line, Save passes the weighty gate (the
//! system's unlock, or the stage's name typed back where none is offered)
//! and only then writes, over the digests the flow and the file were read
//! at. A save that did not go keeps the text, and the line is read again
//! under it. Build's changes to a flow go the same way (`put_line_in`), and
//! the text of a stage that stands on the line alone is kept with them until
//! then. A group's prompt and a
//! crew member's are the same editor over another target (`EditAt`): the
//! gate takes back the group's or the member's name, and the write is
//! `PutPrompt`, the yard writing the prompt where it keeps it, with no card
//! either; a session already running keeps the prompt it started with. A
//! prompt is one file wherever it is read, so its editor says before Save…,
//! and again in the review, whose it is and every stage and crew member in
//! every depot that reads the same file (`PromptReach`): the `Line` of each
//! other depot, which the editor asks for once as it opens.
//! A prompt that is a depot's own role file is the repository's, which the
//! yard does not write to: its Edit is the same editor (`EditAt::RoleFile`),
//! and Confirm save files a bead in that depot with the new text whole
//! (`FileBead`), for a builder to commit, with no unlock and no name typed
//! back since nothing changes until that commit has passed review. The
//! prompt keeps the text the line read, which is the text in force, and a
//! line under it says which bead was filed and that the new text applies
//! once it lands.
//! The flow file of a depot's repository is edited where it is: Edit flow
//! file reads the file itself (`DepotFile`), and Save, through the same gate,
//! is one commit on the depot's base, over the commit it was read at. A save
//! the yard refuses, and a yard with no such call, leave a bead with the text
//! as the way on (`file_repo_bead`).

use std::borrow::Cow;

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, Focusable, FontWeight, SharedString, Window,
    div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState, Position, TextareaState},
};

use super::Footplate;
use super::line::sendable;
use super::ui::{input as kit_input, set_input_value, textarea as kit_textarea};
use super::words::plural;
use crate::api::{
    Client, DepotFile, DepotFileSaved, Error, FlowSave, Line, LineFlow, LinePrompt, LineStage,
    LineStageFile,
};
use crate::model::{
    self, DiffRow, LineDiff, PromptOwner, PromptUses, STAGE_FILE_NONE, StageSource,
};
use crate::select;
use crate::theme::{Palette, TYPE_CODE, TYPE_LABEL, TYPE_META};
use crate::unlock;

/// How many unchanged lines stand either side of a change in the review.
const DIFF_CONTEXT: usize = 3;

/// What the editor says before Save…: nothing is written by it, and what
/// follows is the review.
const EDITOR_WORDS: &str =
    "Save… shows the change line by line first. Nothing is written until you confirm it there.";

/// The same for a depot's own role file, whose save files a bead and writes
/// no prompt.
const ROLE_FILE_EDITOR_WORDS: &str =
    "Save… shows the change line by line first. Nothing is filed until you confirm it there.";

/// What the editor says of a file that changed under it. The text typed is
/// over the file that was read, so the yard would refuse it as stale.
const EDITOR_MOVED: &str = "This file changed since you read it, so Save is held. Copy your text if you want it, cancel, and edit again over the text that stands now.";

/// What the editor says where the line, read again under it, has another text
/// than the one it was opened over.
const EDITOR_FOLLOWED: &str = "The text in the yard changed since you opened this. What you typed is kept, and the review shows it against the text that stands now.";

/// What a save that got no answer says once the line, read again, shows that
/// it did not go.
pub(super) const NOT_LANDED: &str =
    "Not saved: no answer came, and the line read again does not have it.";

/// What the editor says before its text is kept with a stage that is not in
/// the yard yet.
const KEEP_WORDS: &str =
    "Not in the yard yet. This text is saved with the flow, from Review changes.";

/// What the editor says of a prompt that changed under it, as a stage file's
/// does.
const PROMPT_MOVED: &str = "This prompt changed since you read it, so Save is held. Copy your text if you want it, cancel, and edit again over the text that stands now.";

/// How many rows of where a prompt is used the editor draws before the rest
/// wait behind "and K more".
const REACH_ROWS: usize = 8;

/// What the editor says in the list's place while the lines of the other
/// depots are still being read.
const REACH_READING: &str = "reading where this is used…";

/// What the review says of what a save changes, as the weighty class the
/// yard words the cards' weight by: a stage file is what each session in
/// the stage reads when it starts.
const SAVE_WEIGHT: &str = "changes what every future session in this stage reads";

/// The same for a flow file.
const FLOW_WEIGHT: &str = "changes the stages and moves of every bead in this flow";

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

/// The file that holds every flow of a depot that has a line of its own.
const LINE_FILE: &str = ".yardr/line.yaml";

/// One stage of one flow of one depot: what an editor and a saved line stand
/// over. With no stage it is the flow itself.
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
/// both; what differs is what is written (`PutDepotFlow` or `PutPrompt`),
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
    fn typeback_line(&self) -> String {
        let (noun, name) = self.typeback_name();
        format!("type the {noun}'s name, {name}, to save this weighty change")
    }

    /// What the editor says where the field holds anything but that name:
    /// nothing was written.
    fn typeback_mismatch(&self) -> String {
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
    /// The flow's source as the line said it when the file was read: the
    /// line read again at another has the file read again too.
    pub(crate) source: String,
    /// The yard has the call: one from before it reads and saves no file.
    saves: bool,
    /// The file read again is gone or has another text than the one the
    /// editor opened over.
    moved: bool,
    /// The last save was refused, so a bead is offered beside another try.
    refused: bool,
}

impl RepoFile {
    fn offers_bead(&self) -> bool {
        self.refused || !self.saves
    }
}

/// An Edit that waits for its file to be read, or, with `said`, why it was
/// not.
pub(crate) struct RepoOpening {
    pub(crate) at: StageAt,
    pub(crate) said: Option<String>,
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

    /// What the change is, counted: the lines taken out and put in.
    fn words(&self) -> String {
        let lines = |n: usize| match n {
            1 => "1 line".to_string(),
            n => format!("{n} lines"),
        };
        format!(
            "{} taken out, {} put in",
            lines(self.taken_out),
            lines(self.put_in)
        )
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
    /// The file is a repository's; none for the yard's own files and for
    /// prompts.
    pub(crate) repo: Option<RepoFile>,
    /// What the save names as the file or prompt it is written over.
    pub(crate) over_digest: String,
    pub(crate) over_text: String,
    pub(crate) field: Entity<TextareaState>,
    pub(crate) step: StageStep,
    /// The stage stands on the line alone: its text is kept with Build's
    /// change to its flow (`Model::build_keep_text`) and saved with it.
    pub(crate) kept: bool,
    /// The yard has no call that saves the text, so a bead is offered.
    pub(crate) too_old: bool,
    /// The last save got no answer: the line read next says whether it went.
    lost: bool,
    /// The text it stands over is not the one it was opened over.
    followed: bool,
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
        self.at.gated() && !self.too_old && self.repo.as_ref().is_none_or(|repo| repo.saves)
    }

    /// Whether the way on is a bead that carries the text.
    fn offers_bead(&self) -> bool {
        self.too_old || self.repo.as_ref().is_some_and(RepoFile::offers_bead)
    }

    /// Whether the field holds more than the text the editor opened over.
    pub(crate) fn changed(&self, cx: &App) -> bool {
        self.field.read(cx).value() != model::line_breaks(&self.over_text)
    }
}

/// Where a save of a line came from: the editor over a stage's text, or
/// Build's review of a flow's changes.
#[derive(Clone)]
pub(super) enum SaveFrom {
    Editor(gpui::EntityId, StageAt),
    Build,
}

/// What the last save left under its stage file, flow or prompt, in words:
/// that it went and what the yard said of it. It stands while the file or
/// prompt is the one that was saved.
pub(crate) struct StageSaved {
    pub(crate) at: EditAt,
    /// The digest of the file or prompt as saved; empty where the words name
    /// a bead or a commit, which stay true of whatever the file reads since.
    pub(crate) digest: String,
    pub(crate) words: String,
    /// The yard's warning of the file saved, which the line says in warn;
    /// a prompt has none.
    pub(crate) warning: String,
    /// The bead a role file's save filed, whose id the line draws as a
    /// link: the save wrote nothing but that bead.
    pub(crate) bead: Option<String>,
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

/// What stands under a line whose change was filed as a bead, since the yard
/// cannot save it.
pub(super) fn line_filed_words(bead: &str) -> String {
    format!("Filed {bead} with the change. The line is as it was until that is done.")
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
        words.push_str(&saved.warning);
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

/// A depot whose line could not be read, named with the yard's words.
fn reach_unread(depot: &str, why: &str) -> String {
    format!("{depot}: not read ({why})")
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

    /// Whether the focus is in a field of the open editor, whose keys are
    /// text.
    pub(crate) fn stage_field_focused(&self, window: &Window, cx: &App) -> bool {
        self.stage_edit.as_ref().is_some_and(|edit| {
            edit.field.focus_handle(cx).is_focused(window)
                || edit.typeback.focus_handle(cx).is_focused(window)
        })
    }

    /// The flow as the line reads it now, by its name and type
    /// (`Model::line_flow`, which follows a flow a save renamed). None where
    /// the line is not read at the moment, or the flow is gone from it.
    pub(super) fn stage_flow_read(&self, at: &StageAt) -> Option<Cow<'_, LineFlow>> {
        self.model
            .as_ref()?
            .line_flow(&at.depot, &at.flow, &at.flow_type)
    }

    /// The stage as the line reads it now, by the name and type of its
    /// flow. None where the line is not read at the moment, or the flow or
    /// the stage is gone from it.
    fn stage_read(&self, at: &StageAt) -> Option<LineStage> {
        self.stage_flow_read(at)?
            .stages
            .iter()
            .find(|stage| stage.stage == at.stage)
            .cloned()
    }

    /// The line of `depot` was read: what is open over it follows it. The
    /// editor of a stage's text goes on over the text that stands now, so
    /// that a save that was refused as stale is one press from another try;
    /// one whose answer was lost learns whether it went.
    pub(crate) fn line_read_under(&mut self, depot: &str, cx: &mut Context<Self>) {
        self.context_follows(depot);
        self.repo_line_read(depot, cx);
        self.build_sheet_read(depot, cx);
        let Some(edit) = (self.stage_edit.as_ref())
            .filter(|edit| edit.repo.is_none() && !edit.sending && edit.at.depot() == depot)
        else {
            return;
        };
        let Some(mut at) = edit.at.stage().cloned() else {
            return;
        };
        let (editor, lost) = (edit.field.entity_id(), edit.lost);
        let typed = edit.field.read(cx).value().to_string();
        let Some(flow) = self.stage_flow_read(&at).map(Cow::into_owned) else {
            return;
        };
        let kept = (self.model.as_ref()).is_some_and(|m| m.build_unsaved(&flow, &at.stage));
        at.flow = flow.name.clone();
        let stage = flow.stages.iter().find(|stage| stage.stage == at.stage);
        let file = stage.and_then(|stage| stage.stage_file.as_ref());
        let (digest, text) = match file {
            Some(file) => (file.digest.clone(), file.text.clone()),
            None => (STAGE_FILE_NONE.to_string(), String::new()),
        };
        if lost && !kept && model::line_breaks(&text) == typed {
            self.shut_editor(editor, cx);
            let model = self.model.as_ref();
            let save = model.map(|m| m.stage_text_save(depot, &flow, &at.stage, &text, &digest));
            let warning = file.map_or(String::new(), |file| file.warning.clone());
            self.stage_saved = save.map(|save| StageSaved {
                words: model::saved_line_words(&save, Some(&flow), &warning),
                at: EditAt::StageFile(at),
                digest,
                warning,
                bead: None,
            });
            return cx.notify();
        }
        let gone = stage.is_none();
        let Some(edit) = self.stage_edit.as_mut() else {
            return;
        };
        edit.at = EditAt::StageFile(at);
        if edit.kept && !kept {
            edit.kept = false;
        }
        if std::mem::take(&mut edit.lost) {
            edit.said = Some(NOT_LANDED.to_string());
        }
        // The text of a stage on the line alone is the window's own.
        if edit.kept || gone || (digest == edit.over_digest && text == edit.over_text) {
            return cx.notify();
        }
        edit.followed = true;
        edit.over_digest = digest;
        edit.over_text = text;
        if edit.step == StageStep::Review {
            edit.review = Reviewed::of(&edit.over_text, &typed);
        }
        cx.notify();
    }

    /// The line of `depot` was read. Where an editor stands over a file of
    /// its repository and the repository moved on since, the file is read
    /// again, to say whether it changed with it.
    pub(crate) fn repo_line_read(&mut self, depot: &str, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_ref().filter(|e| e.at.depot() == depot) else {
            return;
        };
        let (Some(repo), Some(at)) = (&edit.repo, edit.at.file()) else {
            return;
        };
        let now = self.stage_flow_read(at).map(|flow| flow.source.clone());
        if let Some(now) = now.filter(|now| repo.saves && !edit.sending && *now != repo.source) {
            self.read_repo_again(Some(now), cx);
        }
    }

    /// Reads the open editor's file of a repository again: for the line's new
    /// `source`, or with none after a save that got no answer, which it
    /// settles. A file that reads as it did moves the commit a save is held
    /// to; another text holds Save, unless it is the one that was being
    /// saved, which then was.
    fn read_repo_again(&mut self, source: Option<String>, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_ref() else {
            return;
        };
        let Some(repo) = &edit.repo else {
            return;
        };
        let (editor, at, path) = (edit.field.entity_id(), edit.at.clone(), repo.path.clone());
        let (session, depot) = (self.session, at.depot().to_string());
        self.ask_in(
            session,
            cx,
            move |client, _| client.depot_file(&depot, &path),
            move |this, read, cx| {
                if this.session != session {
                    return;
                }
                let Some(edit) = this
                    .stage_edit
                    .as_mut()
                    .filter(|edit| edit.field.entity_id() == editor)
                else {
                    return;
                };
                let typed = edit.field.read(cx).value().to_string();
                if source.is_none() {
                    edit.sending = false;
                }
                if let (Ok(file), Some(repo)) = (read, edit.repo.as_mut()) {
                    let now = model::line_breaks(&file.text);
                    if source.is_none() && file.found && now == typed {
                        let words = format!(
                            "Saved: {} of {} reads as you wrote it, at commit {}.",
                            file.path,
                            at.depot(),
                            short_commit(&file.commit)
                        );
                        return this.repo_saved(session, editor, at, words, String::new(), cx);
                    }
                    repo.moved = !file.found || now != model::line_breaks(&edit.over_text);
                    if !repo.moved {
                        repo.read_at = file.commit;
                    }
                    if let Some(source) = source {
                        repo.source = source;
                    }
                }
                cx.notify();
            },
        );
    }

    /// A file of a repository was saved: the editor shuts, `words` stand
    /// under the file, and the line is read again.
    fn repo_saved(
        &mut self,
        session: u64,
        editor: gpui::EntityId,
        at: EditAt,
        words: String,
        warning: String,
        cx: &mut Context<Self>,
    ) {
        self.shut_editor(editor, cx);
        let depot = at.depot().to_string();
        self.stage_saved = Some(StageSaved {
            at,
            digest: String::new(),
            words,
            warning,
            bead: None,
        });
        self.change_in(session, cx, |m| m.reread_line(&depot));
        cx.notify();
    }

    /// Shuts the editor `editor`, where it still is the open one, after its
    /// save went. The field held the focus and is not drawn any more: esc is
    /// the window's.
    fn shut_editor(&mut self, editor: gpui::EntityId, cx: &mut Context<Self>) {
        if self
            .stage_edit
            .as_ref()
            .is_none_or(|edit| edit.field.entity_id() != editor)
        {
            return;
        }
        self.stage_edit = None;
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
    }

    /// Whether the line as read says the file or prompt `edit` was opened
    /// over is another now, or gone. A line not read at the moment (a read
    /// is on its way) says nothing.
    fn stage_edit_moved(&self, edit: &StageEdit) -> bool {
        if edit.repo.as_ref().is_some_and(|repo| repo.moved) {
            return true;
        }
        let Some(line) = self
            .model
            .as_ref()
            .and_then(|m| m.line_read_for(edit.at.depot()))
        else {
            return false;
        };
        match &edit.at {
            // The line's text of a repository's file has the operator's name
            // filled in, so it is no measure of the file (`repo_line_read`
            // reads that): only a flow that is the repository's no more, or a
            // stage gone from it, holds the save.
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } if edit.repo.is_some() => {
                self.stage_flow_read(at).is_none_or(|flow| {
                    !matches!(model::line_stage_source(&flow), StageSource::Repo(_))
                }) || !at.stage.is_empty() && self.stage_read(at).is_none()
            }
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => {
                !edit.kept
                    && model::line_stage_file_moved(&edit.over_digest, self.stage_read(at).as_ref())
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
    /// dropped for another's opening. Where the file came from makes no
    /// difference: a save puts the text in the yard.
    pub(crate) fn edit_stage_file(
        &mut self,
        at: StageAt,
        file: Option<&LineStageFile>,
        restore: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    /// Edit on the file of a flow of a depot's repository, which `at` names
    /// with no stage: the file is read at the tip of the depot's base, and
    /// the editor opens on that text, which has the comments the line's
    /// reading of it has not. A yard with no `DepotFile` opens on what the
    /// line read, and its review offers a bead. Another Edit pressed
    /// meanwhile drops this one.
    pub(crate) fn edit_repo_file(&mut self, at: StageAt, cx: &mut Context<Self>) {
        let Some(flow) = self.stage_flow_read(&at) else {
            return;
        };
        let source = flow.source.clone();
        let read_here = model::line_flow_file_text(&flow.stages);
        if self.editor_holds(cx) {
            return;
        }
        self.repo_opening = Some(RepoOpening {
            at: at.clone(),
            said: None,
        });
        cx.notify();
        let (session, handle) = (self.session, self.handle);
        let (depot, flow) = (at.depot.clone(), at.flow.clone());
        self.ask_in(
            session,
            cx,
            move |client, _| read_flow_file(client, &depot, &flow),
            move |this, read, cx| {
                let Some(opening) = this
                    .repo_opening
                    .as_mut()
                    .filter(|open| this.session == session && open.at == at && open.said.is_none())
                else {
                    return;
                };
                cx.notify();
                let (path, read_at, text, saves) = match read {
                    Ok(file) if file.found => (file.path, file.commit, file.text, true),
                    Ok(_) => {
                        opening.said = Some(format!(
                            "Not opened: {} has neither {} nor {LINE_FILE} now",
                            at.depot,
                            model::line_flow_file(&at.flow)
                        ));
                        return;
                    }
                    Err(err) if model::line_too_old(&err) => {
                        let path = model::line_flow_file(&at.flow);
                        let commit = source.strip_prefix("repo@").unwrap_or(&source);
                        (path, commit.to_string(), read_here, false)
                    }
                    Err(err) => {
                        opening.said = Some(format!("Not opened: {err}"));
                        return;
                    }
                };
                let at = EditAt::FlowFile {
                    at,
                    path: path.clone(),
                };
                let repo = RepoFile {
                    path,
                    read_at,
                    source,
                    saves,
                    moved: false,
                    refused: false,
                };
                let view = cx.entity();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        view.update(cx, |this, cx| {
                            if this.session != session {
                                return;
                            }
                            let (digest, seed) = (String::new(), text.clone());
                            this.open_editor(at, digest, text, seed, false, Some(repo), window, cx);
                        })
                    });
                });
            },
        );
    }

    /// Whether the open editor holds typed text, or a save on its way, so
    /// that no other opens over it: the window then says which to finish or
    /// cancel first.
    fn editor_holds(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(open) = self
            .stage_edit
            .as_ref()
            .filter(|open| open.changed(cx) || open.sending)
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
        let at = EditAt::over(depot, owner, over);
        let (digest, text) = (over.digest.clone(), over.text.clone());
        self.open_editor(at, digest, text.clone(), text, false, None, window, cx);
    }

    /// The editor of all of them, opened over `at` with `seed` typed in the
    /// field and the review standing over it where the editor opens with
    /// `review`; `repo` is the repository's file it is over, where it is one.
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
        if let Some(open) = self.stage_edit.as_ref()
            && open.at == at
            && !review
        {
            window.focus(&open.field.focus_handle(cx), cx);
            return;
        }
        if self.editor_holds(cx) {
            return;
        }
        // A stage on the line alone has no text in the yard to write over.
        let kept = at.stage().is_some_and(|stage| {
            let flow = self.stage_flow_read(stage);
            flow.zip(self.model.as_ref())
                .is_some_and(|(flow, model)| model.build_unsaved(&flow, &stage.stage))
        });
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
            EditAt::StageFile(_) | EditAt::FlowFile { .. } => None,
        };
        self.stage_edit = Some(StageEdit {
            repo,
            at: at.clone(),
            over_digest,
            over_text,
            field,
            step,
            kept,
            too_old: false,
            lost: false,
            followed: false,
            review: shown,
            typeback,
            sending: false,
            said: None,
            reach,
        });
        self.stage_saved = None;
        if review {
            self.show_stage_review(&at);
        }
        // Build's sheet opens at its top, however far down the page the Edit
        // was.
        if self.model.as_ref().is_some_and(model::Model::building) {
            self.decision.set_offset(gpui::point(px(0.), px(0.)));
        }
        self.focus_stage_step(window, cx);
        self.notice(String::new(), cx);
    }

    /// Asks the yard for the line of every depot it serves but `own`, the
    /// depot the prompt was read in, whose line the model holds, so that the
    /// editor `editor` can say where the prompt is used. One `Line` call for
    /// each depot, at once and off the window's thread; an answer lands in
    /// the editor that asked, and nowhere if that one is gone or the yard is
    /// another by then. Made as an editor opens and at no other time: there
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
                    if this.session != session {
                        return;
                    }
                    let Some(reach) = this
                        .stage_edit
                        .as_mut()
                        .filter(|edit| edit.field.entity_id() == editor)
                        .and_then(|edit| edit.reach.as_mut())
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
        let stands = self.context.as_ref().is_some_and(|open| match at {
            EditAt::StageFile(at) => open.stands_on(&at.depot, &at.flow, &at.flow_type, &at.stage),
            EditAt::FlowFile { .. } => false,
            EditAt::Prompt { depot, owner } | EditAt::RoleFile { depot, owner, .. } => {
                match (&open.subject, owner) {
                    (model::ContextSubject::Stage { depot: on, .. }, PromptOwner::Group(_)) => {
                        on == depot
                    }
                    (
                        model::ContextSubject::Crew { depot: on, member },
                        PromptOwner::Crew(whose),
                    ) => on == depot && member == whose,
                    _ => false,
                }
            }
        });
        if stands {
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

    /// Save…: the review of what the text typed changes, over the file or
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

    /// Keep, on the text of a stage that stands on the line alone: it is part
    /// of Build's change to the flow, and its review and gate are the flow's.
    fn keep_stage_text(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_ref().filter(|edit| edit.kept) else {
            return;
        };
        let typed = edit.field.read(cx).value().to_string();
        let (over, editor) = (edit.over_text.clone(), edit.field.entity_id());
        let Some(at) = edit.at.stage().filter(|_| sendable(&over, &typed)).cloned() else {
            return;
        };
        let Some(flow) = self.stage_flow_read(&at).map(Cow::into_owned) else {
            return;
        };
        self.shut_editor(editor, cx);
        self.change(cx, move |m| {
            m.build_keep_text(&at.depot, &flow, &at.stage, &over, &typed);
            Vec::new()
        });
    }

    /// Back to edit: the review left for the field, with what was typed.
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

    /// Confirm save: writes the text typed over the file or prompt the
    /// editor was opened over, once, through the weighty gate. Held while a
    /// save is on its way, while the yard is reconnecting (nothing is
    /// queued, so a write sent as the connection broke cannot go twice),
    /// while the file or prompt has moved under the editor, and while there
    /// is nothing to save. Where the system offers no unlock the stage's,
    /// group's or crew member's name is typed back first, and anything else
    /// sends nothing. A save the yard took closes the editor and reads the
    /// line again; one it refused, or that got no answer, leaves the editor
    /// with the text and the yard's words. A repository's file is saved as a
    /// commit (`save_repo_file_in`). A depot's own role file passes no gate
    /// and has no name to type back: its save files a bead, which changes
    /// nothing until a builder's commit of it has passed review
    /// (`file_role_file_in`).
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
            || edit.kept
            || edit.too_old
            || self
                .model
                .as_ref()
                .is_some_and(model::Model::line_rereading)
            || edit.repo.as_ref().is_some_and(|repo| !repo.saves)
            || self.stage_edit_moved(edit)
            || !sendable(&edit.over_text, &proposed)
        {
            return;
        }
        let gated = edit.at.gated();
        let typed_back = gated && !self.unlock_available();
        if typed_back && edit.typeback.read(cx).value().trim() != edit.at.typeback_name().1 {
            let said = edit.at.typeback_mismatch();
            if let Some(edit) = self.stage_edit.as_mut() {
                edit.said = Some(said);
            }
            return cx.notify();
        }
        let (at, over_digest) = (edit.at.clone(), edit.over_digest.clone());
        let (editor, typeback) = (edit.field.entity_id(), edit.typeback.clone());
        // What a stage's text is saved with is settled here, over the flow as
        // the person reviewed it, and not once the gate is passed.
        let save = at.stage().and_then(|at| {
            let flow = self.stage_flow_read(at)?;
            let model = self.model.as_ref()?;
            Some(model.stage_text_save(&at.depot, &flow, &at.stage, &proposed, &over_digest))
        });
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
            _ if this.stage_edit.as_ref().is_some_and(|e| e.repo.is_some()) => {
                this.save_repo_file_in(session, editor, cx)
            }
            EditAt::StageFile(at) => {
                if let Some(save) = save {
                    let flow = at.flow.clone();
                    this.put_line_in(session, save, flow, SaveFrom::Editor(editor, at), cx)
                }
            }
            // Its file is a repository's, saved above.
            EditAt::FlowFile { .. } => {}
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
            (true, false) => self.unlock_then(session, reason, cx, go, move |this, session, cx| {
                if session == this.session
                    && let Some(edit) = this.stage_edit.as_mut()
                    && edit.field.entity_id() == editor
                {
                    edit.sending = false;
                }
                cx.notify();
            }),
        }
    }

    /// Saves the open editor's file of a repository, after the gate: the call
    /// is `DepotFile` with the text, `weighed`, over the commit the file was
    /// read at. A save the yard refuses keeps the editor with the text and
    /// the yard's words, and offers a bead. One that got no answer may have
    /// gone, so the file is read again, which says.
    fn save_repo_file_in(&mut self, session: u64, editor: gpui::EntityId, cx: &mut Context<Self>) {
        let Some(edit) = self
            .stage_edit
            .as_mut()
            .filter(|edit| session == self.session && edit.field.entity_id() == editor)
        else {
            return;
        };
        let (at, text) = (edit.at.clone(), edit.field.read(cx).value().to_string());
        let Some(repo) = edit.repo.as_mut() else {
            return;
        };
        repo.refused = false;
        let repo = repo.clone();
        let depot = at.depot().to_string();
        self.ask_in(
            session,
            cx,
            move |client, me| {
                client.save_depot_file(&depot, &repo.path, &text, &repo.read_at, me, true)
            },
            move |this, saved, cx| {
                if this.session != session {
                    return;
                }
                let err = match saved {
                    Ok(saved) => {
                        let words = repo_saved_words(&saved, at.depot());
                        return this.repo_saved(session, editor, at, words, saved.warning, cx);
                    }
                    Err(err) => err,
                };
                let lost = model::answer_lost(&err);
                if let Some(edit) = this
                    .stage_edit
                    .as_mut()
                    .filter(|edit| edit.field.entity_id() == editor)
                {
                    edit.sending = lost;
                    edit.said = Some(match lost {
                        true => format!("This may have been saved, no answer came: {err}"),
                        false => format!("Not saved: {err}"),
                    });
                    if let Some(repo) = edit.repo.as_mut() {
                        repo.refused = !lost;
                    }
                    if lost {
                        this.read_repo_again(None, cx);
                    }
                }
                cx.notify();
            },
        );
    }

    /// Saves a line, after the gate: the call is `PutDepotFlow` with `save`,
    /// `weighed`, whichever of the two it came from. A save the yard took is
    /// in force: what it was made from is let go, the line shows the flow the
    /// yard answered, which may have another name now, and is read again. One
    /// that did not go keeps everything typed under the yard's words, and the
    /// line is read again under it: the yard may have said that something
    /// moved, or, with no answer, have taken it.
    pub(super) fn put_line_in(
        &mut self,
        session: u64,
        save: FlowSave,
        flow: String,
        from: SaveFrom,
        cx: &mut Context<Self>,
    ) {
        let sent = save.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| client.put_depot_flow(&sent, me, true),
            move |this, saved, cx| {
                let depot = save.depot.clone();
                let saved = match saved {
                    Ok(saved) => saved,
                    Err(err) => {
                        if this.session != session {
                            return;
                        }
                        this.line_not_saved(&from, &err);
                        if !model::line_too_old(&err) {
                            this.change_in(session, cx, |m| m.reread_line(&depot));
                        }
                        return cx.notify();
                    }
                };
                this.change_in(session, cx, |m| {
                    m.flow_saved(&depot, &flow, &save, saved.as_ref());
                    m.reread_line(&depot)
                });
                // A yard that is not open any more shows nothing of this.
                if this.session != session {
                    return;
                }
                let name = saved.as_ref().map_or(&flow, |flow| &flow.name).clone();
                this.follow_flow_name(&depot, &save.bead_type, &name);
                this.line_saved(&save, saved.as_ref(), name, &from, cx);
            },
        );
    }

    /// Says what a save the yard took left, under the stage or the flow it
    /// was of, and shuts what it was made in.
    pub(super) fn line_saved(
        &mut self,
        save: &FlowSave,
        saved: Option<&LineFlow>,
        flow: String,
        from: &SaveFrom,
        cx: &mut Context<Self>,
    ) {
        let file = |stage: &str| {
            let stages = &saved?.stages;
            stages.iter().find(|s| s.stage == stage)?.stage_file.clone()
        };
        let warnings: Vec<String> = save
            .files
            .iter()
            .filter_map(|sent| file(&sent.stage))
            .map(|file| file.warning)
            .filter(|warning| !warning.is_empty())
            .collect();
        let warning = warnings.join(" ");
        let (stage, digest) = match from {
            SaveFrom::Editor(editor, at) => {
                self.shut_editor(*editor, cx);
                let digest = file(&at.stage).map_or(String::new(), |file| file.digest);
                (at.stage.clone(), digest)
            }
            SaveFrom::Build => (String::new(), String::new()),
        };
        self.stage_saved = Some(StageSaved {
            at: EditAt::StageFile(StageAt {
                depot: save.depot.clone(),
                flow,
                flow_type: save.bead_type.clone(),
                stage,
            }),
            digest,
            words: model::saved_line_words(save, saved, &warning),
            warning,
            bead: None,
        });
        if matches!(from, SaveFrom::Build) {
            self.build_sheet_on(&save.depot, cx);
        }
        cx.notify();
    }

    /// Says that a change the yard could not save was filed as a bead, under
    /// the flow it is of.
    pub(super) fn line_filed_as(&mut self, save: &FlowSave, flow: String, bead: String) {
        self.stage_saved = Some(StageSaved {
            at: EditAt::StageFile(StageAt {
                depot: save.depot.clone(),
                flow,
                flow_type: save.bead_type.clone(),
                stage: String::new(),
            }),
            digest: String::new(),
            words: line_filed_words(&bead),
            warning: String::new(),
            bead: Some(bead),
        });
    }

    /// Says why a save did not go, where it was made.
    fn line_not_saved(&mut self, from: &SaveFrom, err: &Error) {
        let said = model::save_failed_words(err);
        let (too_old, lost) = (model::line_too_old(err), model::answer_lost(err));
        match from {
            SaveFrom::Editor(editor, _) => {
                let edit = self.stage_edit.as_mut();
                if let Some(edit) = edit.filter(|edit| edit.field.entity_id() == *editor) {
                    edit.sending = false;
                    edit.said = Some(said);
                    (edit.too_old, edit.lost) = (too_old, lost);
                }
            }
            SaveFrom::Build => {
                if let Some(sheet) = self.build_cards.as_mut() {
                    sheet.sending = false;
                    sheet.said = Some(said);
                    (sheet.too_old, sheet.lost) = (too_old, lost);
                }
            }
        }
    }

    /// The flow of `depot`'s beads of the type `kind` is `name` now: what
    /// stands open on a stage of it goes on standing there.
    fn follow_flow_name(&mut self, depot: &str, kind: &str, name: &str) {
        if let Some(pick) = &mut self.build_pick
            && (pick.depot.as_str(), pick.flow_type.as_str()) == (depot, kind)
        {
            pick.flow = name.to_string();
        }
        if let Some(plus) = &mut self.build_plus
            && (plus.depot.as_str(), plus.flow_type.as_str()) == (depot, kind)
        {
            plus.flow = name.to_string();
        }
        self.context_follows(depot);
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
                // A yard that is not open any more shows nothing of this.
                if this.session != session {
                    return;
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
                        });
                        // The line as the yard holds it now: the prompt, its
                        // digest and the file it is read from.
                        this.change_in(session, cx, |m| m.reread_line(&depot));
                    }
                    Err(err) => {
                        if mine(this)
                            && let Some(edit) = this.stage_edit.as_mut()
                        {
                            edit.sending = false;
                            edit.said = Some(prompt_failed_words(&err));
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
        self.file_review_bead(
            session,
            EditAt::RoleFile {
                depot,
                owner,
                found,
                commit,
            },
            title,
            body,
            editor,
            cx,
        );
    }

    /// File a bead, on a stage's text the yard has no call to save: the bead
    /// carries it whole, for a builder to put in force. Nothing changes until
    /// then, so it passes no gate.
    fn file_text_bead(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting() {
            return;
        }
        let Some(edit) = (self.stage_edit.as_ref()).filter(|edit| edit.too_old && !edit.sending)
        else {
            return;
        };
        let text = edit.field.read(cx).value().to_string();
        let (at, digest) = (edit.at.clone(), edit.over_digest.clone());
        let editor = edit.field.entity_id();
        let bead = at.stage().and_then(|at| {
            let flow = self.stage_flow_read(at)?;
            let model = self.model.as_ref()?;
            let save = model.stage_text_save(&at.depot, &flow, &at.stage, &text, &digest);
            Some(model::flow_save_bead(&save, &flow))
        });
        let Some((title, body)) = bead else {
            return;
        };
        if let Some(edit) = self.stage_edit.as_mut() {
            edit.sending = true;
            edit.said = None;
        }
        self.file_review_bead(self.session, at, title, body, editor, cx);
        cx.notify();
    }

    /// File a bead instead: the text typed for a file of a repository, to be
    /// committed by a builder and reviewed, where the yard refused the save
    /// or has no call for it. Nothing changes until it has landed, so it
    /// passes no gate.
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
        let path = &repo.path;
        let title = format!("Update the flow in {path}");
        let mut body = format!(
            "Create or update `{path}` in a reviewed commit. Compare the draft below with the repository at {} and preserve unrelated changes since then. Leave the yard configuration unchanged.",
            repo.read_at
        );
        if !repo.saves {
            body.push_str(" The draft was written from the flow's stages, without the file's comments: keep those.");
        }
        body.push_str("\n\n");
        body.push_str(&model::markdown_block(edit.field.read(cx).value().as_ref()));
        let (at, editor) = (edit.at.clone(), edit.field.entity_id());
        edit.sending = true;
        edit.said = None;
        self.file_review_bead(self.session, at, title, body, editor, cx);
        cx.notify();
    }

    fn file_review_bead(
        &mut self,
        session: u64,
        at: EditAt,
        title: String,
        body: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        let depot = at.depot().to_owned();
        let project = depot.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| client.file_bead(&title, &body, &project, me),
            move |this, filed, cx| {
                // A yard that is not open any more shows nothing of this.
                if this.session != session {
                    return;
                }
                let mine = |this: &Self| {
                    this.stage_edit
                        .as_ref()
                        .is_some_and(|edit| edit.field.entity_id() == editor)
                };
                match filed {
                    Ok(bead) => {
                        this.shut_editor(editor, cx);
                        this.stage_saved = Some(StageSaved {
                            words: match (&at, at.file()) {
                                (EditAt::StageFile(_), _) => line_filed_words(&bead.id),
                                (_, Some(_)) => format!(
                                    "Filed {} for repository review. The yard configuration is unchanged.",
                                    bead.id
                                ),
                                (_, None) => filed_words(&bead.id, &depot),
                            },
                            at,
                            digest: String::new(),
                            warning: String::new(),
                            bead: Some(bead.id),
                        });
                    }
                    Err(err) => {
                        if mine(this)
                            && let Some(edit) = this.stage_edit.as_mut()
                        {
                            edit.sending = false;
                            edit.said = Some(failed_words("filed", &err));
                        }
                    }
                }
                cx.notify();
            },
        );
    }

    pub(super) fn stage_control(
        selector: String,
        text: &str,
        _palette: Palette,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Button {
        Button::new(SharedString::from(selector.clone()))
            .outline()
            .label(text.to_string())
            .debug_selector(move || selector.clone())
            .on_click(click)
    }

    /// A line of the section's words, in the size of the surface it is
    /// drawn on: the drawer's meta where `drawer`, small text where not.
    fn stage_words(
        words: impl IntoElement,
        selector: String,
        color: gpui::Rgba,
        drawer: bool,
    ) -> Div {
        let line = div()
            .debug_selector(move || selector.clone())
            .text_color(color);
        match drawer {
            true => line.text_size(rems(TYPE_META)),
            false => line.text_sm(),
        }
        .child(words)
    }

    /// A file or a command on the `code` ground, in the code face, as a path
    /// stands on Build's sheet.
    fn code_chip(text: String, selector: String, palette: Palette, cx: &mut Context<Self>) -> Div {
        let mut chip = div()
            .debug_selector(move || selector.clone())
            .flex_none()
            .px(px(6.))
            .rounded_sm()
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
    /// of its `## Ask`, where it has one, in warn; the
    /// controls — Edit, or Add stage file where none stands, on every flow
    /// whose source the window knows, and Restore prior text… where the yard
    /// kept the text before the last save; and what the last save left. Where the flow's stage files come from is not said
    /// here: it is said once, on the flow's top line (`flow_source_line`).
    /// `selector` is where the section's parts are found, and `drawer` the
    /// text size of the surface it stands on. The context drawer and Build
    /// draw it, each over its own head and text.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stage_file_source(
        &self,
        at: &StageAt,
        flow: &LineFlow,
        stage: &LineStage,
        selector: &str,
        drawer: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (warning, rest) =
            self.stage_file_parts(at, flow, stage, selector, drawer, true, palette, cx);
        let section: Vec<AnyElement> = warning.into_iter().chain(rest).collect();
        (!section.is_empty()).then(|| div().flex().flex_col().gap_1().children(section))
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
        drawer: bool,
        open: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Vec<AnyElement>) {
        let source = model::line_stage_source(flow);
        let file = stage.stage_file.as_ref();
        let saved = self.saved_at(at);
        // The warning right under the head, unless the line of the save
        // that was just made says it already, and stands where it is read.
        let mut warning = None;
        if let Some(file) = file
            && !file.warning.is_empty()
            && !(open && saved.is_some_and(|saved| saved.warning == file.warning))
        {
            warning = Some(
                Self::stage_words(
                    file.warning.clone(),
                    format!("{selector} warning"),
                    palette.warn,
                    drawer,
                )
                .into_any_element(),
            );
        }
        if !open {
            return (warning, Vec::new());
        }
        let mut section: Vec<AnyElement> = Vec::new();
        let editing = self.stage_edit_at(at).is_some();
        if source.editable() && !editing {
            let mut controls = div().flex().flex_row().flex_wrap().gap_2();
            let (opens, shown) = (at.clone(), file.cloned());
            match file {
                Some(_) => {
                    controls = controls.child(Self::stage_control(
                        format!("{selector} edit"),
                        "Edit",
                        palette,
                        cx.listener(move |this, _, window, cx| {
                            this.edit_stage_file(opens.clone(), shown.as_ref(), false, window, cx)
                        }),
                    ));
                }
                None => {
                    controls = controls.child(Self::stage_control(
                        format!("{selector} add"),
                        match drawer {
                            true => "Add instructions",
                            false => "Add stage file",
                        },
                        palette,
                        cx.listener(move |this, _, window, cx| {
                            this.edit_stage_file(opens.clone(), None, false, window, cx)
                        }),
                    ));
                }
            }
            if let Some(file) = file
                && !file.prior_text.is_empty()
                && file.prior_text != file.text
            {
                let (opens, shown) = (at.clone(), file.clone());
                controls = controls.child(Self::stage_control(
                    format!("{selector} restore"),
                    "Restore prior text…",
                    palette,
                    cx.listener(move |this, _, window, cx| {
                        this.edit_stage_file(opens.clone(), Some(&shown), true, window, cx)
                    }),
                ));
            }
            section.push(controls.into_any_element());
        }
        if let Some(saved) = saved {
            section.push(
                Self::saved_line(saved, format!("{selector} saved"), palette, drawer)
                    .into_any_element(),
            );
        }
        (warning, section)
    }

    /// What the last save at `at` left, while the file it saved still stands.
    fn saved_at(&self, at: &StageAt) -> Option<&StageSaved> {
        self.stage_saved.as_ref().filter(|saved| {
            saved.at.file() == Some(at)
                && (saved.digest.is_empty()
                    || self
                        .stage_read(at)
                        .and_then(|stage| stage.stage_file)
                        .is_some_and(|file| file.digest == saved.digest))
        })
    }

    /// What the last save left, in red where the yard warns of the file.
    fn saved_line(saved: &StageSaved, selector: String, palette: Palette, drawer: bool) -> Div {
        let color = match saved.warning.is_empty() {
            true => palette.faint,
            false => palette.warn,
        };
        Self::stage_words(saved.words.clone(), selector, color, drawer)
    }

    /// Whether an Edit pressed at `at` waits for its file to be read.
    pub(super) fn repo_reading(&self, at: &StageAt) -> bool {
        self.repo_opening
            .as_ref()
            .is_some_and(|open| open.at == *at && open.said.is_none())
    }

    /// Why the file of an Edit pressed at `at` was not read.
    fn repo_unread(
        &self,
        at: &StageAt,
        selector: String,
        palette: Palette,
        drawer: bool,
    ) -> Option<Div> {
        let open = self.repo_opening.as_ref().filter(|open| open.at == *at)?;
        Some(Self::stage_words(
            open.said.clone()?,
            selector,
            palette.warn,
            drawer,
        ))
    }

    /// What stands under a stage's text and under the flow in Build: why the
    /// Edit of the flow's file did not open, or what the last save left.
    pub(super) fn line_said(&self, at: &StageAt, selector: &str, palette: Palette) -> Option<Div> {
        self.repo_unread(at, format!("{selector} unread"), palette, true)
            .or_else(|| {
                Some(Self::saved_line(
                    self.saved_at(at)?,
                    format!("{selector} saved"),
                    palette,
                    true,
                ))
            })
    }

    /// The same source is shown beside the track, on the narrow page
    /// and in the sheet.
    pub(super) fn editor_source(&self, flow: &LineFlow) -> String {
        model::line_source(flow).unwrap_or_else(|| match flow.source.is_empty() {
            true => "Source unknown".into(),
            false => flow.source.clone(),
        })
    }

    /// Whether the flow's source has a panel: a file it is read from, or one
    /// it stands in front of.
    fn has_line_details(flow: &LineFlow) -> bool {
        flow.shadows.is_some()
            || matches!(
                model::line_stage_source(flow),
                StageSource::Repo(_) | StageSource::Directory
            )
    }

    /// The flow Build stands on, where no editor, view of cards or read of
    /// a file is in the way.
    fn building_flow(&self) -> Option<StageAt> {
        if self.stage_edit.is_some() || self.build_cards.is_some() {
            return None;
        }
        let (depot, flow, flow_type) = self.model.as_ref()?.build_place()?;
        let at = StageAt {
            depot: depot.to_string(),
            flow: flow.to_string(),
            flow_type: flow_type.to_string(),
            stage: String::new(),
        };
        // Under the name the line has for it.
        let flow = self.stage_flow_read(&at)?.name.clone();
        Some(StageAt { flow, ..at })
    }

    /// Edit on the flow's own file, by its key.
    pub(super) fn edit_flow_file(&mut self, cx: &mut Context<Self>) {
        if let Some(at) = self.building_flow().filter(|at| {
            self.stage_flow_read(at)
                .is_some_and(|flow| matches!(model::line_stage_source(&flow), StageSource::Repo(_)))
        }) {
            self.edit_repo_file(at, cx);
        }
    }

    pub(super) fn toggle_line_source(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.building_flow() else {
            return;
        };
        if self
            .stage_flow_read(&at)
            .is_some_and(|flow| Self::has_line_details(&flow))
        {
            self.source_details = (self.source_details.as_ref() != Some(&at)).then_some(at);
            cx.notify();
        }
    }

    pub(super) fn source_trigger(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let said = self.editor_source(flow);
        let expanded = self.source_details.as_ref() == Some(&StageAt::of(depot, flow, ""));
        let tip = if flow.shadows.is_some() {
            "Compare sources  ·  Alt+S"
        } else {
            "Line source  ·  Alt+S"
        };
        let label = div()
            .debug_selector(|| "build source words".into())
            .child(said);
        div()
            .id("build source")
            .flex()
            .items_center()
            .gap_1()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(label)
            .when(
                Self::has_line_details(flow)
                    && self.stage_edit.is_none()
                    && self.build_cards.is_none(),
                |el| {
                    el.when(!expanded, |el| {
                        el.tooltip(move |w, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(tip).build(w, cx)
                        })
                    })
                    .debug_selector(|| "build source details".into())
                    .cursor_pointer()
                    .hover(|style| style.text_color(palette.text))
                    .child(super::ui::note_chevron(expanded, palette.faint))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if expanded {
                            this.source_details = None;
                            cx.notify();
                        } else {
                            this.toggle_line_source(cx);
                        }
                    }))
                },
            )
    }

    /// The flow's top line: its source, the Edit of its own file where that
    /// is a repository's, and what the flow holds; under it what the last
    /// save of the flow or of that file left.
    pub(super) fn flow_source_line(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let at = StageAt::of(depot, flow, "");
        let source = model::line_stage_source(flow);
        let reading = self.repo_reading(&at);
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(self.source_trigger(depot, flow, palette, cx))
            .when(matches!(source, StageSource::Repo(_)), |row| {
                let opens = at.clone();
                row.child(
                    Self::stage_control(
                        "build flow edit".into(),
                        if reading {
                            "Reading…"
                        } else {
                            "Edit flow file"
                        },
                        palette,
                        cx.listener(move |this, _, _, cx| this.edit_repo_file(opens.clone(), cx)),
                    )
                    .small()
                    .tooltip("Edit the flow file  ·  Alt+F")
                    .disabled(reading || self.stage_edit.is_some() || self.build_cards.is_some()),
                )
            })
            .child(Self::stage_words(
                format!("·  {}", model::build_meta(flow)),
                "build meta".into(),
                palette.faint,
                true,
            ));
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(row)
            .children(self.line_said(&at, "build flow", palette))
    }

    pub(super) fn source_panel(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let at = StageAt::of(depot, flow, "");
        if self.source_details.as_ref() != Some(&at) {
            return None;
        }
        let heading = match flow.shadows.is_some() {
            true => "Compare sources",
            false => "Line source",
        };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .text_size(rems(crate::theme::TYPE_TITLE))
            .font_weight(FontWeight::SEMIBOLD)
            .child(heading)
            .child(
                Button::new("build compare close")
                    .debug_selector(|| "build compare close".into())
                    .ghost()
                    .small()
                    .icon(gpui_kit::assets::IconName::Close)
                    .text_color(palette.faint)
                    .accessibility_label("Close source details")
                    .tooltip("Close  ·  Esc")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.source_details = None;
                        cx.notify()
                    })),
            );
        let body = div().flex().flex_col().min_h_0().gap_3().child(head);
        if flow.shadows.is_some() {
            return Some(body.child(self.compare_source(depot, flow, palette, cx)));
        }
        let source = model::line_stage_source(flow);
        let directory = source == StageSource::Directory;
        if !directory && !matches!(source, StageSource::Repo(_)) {
            return None;
        }
        let mut info = div().flex().flex_col().gap_2();
        let file = model::line_flow_file(&flow.name);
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
        info = info
            .child(row(
                if directory { "Directory" } else { "Repository" },
                div()
                    .text_size(rems(crate::theme::TYPE_BODY))
                    .child(depot.to_owned()),
            ))
            .child(row("File", code(file, "build source file")));
        if let StageSource::Repo(commit) = source {
            info = info.child(row("Revision", code(commit, "build source origin")));
        }
        Some(body.child(info))
    }

    /// The operator can review an incoming file through the normal editor
    /// with its current yard digest. No directory or repository is written.
    fn adopt_stage(&mut self, at: StageAt, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage_edit.is_some() {
            return;
        }
        let Some(flow) = self
            .stage_flow_read(&at)
            .filter(|f| f.source == "store" && f.shadows.is_some())
        else {
            return;
        };
        let Some(seed) = flow
            .repository_stages
            .iter()
            .find(|s| s.stage == at.stage)
            .and_then(|s| s.stage_file.as_ref())
            .map(|f| f.text.clone())
        else {
            return;
        };
        let Some(stage) = self.stage_read(&at) else {
            return;
        };
        let (digest, over) = stage
            .stage_file
            .as_ref()
            .map(|f| (f.digest.clone(), f.text.clone()))
            .unwrap_or((STAGE_FILE_NONE.into(), String::new()));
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
        cx.notify()
    }

    /// Reuse the Yardmaster draft and append any unsent request after
    /// switching threads, so restoring a draft cannot overwrite the request.
    pub(super) fn open_line_chat(
        &mut self,
        request: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self
            .model
            .as_ref()
            .filter(|m| m.can_write(model::YARDMASTER))
        else {
            return;
        };
        self.source_details = None;
        if model.building() && model.room() {
            if !model.beside() {
                self.change_in_window(Some(window), cx, |m| m.set_build_chat(true));
            }
        } else {
            self.set_mode(model::Mode::Chat, window, cx);
            self.select(
                model::Selected::Conversation(model::YARDMASTER.into()),
                window,
                cx,
            );
            if self
                .model
                .as_ref()
                .and_then(model::Model::selected_conversation)
                != Some(model::YARDMASTER)
            {
                return;
            }
        }
        let draft = self.line.read(cx).value().to_string();
        if !request.is_empty() && !draft.contains(&request) {
            let sep = if draft.is_empty() { "" } else { "\n\n" };
            self.set_line_in_window(format!("{draft}{sep}{request}"), Some(window), cx);
        }
        window.focus(&self.line.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn compare_source(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shadow = flow.shadows.as_ref().unwrap();
        let mut list = div()
            .id("compare sources")
            .debug_selector(|| "build compare".into())
            .flex_auto()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3();
        let file = &shadow.file;
        let source = &shadow.source;
        let target = if source == "repo (directory)" {
            "directory"
        } else {
            "repository"
        };
        let info = div()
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
            .child(Self::stage_words(
                source.clone(),
                "build source origin".into(),
                palette.faint,
                true,
            ));
        let available = !flow.repository_stages.is_empty();
        let local = model::line_flow_file_text(&flow.stages);
        let original = model::line_flow_file_text(&flow.repository_stages);
        let repository_file = |name: &str| {
            flow.repository_stages
                .iter()
                .find(|s| s.stage == name)
                .and_then(|s| s.stage_file.as_ref())
        };
        // Compared here, over the texts the yard sent: a file with nothing in
        // it is the same as none.
        let differing: Vec<&LineStage> = flow
            .stages
            .iter()
            .filter(|stage| {
                let text = |file: Option<&crate::api::LineStageFile>| {
                    file.map_or(String::new(), |f| f.text.clone())
                };
                available && text(stage.stage_file.as_ref()) != text(repository_file(&stage.stage))
            })
            .collect();
        let matches = available && local == original && differing.is_empty();
        let summary = if matches {
            format!(
                "The files match. The yard copy stays active until you switch back to the {target}."
            )
        } else if available {
            format!("Removed lines are in the yard copy. Added lines are in the {target}.")
        } else {
            format!(
                "This yard version does not provide the {target}’s text, so this does not say whether the two differ."
            )
        };
        list = list.child(info).child(Self::stage_words(
            summary,
            "build source summary".into(),
            palette.faint,
            true,
        ));
        if available && local != original {
            list = list.child("Line").child(self.stage_diff(
                &Reviewed::of(&local, &original),
                "build structure",
                palette,
                cx,
            ));
        }
        for stage in differing {
            let name = &stage.stage;
            let original = repository_file(name);
            let mut row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(format!("{name} · Stage instructions"));
            let yard_text = stage.stage_file.as_ref().map_or("", |f| f.text.as_str());
            let incoming = original.map_or("", |f| f.text.as_str());
            if sendable(yard_text, incoming) && flow.source == "store" && original.is_some() {
                let at = StageAt::of(depot, flow, name);
                row = row.child(
                    Self::stage_control(
                        format!("build adopt {name}"),
                        "Use this text…",
                        palette,
                        cx.listener(move |this, _, win, cx| this.adopt_stage(at.clone(), win, cx)),
                    )
                    .small(),
                );
            }
            list = list.child(row).child(self.stage_diff(
                &Reviewed::of(yard_text, incoming),
                &format!("build incoming {name}"),
                palette,
                cx,
            ));
        }
        let mut requests = div().flex().flex_wrap().gap_2();
        let can_ask = self
            .model
            .as_ref()
            .is_some_and(|m| m.can_write(model::YARDMASTER));
        if !matches && can_ask {
            let request = format!(
                "Please compare the yard line {} in {depot} with {file} at {source}. Propose adopting its changes into the yard copy through Decide. Preserve unrelated local edits and keep the yard override active.",
                flow.name
            );
            requests = requests.child(
                Self::stage_control(
                    "build adopt request".into(),
                    "Adopt entire line…",
                    palette,
                    cx.listener(move |this, _, win, cx| {
                        this.open_line_chat(request.clone(), win, cx)
                    }),
                )
                .small(),
            );
        }
        if !shadow.back.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(Self::stage_words(
                        "Restore with",
                        "build source restore".into(),
                        palette.faint,
                        true,
                    ))
                    .child(Self::code_chip(
                        shadow.back.clone(),
                        "build source back".into(),
                        palette,
                        cx,
                    )),
            );
            if can_ask {
                let request = format!(
                    "Please propose restoring {depot}’s {} line to follow {file} at {source} again. Show the impact on open beads and ask for my approval in Decide before switching. Keep the current yard copy for recovery. The yard suggests `{}`.",
                    flow.name, shadow.back
                );
                requests = requests.child(
                    Self::stage_control(
                        "build restore request".into(),
                        "Restore original line…",
                        palette,
                        cx.listener(move |this, _, win, cx| {
                            this.open_line_chat(request.clone(), win, cx)
                        }),
                    )
                    .small(),
                );
            }
        }
        if can_ask && (!matches || !shadow.back.is_empty()) {
            list = list
                .child(
                    div()
                        .border_t_1()
                        .border_color(palette.line)
                        .pt_3()
                        .child("Ask Yardmaster"),
                )
                .child(requests)
                .child(Self::stage_words(
                    "These actions prepare a draft in chat for you to review and send.",
                    "build source draft".into(),
                    palette.faint,
                    true,
                ))
        }
        list
    }

    /// The name typed back where this window has no gate: what to type and
    /// why, and the field that takes it. The name is no secret, and is drawn
    /// as typed.
    pub(super) fn stage_typeback(
        &self,
        input: &Entity<InputState>,
        words: String,
        selector: &str,
        drawer: bool,
        palette: Palette,
        _cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Self::stage_words(
                words,
                format!("{selector} typeback words"),
                palette.faint,
                drawer,
            ))
            .child(
                div()
                    .debug_selector({
                        let selector = format!("{selector} typeback");
                        move || selector.clone()
                    })
                    .child(kit_input(input)),
            )
    }

    /// The editor under a stage file's section, where it stands over this
    /// stage: while the text is edited, the field over the file as it was
    /// read, what Save… does, why Save is held where the file moved, why
    /// the last save did not go, and Cancel and Review changes; in the
    /// review, what changes line by line, the weighty line, the stage's name
    /// to type back where no unlock is offered, and Cancel, Back to edit and
    /// Save, with File a bead instead where a repository's file was refused
    /// or the yard cannot save one. Save is held while the text is blank or
    /// is what stands, while one is on its way and while the file has moved under the editor. None where no editor
    /// stands over the stage. A prompt's editor (`prompt_editor`) has the
    /// same parts over the prompt, with the group's or the crew member's
    /// name for the gate.
    pub(crate) fn stage_file_editor(
        &self,
        at: &StageAt,
        selector: &str,
        drawer: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.stage_editor(
            &EditAt::StageFile(at.clone()),
            selector,
            drawer,
            false,
            palette,
            cx,
        )
    }

    /// The same editor for Build's sheet, whose column has a height of its
    /// own: the editor and its field take the room the words and the
    /// buttons leave, as little as three rems of it, and the text scrolls in
    /// the field. A sheet shorter than that grows to hold it, and its pane
    /// scrolls to Cancel and Review changes. A flow file's is the same.
    pub(crate) fn file_sheet(
        &self,
        at: &EditAt,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.stage_editor(at, selector, true, true, palette, cx)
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
        drawer: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let at = self.prompt_edit_at(depot, owner)?.at.clone();
        self.stage_editor(&at, selector, drawer, false, palette, cx)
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
        self.stage_editor(&at, selector, true, true, palette, cx)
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
        drawer: bool,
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
            EditAt::StageFile(_) | EditAt::FlowFile { .. } => false,
        })?;
        let selector = format!("{selector} saved");
        let Some(bead) = saved.bead.as_ref() else {
            return Some(Self::stage_words(
                saved.words.clone(),
                selector,
                palette.faint,
                drawer,
            ));
        };
        // The id stands as a bead's does in mail: in the code face on the
        // code ground, in the link colour, and pressed it opens the bead.
        let opens = bead.clone();
        let link = Self::code_chip(bead.clone(), format!("{selector} bead"), palette, cx)
            .text_color(palette.link)
            .id(SharedString::from(format!("{selector} bead")))
            .cursor_pointer()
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
        Some(match drawer {
            true => line.text_size(rems(TYPE_META)),
            false => line.text_sm(),
        })
    }

    /// The editor of the entries above: `grows` is whether it stands in a
    /// column of a height of its own, which the field then takes.
    fn stage_editor(
        &self,
        at: &EditAt,
        selector: &str,
        drawer: bool,
        grows: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let edit = self.stage_edit.as_ref().filter(|edit| edit.at == *at)?;
        let selector = format!("{selector} editor");
        let proposed = edit.field.read(cx).value().to_string();
        let moved = self.stage_edit_moved(edit);
        let rereading = self
            .model
            .as_ref()
            .is_some_and(model::Model::line_rereading);
        let enabled = !edit.sending && !moved && !rereading && sendable(&edit.over_text, &proposed);
        let mut editor = div()
            .flex()
            .flex_col()
            .gap_2()
            .when(grows, |el| el.flex_1());
        let mut buttons =
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(Self::stage_control(
                    format!("{selector} cancel"),
                    "Cancel",
                    palette,
                    cx.listener(|this, _, window, cx| this.cancel_stage_edit(window, cx)),
                ));
        match edit.step {
            StageStep::Edit => {
                let thing = match at {
                    EditAt::StageFile(_) | EditAt::FlowFile { .. } => "file",
                    EditAt::Prompt { .. } | EditAt::RoleFile { .. } => "prompt",
                };
                let over = match edit.over_digest.as_str() {
                    STAGE_FILE_NONE => "No file stands for this stage yet.".to_string(),
                    "" => format!("Over the {thing} as read."),
                    digest => format!(
                        "Over the {thing} as read (digest {}).",
                        model::line_short_digest(digest)
                    ),
                };
                // In the sheet the field's box is a column that takes what
                // the sheet has left it, and the text scrolls in it.
                // Three rems to begin with, grown into what the column has
                // left and clipped, so that the room it asks of its column
                // is those three rems and not the rows the text has.
                let field_box = match grows {
                    true => div()
                        .flex()
                        .flex_col()
                        .flex_grow(1.)
                        .flex_shrink(1.)
                        .flex_basis(rems(3.))
                        .min_h(rems(3.))
                        .overflow_hidden()
                        .child(kit_textarea(&edit.field).h_full()),
                    false => div()
                        .flex()
                        .flex_col()
                        .min_h(rems(8.))
                        .child(kit_textarea(&edit.field).flex_1().h_full()),
                };
                // What a save of a prompt reaches stands over the text, so
                // that it is read before the text is typed and before Save….
                if let Some(reach) =
                    self.reach_view(edit, &format!("{selector} reach"), drawer, palette, cx)
                {
                    editor = editor.child(reach);
                }
                editor = editor
                    .child(field_box.debug_selector({
                        let selector = selector.clone();
                        move || selector.clone()
                    }))
                    .child(Self::stage_words(
                        match at.gated() {
                            true if edit.kept => KEEP_WORDS.into(),
                            true if at.file().is_some() => {
                                "Local draft. Nothing is saved before you review it.".into()
                            }
                            true => format!("{over} {EDITOR_WORDS}"),
                            false => format!("{over} {ROLE_FILE_EDITOR_WORDS}"),
                        },
                        format!("{selector} words"),
                        palette.faint,
                        drawer,
                    ));
                let kept = edit.kept;
                let click = enabled.then(|| {
                    cx.listener(move |this, _, window, cx| match kept {
                        true => this.keep_stage_text(cx),
                        false => this.review_stage_edit(window, cx),
                    })
                });
                let save_id = format!("{selector} save");
                buttons = buttons.child(
                    Button::new(SharedString::from(save_id.clone()))
                        .primary()
                        .label(match (kept, at.file()) {
                            (true, _) => "Keep",
                            (false, Some(_)) => "Review changes",
                            (false, None) => "Save…",
                        })
                        .debug_selector(move || save_id.clone())
                        .disabled(click.is_none())
                        .when_some(click, |el, click| el.on_click(click)),
                );
            }
            StageStep::Review => {
                let (review, gated) = (&edit.review, edit.gated());
                let restores = !proposed.is_empty()
                    && at
                        .stage()
                        .and_then(|at| self.stage_read(at))
                        .and_then(|stage| stage.stage_file)
                        .is_some_and(|file| file.prior_text == proposed);
                editor = editor
                    .child(
                        div()
                            .text_size(rems(TYPE_LABEL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .debug_selector({
                                let selector = selector.clone();
                                move || format!("{selector} review")
                            })
                            .child("Review change"),
                    )
                    .child(Self::stage_words(
                        match restores {
                            true => format!(
                                "Puts back the text the file stood as before its last save: {}",
                                review.words()
                            ),
                            false => review.words(),
                        },
                        format!("{selector} review count"),
                        palette.faint,
                        drawer,
                    ))
                    .child(self.stage_diff(review, &selector, palette, cx));
                // What the save does stands under the change: a repository's
                // file names the commit it makes beside what it weighs. A
                // role file's line stands in the weight's place and says
                // what the save does, with no weighty class: a bead is
                // filed, and no gate stands before it. A yard that cannot
                // save the file says so there.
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
                editor = editor.child(Self::stage_words(
                    weight,
                    format!("{selector} review weight"),
                    palette.text_accent,
                    drawer,
                ));
                // Whom else a shared flow's text is of, beside the weight.
                let others = at.stage().and_then(|at| {
                    let flow = self.stage_flow_read(at)?;
                    model::also_changes(&flow, &at.depot, &at.flow_type)
                });
                if let Some(others) = others {
                    editor = editor.child(Self::stage_words(
                        others,
                        format!("{selector} review others"),
                        palette.text,
                        drawer,
                    ));
                }
                // The same list as the editor's, under the weight: the save
                // is confirmed with what it reaches in view.
                if let Some(reach) = self.reach_view(
                    edit,
                    &format!("{selector} review reach"),
                    drawer,
                    palette,
                    cx,
                ) {
                    editor = editor.child(reach);
                }
                if gated && !self.unlock_available() {
                    editor = editor.child(self.stage_typeback(
                        &edit.typeback,
                        at.typeback_line(),
                        &format!("{selector} review"),
                        drawer,
                        palette,
                        cx,
                    ));
                }
                let bead = edit.offers_bead();
                buttons = buttons.child(
                    Self::stage_control(
                        format!("{selector} back"),
                        "Back to edit",
                        palette,
                        cx.listener(|this, _, window, cx| this.back_to_stage_edit(window, cx)),
                    )
                    .disabled(edit.sending),
                );
                if bead {
                    buttons = buttons.child(
                        Self::stage_control(
                            format!("{selector} bead"),
                            match edit.too_old {
                                true => "File a bead",
                                false => "File a bead instead",
                            },
                            palette,
                            cx.listener(|this, _, _, cx| {
                                this.file_text_bead(cx);
                                this.file_repo_bead(cx);
                            }),
                        )
                        .disabled(edit.sending),
                    );
                }
                // A yard that cannot save the file has the bead alone.
                if gated || !at.gated() {
                    let label = match (edit.sending && !bead, at.file().is_some()) {
                        (true, _) => "Saving…",
                        (false, true) => "Save",
                        (false, false) => "Confirm save",
                    };
                    let confirm_id = format!("{selector} confirm");
                    buttons = buttons.child(
                        Button::new(SharedString::from(confirm_id.clone()))
                            .primary()
                            .label(label)
                            .debug_selector(move || confirm_id.clone())
                            .disabled(!enabled)
                            .when(enabled, |el| {
                                el.on_click(
                                    cx.listener(|this, _, _, cx| this.confirm_stage_edit(cx)),
                                )
                            }),
                    );
                }
            }
        }
        if moved {
            editor = editor.child(Self::stage_words(
                match at {
                    EditAt::StageFile(_) | EditAt::FlowFile { .. } => EDITOR_MOVED,
                    EditAt::Prompt { .. } | EditAt::RoleFile { .. } => PROMPT_MOVED,
                },
                format!("{selector} moved"),
                palette.faint,
                drawer,
            ));
        }
        if edit.followed && !moved {
            editor = editor.child(Self::stage_words(
                EDITOR_FOLLOWED,
                format!("{selector} followed"),
                palette.faint,
                drawer,
            ));
        }
        if let Some(said) = &edit.said {
            editor = editor.child(Self::stage_words(
                said.clone(),
                format!("{selector} said"),
                palette.warn,
                drawer,
            ));
        }
        Some(editor.child(buttons))
    }

    /// What a save of a prompt reaches, which the editor shows over its field
    /// and the review under its weight line: whose the prompt is, and every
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
        drawer: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (depot, owner) = edit.at.prompt_of()?;
        let reach = edit.reach.as_ref()?;
        let line = self
            .model
            .as_ref()
            .and_then(|model| model.line_read_for(depot));
        let mut view = div().flex().flex_col().gap_1();
        if let Some(line) = line {
            view = view.child(Self::stage_words(
                model::prompt_assigned_words(line, owner),
                format!("{selector} assigned"),
                palette.text,
                drawer,
            ));
        }
        // The open depot's line is read again after a save, and
        // stands unread meanwhile: nothing is said of the uses then.
        let Some(line) = line.filter(|_| !reach.reading()) else {
            return Some(view.child(Self::stage_words(
                REACH_READING,
                format!("{selector} reading"),
                palette.faint,
                drawer,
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
                drawer,
            ));
            for (n, row) in rows.into_iter().take(shown).enumerate() {
                view = view.child(
                    Self::stage_words(row, format!("{selector} use {n}"), palette.faint, drawer)
                        .pl_2(),
                );
            }
            let left = total - shown;
            if left > 0 {
                view = view.child(div().flex().child(Self::stage_control(
                    format!("{selector} more"),
                    &reach_more(left),
                    palette,
                    cx.listener(|this, _, _, cx| this.show_reach(cx)),
                )));
            }
        }
        for (name, read) in &reach.reads {
            if let DepotRead::Failed(why) = read {
                view = view.child(Self::stage_words(
                    reach_unread(name, why),
                    format!("{selector} unread {name}"),
                    palette.warn,
                    drawer,
                ));
            }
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

/// The change line by line, as the review of a stage file draws it and the
/// cards of Build's Save do: lines taken out in warn behind a `-`, lines put
/// in in ok behind a `+`, the lines around them as they stand, and a run of
/// lines left out counted. A last line with no break says so, since it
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
        .rounded_md()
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
                    div()
                        .px_2()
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
        // The gate takes back the name of what is edited.
        let at = EditAt::prompt("yardr", &group);
        assert_eq!(at.depot(), "yardr");
        assert_eq!(
            at.typeback_line(),
            "type the group's name, builders, to save this weighty change"
        );
        assert_eq!(
            EditAt::prompt("yardr", &crew).typeback_mismatch(),
            "the crew member's name, yardmaster, was not typed back, so nothing was saved"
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
        let flow = EditAt::FlowFile {
            at: StageAt {
                stage: String::new(),
                ..file.file().unwrap().clone()
            },
            path: ".yardr/line.yaml".into(),
        };
        assert_eq!(flow.typeback_name(), ("flow", "default"));
        assert_eq!(flow.words(), "the flow file of default");
        assert_eq!((flow.stage(), flow.prompt_of()), (None, None));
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
            "this yard is older than saving a prompt in place; update yardr"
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
        // Eight rows stand and the rest wait behind "and K more", until it
        // is pressed; a depot the yard did not answer for is named with its
        // words.
        assert_eq!(
            [(3, false), (8, false), (9, false), (20, false), (20, true)]
                .map(|(total, all)| reach_shown(total, all)),
            [3, 8, 8, 8, 20]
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
            "Saved: commit 4f2c1ab on main of web, pushed to origin. The yard follows it from its next fetch. main has uncommitted changes"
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
