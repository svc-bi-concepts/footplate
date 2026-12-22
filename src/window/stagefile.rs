//! A stage file or a prompt edited in place, in the context drawer's tabs
//! and in Build's sheet: where a stage file's text comes from, what the
//! yard found wrong with its `## Ask`, and the one editor both draw. A stage file of a store flow or a pack's is the
//! yard's own copy, so the operator's edit saves straight to it
//! (`PutStageFile`), with no mail and no card: the editor's Save… shows the
//! change line by line, Confirm save passes the weighty gate (the system's
//! unlock, or the stage's name typed back where none is offered) and only
//! then writes, over the digest the file was read at, so that a file that
//! moved since is refused and the text typed stays. A group's prompt and a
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
//! Git-backed stage files start as local drafts. At review the operator
//! chooses a proposal bead or a gated yard write. The latter first copies
//! repository flows when needed. The source details also allow copying
//! without edits through the same explicit gate.

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, Focusable, FontWeight, SharedString, Window,
    div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState, Position, TextareaState},
};

use super::Footplate;
use super::line::sendable;
use super::ui::{input as kit_input, set_input_value, textarea as kit_textarea};
use super::words::plural;
use crate::api::{CopiedFlows, Error, Line, LineFlow, LinePrompt, LineStage, LineStageFile};
use crate::model::Destination;
use crate::model::{self, DiffRow, LineDiff, PromptOwner, PromptUses, STAGE_FILE_NONE};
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
const EDITOR_MOVED: &str = "This stage file changed since you read it, so Save is held. Copy your text if you want it, cancel, and edit again over the text that stands now.";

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

/// What the copy changes, in the weighty class's words.
const COPY_WEIGHT: &str = "copies the depot's repository flows into the yard, which then holds them instead of the repository";

/// What the review of a save on a repository flow says under the change,
/// once: that the save copies the depot's flows first, and what that costs.
fn save_copies_words(depot: &str) -> String {
    format!(
        "This copies all active repository lines and their stage files for {depot} into the yard before saving. The copies stop following repository updates."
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
    repository: Option<model::RepositoryLine>,
    destination: Option<Destination>,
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
    fn yard_write(&self) -> bool {
        self.at.gated() && self.destination == Some(Destination::Yard)
    }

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
            "type the stage's name, {stage}, to copy the repository flows and save this weighty change"
        ),
        false => format!("type the stage's name, {stage}, to save this weighty change"),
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
        "type the {}'s name, {}, to save this weighty change",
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
    format!("type the depot's name, {depot}, to copy its flows into the yard")
}

/// What the copy says where the field holds anything but the depot's name.
pub(crate) fn typeback_depot_mismatch(depot: &str) -> String {
    format!("the depot's name, {depot}, was not typed back, so nothing was copied")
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

/// What the line under a stage says of a save the yard took: that it went,
/// that the depot's flows were copied first where they were, and where the
/// yard found the file's `## Ask` broken, that it keeps it all the same.
fn saved_words(copied: bool, warning: &str) -> String {
    match (copied, warning.is_empty()) {
        (false, true) => "Saved. Restore prior text… puts back the text it replaced.".to_string(),
        (false, false) => {
            format!("Saved with a broken ## Ask, which the yard keeps all the same: {warning}")
        }
        (true, true) => "The depot's flows are copied into the yard, and this stage file is saved. Restore prior text… puts back the text it replaced.".to_string(),
        (true, false) => format!(
            "The depot's flows are copied into the yard, and this stage file is saved with a broken ## Ask, which the yard keeps all the same: {warning}"
        ),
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

    /// The flow as the line reads it now, by its name and type. None where
    /// the line is not read at the moment, or the flow is gone from it.
    fn stage_flow_read(&self, at: &StageAt) -> Option<&LineFlow> {
        self.model
            .as_ref()?
            .line_read_for(&at.depot)?
            .flows
            .iter()
            .find(|flow| flow.name == at.flow && flow.flow_type == at.flow_type)
    }

    fn edit_repository(&self, at: &EditAt) -> Option<model::RepositoryLine> {
        let stage = at.stage()?;
        if !model::valid_repo_component(&stage.stage) {
            return None;
        }
        model::repository_line(self.stage_flow_read(stage)?)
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
        let repository = self.edit_repository(&edit.at);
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
            self.stage_edit = None;
            self.stage_saved = Some(StageSaved {
                at: EditAt::StageFile(at),
                digest,
                words: saved_words(true, &warning),
                warning,
                bead: None,
            });
            let (focus, handle) = (self.focus.clone(), self.handle);
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
            });
        } else if let Some(edit) = self.stage_edit.as_mut() {
            edit.repository = repository;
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

    /// Whether a save over `at` copies the depot's repository flows first:
    /// a stage file's does where its flow is a repository's, a prompt's
    /// never does, since a prompt is the yard's own whatever flow reads it.
    fn edit_copies_first(&self, at: &EditAt) -> bool {
        at.stage().is_some_and(|at| self.stage_copies_first(at))
    }

    /// Whether the line as read says the file or prompt `edit` was opened
    /// over is another now, or gone. A line not read at the moment (a read
    /// is on its way) says nothing.
    fn stage_edit_moved(&self, edit: &StageEdit) -> bool {
        let Some(line) = self
            .model
            .as_ref()
            .and_then(|m| m.line_read_for(edit.at.depot()))
        else {
            return false;
        };
        match &edit.at {
            EditAt::StageFile(at) => {
                self.edit_repository(&edit.at) != edit.repository
                    || model::line_stage_file_moved(&edit.over_digest, self.stage_read(at))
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
        let repository = self.edit_repository(&at);
        self.stage_edit = Some(StageEdit {
            destination: repository.is_none().then_some(Destination::Yard),
            repository,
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
        self.stage_saved = None;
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
        match (edit.step, edit.yard_write() && !self.unlock_available()) {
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

    /// Back to edit: the review left for the field, with what was typed.
    pub(crate) fn back_to_stage_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.stage_edit.as_mut() {
            if edit.sending {
                return;
            }
            edit.destination = edit.repository.is_none().then_some(Destination::Yard);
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
            || edit.repository.is_some() && self.edit_repository(&edit.at) != edit.repository
            || self.stage_edit_moved(edit)
            || !sendable(&edit.over_text, &proposed)
        {
            return;
        }
        let Some(destination) = edit.destination else {
            return;
        };
        if destination == Destination::Repository {
            let (Some(repo), Some(stage)) = (&edit.repository, edit.at.stage()) else {
                return;
            };
            if self
                .stage_flow_read(stage)
                .and_then(|f| f.repository_stages.iter().find(|s| s.stage == stage.stage))
                .is_some_and(|s| {
                    model::line_breaks(s.stage_file.as_ref().map_or("", |f| f.text.as_str()))
                        == proposed
                })
            {
                return;
            }
            let path = model::line_stage_file_path(&repo.name, &stage.stage);
            let title = format!("Update stage instructions in {path}");
            let body = format!(
                "Create or update `{path}` in a reviewed commit. Compare the draft below with the repository at {} and preserve unrelated changes since then. Leave the yard configuration unchanged.\n\n{}",
                repo.commit,
                model::markdown_block(&proposed)
            );
            let (at, editor) = (edit.at.clone(), edit.field.entity_id());
            if let Some(edit) = self.stage_edit.as_mut() {
                edit.sending = true;
                edit.said = None;
            }
            self.file_review_bead(self.session, at, title, body, editor, cx);
            cx.notify();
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

    /// The first save on a repository flow, after its one gate: the copy of
    /// the depot's repository flows (`CopyRepoFlows`, `weighed`), then, on the
    /// flow the yard says it made of this one, the save (`PutStageFile`,
    /// `weighed`) over the digest the editor read, which the copy leaves as
    /// it was since it carries the repository's text. The copy that went is
    /// followed (`follow_copy`) whatever the save does, so that a save the
    /// yard refuses leaves the editor open on the copy with the text typed
    /// and the yard's words, and Save… over it is a plain save. A copy that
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
                if this.session != session {
                    return;
                }
                let mine = |this: &Self| {
                    this.stage_edit
                        .as_ref()
                        .is_some_and(|edit| edit.field.entity_id() == editor)
                };
                let stopped = |this: &mut Self, said: String, cx: &mut Context<Self>| {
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
                        None => stopped(
                            this,
                            "the flows are copied into the yard; the save did not go: the copy has no flow of this stage's bead type".to_string(),
                            cx,
                        ),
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
                            words: saved_words(copied, &file.warning),
                            warning: file.warning,
                            at: EditAt::StageFile(at.clone()),
                            bead: None,
                        });
                        // The line as the yard holds it now: the file, its
                        // digest, the text it replaced and its warning.
                        this.change_in(session, cx, |m| m.reread_line(&at.depot));
                    }
                    Err(err) => {
                        if mine(this)
                            && let Some(edit) = this.stage_edit.as_mut()
                        {
                            edit.sending = false;
                            edit.said = Some(match copied {
                                true => save_after_copy_failed_words(&err),
                                false => failed_words("saved", &err),
                            });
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
                            words: if at.stage().is_some(){format!("Filed {} for repository review. The yard configuration is unchanged.",bead.id)} else {filed_words(&bead.id, &depot)},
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

    /// Copy flows into yard…: opens the confirmation of copying the depot's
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
        self.source_details = None;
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

    /// Confirm copy: the depot's repository flows copied into the yard's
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
            false => self.unlock_then(session, reason, cx, go, |this, session, cx| {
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
        let Some(line) = self
            .model
            .as_ref()
            .and_then(|model| model.line_read_for(depot))
        else {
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
        // An editor over the flow the person stood on, or over another
        // repository flow of the depot by what the line reads of it now
        // (before the line is read again), follows it to its copy.
        let editing = self
            .stage_edit
            .as_ref()
            .and_then(|edit| edit.at.stage().cloned())
            .filter(|edit| {
                edit.depot == at.depot
                    && ((edit.flow == at.flow && edit.flow_type == at.flow_type)
                        || self.stage_copies_first(edit))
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
            m.reread_line(&depot)
        });
        made.map(|_| now)
    }

    /// Shared by the line and stage file reviews.
    pub(super) fn destination_choices(
        selector: &str,
        selected: Option<Destination>,
        disabled: bool,
        cx: &mut Context<Self>,
        choose: impl Fn(&mut Self, Destination, &mut Window, &mut Context<Self>) + Clone + 'static,
    ) -> Div {
        let mut row = div().flex().flex_wrap().gap_2();
        for (choice, id, label) in [
            (Destination::Yard, "yard", "Apply to yard"),
            (
                Destination::Repository,
                "repository",
                "Propose to repository",
            ),
        ] {
            let choose = choose.clone();
            let id = format!("{selector} {id}");
            row = row.child(
                Button::new(SharedString::from(id.clone()))
                    .small()
                    .outline()
                    .selected(selected == Some(choice))
                    .label(label)
                    .disabled(disabled)
                    .debug_selector(move || id.clone())
                    .on_click(
                        cx.listener(move |this, _, window, cx| choose(this, choice, window, cx)),
                    ),
            );
        }
        row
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
    /// of its `## Ask`, where it has one, in warn; where the yard says the
    /// store flow differs from the repository's, a line saying so; the
    /// controls — Edit, or Add stage file where none stands, on every flow
    /// whose source the window knows (a repository's too: its first save
    /// copies the depot's flows, which the review says), and Restore prior
    /// text… where the yard kept the text before the last save; and what the
    /// last save left. Where the flow's stage files come from is not said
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
        let saved = self.stage_saved.as_ref().filter(|saved| {
            saved.at.stage() == Some(at)
                && (saved.bead.is_some() || file.is_some_and(|file| file.digest == saved.digest))
        });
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
        // In the accent text and not in warn: a difference is no error, and
        // the line offers nothing to do about it here.
        if let Some(words) = model::line_drift_words(flow, stage) {
            section.push(
                Self::stage_words(
                    words,
                    format!("{selector} drift"),
                    palette.text_accent,
                    drawer,
                )
                .into_any_element(),
            );
        }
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
                        if drawer {
                            "Add instructions"
                        } else {
                            "Add stage file"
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
            let color = match saved.warning.is_empty() {
                true => palette.faint,
                false => palette.warn,
            };
            section.push(
                Self::stage_words(
                    saved.words.clone(),
                    format!("{selector} saved"),
                    color,
                    drawer,
                )
                .into_any_element(),
            );
        }
        (warning, section)
    }

    /// The same source is shown beside the track, on the narrow page
    /// and in the sheet, including copies seen only in this session.
    pub(super) fn editor_source(&self, depot: &str, flow: &LineFlow) -> model::SourceLine {
        let copied = self
            .flows_copied
            .iter()
            .find(|held| {
                held.depot == depot && held.flow == flow.name && held.flow_type == flow.flow_type
            })
            .map(|held| held.back.as_str());
        model::line_source(flow, copied).unwrap_or_else(|| model::SourceLine {
            words: if flow.source.is_empty() {
                "Source unknown".into()
            } else {
                flow.source.clone()
            },
            ..Default::default()
        })
    }

    fn has_line_details(&self, depot: &str, flow: &LineFlow) -> bool {
        flow.shadows.is_some()
            || model::line_stage_source(flow).copies_first()
            || self.editor_source(depot, flow).back.is_some()
    }

    pub(super) fn toggle_line_source(&mut self, cx: &mut Context<Self>) {
        if self.stage_copy.is_some() || self.stage_edit.is_some() || self.build_cards.is_some() {
            return;
        }
        let Some(model::Selected::Flow(depot, flow, flow_type)) =
            self.model.as_ref().and_then(model::Model::selected)
        else {
            return;
        };
        let at = StageAt {
            depot: depot.clone(),
            flow: flow.clone(),
            flow_type: flow_type.clone(),
            stage: String::new(),
        };
        if self
            .stage_flow_read(&at)
            .is_some_and(|f| self.has_line_details(depot, f))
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
        let said = self.editor_source(depot, flow);
        let expanded = self.source_details.as_ref() == Some(&StageAt::of(depot, flow, ""));
        let tip = if flow.shadows.is_some() {
            "Compare sources  ·  Alt+S"
        } else {
            "Line source  ·  Alt+S"
        };
        let label = div()
            .debug_selector(|| "build source words".into())
            .child(said.words);
        div()
            .id("build source")
            .flex()
            .items_center()
            .gap_1()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(label)
            .when(
                self.has_line_details(depot, flow)
                    && self.stage_copy.is_none()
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

    pub(super) fn flow_source_line(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let source = self.source_trigger(depot, flow, palette, cx);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(source)
            .child(Self::stage_words(
                format!("·  {}", model::build_meta(flow)),
                "build meta".into(),
                palette.faint,
                true,
            ))
    }

    pub(super) fn source_panel(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let at = StageAt::of(depot, flow, "");
        let copying = self.stage_copy.as_ref().filter(|c| c.at == at);
        if self.source_details.as_ref() != Some(&at) && copying.is_none() {
            return None;
        }
        let heading = if copying.is_some() {
            "Copy lines to yard"
        } else if flow.shadows.is_some() {
            "Compare sources"
        } else {
            "Line source"
        };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .text_size(rems(crate::theme::TYPE_TITLE))
            .font_weight(FontWeight::SEMIBOLD)
            .child(heading)
            .when(copying.is_none(), |el| {
                el.child(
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
                )
            });
        let body = div().flex().flex_col().min_h_0().gap_3().child(head);
        if let Some(copy) = copying {
            return Some(body.child(self.stage_copy_block(
                copy,
                "build source",
                true,
                palette,
                cx,
            )));
        }
        if flow.shadows.is_some() {
            return Some(body.child(self.compare_source(depot, flow, palette, cx)));
        }
        let said = self.editor_source(depot, flow);
        if let Some(back) = said.back {
            return Some(body.child("Restore with").child(Self::code_chip(
                back,
                "build source back".into(),
                palette,
                cx,
            )));
        }
        let source = model::line_stage_source(flow);
        if !source.copies_first() {
            return None;
        }
        let directory = flow.source == "repo (directory)";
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
        if let Some(repo) = model::repository_line(flow) {
            info = info.child(row("Revision", code(repo.commit, "build source origin")));
        }
        let target = if directory { "directory" } else { "repository" };
        let scope = format!(
            "Copying includes all lines and stage files in {depot}. They’ll stop following the {target} until you switch back."
        );
        let copy = div()
            .flex()
            .flex_col()
            .gap_3()
            .border_t_1()
            .border_color(palette.line)
            .pt_3()
            .child(Self::stage_words(
                scope,
                "build source summary".into(),
                palette.faint,
                false,
            ))
            .child(
                div().flex().child(
                    Self::stage_control(
                        "build source copy".into(),
                        "Copy all lines to yard…",
                        palette,
                        cx.listener(move |this, _, window, cx| {
                            this.ask_copy_flow(at.clone(), window, cx)
                        }),
                    )
                    .small(),
                ),
            );
        Some(body.child(info).child(copy))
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
        self.open_editor(EditAt::StageFile(at), digest, over, seed, true, window, cx);
        if let Some(edit) = self.stage_edit.as_mut() {
            edit.destination = Some(Destination::Yard);
            self.focus_stage_step(window, cx);
        }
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
        let summary = if !flow.differs_from_repo {
            format!(
                "The files match. The yard copy stays active until you switch back to the {target}."
            )
        } else if available {
            format!("Removed lines are in the yard copy. Added lines are in the {target}.")
        } else {
            format!(
                "The yard reports differences with the {target}. This yard version does not provide the original text."
            )
        };
        list = list.child(info).child(Self::stage_words(
            summary,
            "build source summary".into(),
            palette.faint,
            true,
        ));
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
        for stage in &flow.stages {
            if !stage.differs_from_repo {
                continue;
            }
            let name = &stage.stage;
            let original = flow
                .repository_stages
                .iter()
                .find(|s| s.stage == *name)
                .and_then(|s| s.stage_file.as_ref());
            let mut row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(format!("{name} · Stage instructions"));
            let yard_text = stage.stage_file.as_ref().map_or("", |f| f.text.as_str());
            let incoming = original.map_or("", |f| f.text.as_str());
            if available
                && sendable(yard_text, incoming)
                && flow.source == "store"
                && original.is_some()
            {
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
            list = list.child(row);
            if available {
                list = list.child(self.stage_diff(
                    &Reviewed::of(yard_text, incoming),
                    &format!("build incoming {name}"),
                    palette,
                    cx,
                ))
            }
        }
        let mut requests = div().flex().flex_wrap().gap_2();
        let can_ask = self
            .model
            .as_ref()
            .is_some_and(|m| m.can_write(model::YARDMASTER));
        if flow.differs_from_repo && can_ask {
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
        if can_ask && (flow.differs_from_repo || !shadow.back.is_empty()) {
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

    /// The confirmation of Copy flows into yard…: what moves, what the yard
    /// does not do, the weighty line, the depot's name to type back where
    /// no unlock is offered, why the last try did not go, and Cancel and
    /// Confirm copy.
    fn stage_copy_block(
        &self,
        copy: &StageCopy,
        selector: &str,
        drawer: bool,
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
                drawer,
            ))
            .child(Self::stage_words(
                model::weight_line("code", COPY_WEIGHT),
                format!("{selector} weight"),
                palette.text_accent,
                drawer,
            ));
        if !self.unlock_available() {
            block = block.child(self.stage_typeback(
                &copy.typeback,
                typeback_depot_line(&copy.at.depot),
                &selector,
                drawer,
                palette,
                cx,
            ));
        }
        if let Some(said) = &copy.said {
            block = block.child(Self::stage_words(
                said.clone(),
                format!("{selector} said"),
                palette.warn,
                drawer,
            ));
        }
        let label = match copy.sending {
            true => "Copying…",
            false => "Confirm copy",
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
                    palette,
                    cx.listener(|this, _, window, cx| this.cancel_copy_flow(window, cx)),
                ))
                .child({
                    let id = format!("{selector} confirm");
                    Button::new(SharedString::from(id.clone()))
                        .primary()
                        .label(label.to_string())
                        .debug_selector(move || id.clone())
                        .disabled(click.is_none())
                        .when_some(click, |el, click| el.on_click(click))
                }),
        )
    }

    /// The name typed back where this window has no gate: what to type and
    /// why, and the field that takes it. The name is no secret: it is the
    /// stage's or the depot's own, drawn as typed.
    fn stage_typeback(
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
    /// the last save did not go, and Cancel and Save…; in the review, what
    /// changes line by line, on a repository's flow that the save copies the
    /// depot's flows first, the weighty line (the copy's beside the save's),
    /// the stage's name to type back where no unlock is offered, and Cancel,
    /// Back to edit and Confirm save. Save and Confirm save are held while
    /// the text is blank or is what stands, while a save is on its way and
    /// while the file has moved under the editor. None where no editor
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
    /// scrolls to Cancel and Save….
    pub(crate) fn stage_file_sheet(
        &self,
        at: &StageAt,
        selector: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.stage_editor(
            &EditAt::StageFile(at.clone()),
            selector,
            true,
            true,
            palette,
            cx,
        )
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
            EditAt::StageFile(_) => false,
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
        let enabled = !edit.sending
            && !edit.refresh_after_copy
            && (edit.repository.is_none() || self.edit_repository(at) == edit.repository)
            && !moved
            && sendable(&edit.over_text, &proposed);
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
                    EditAt::StageFile(_) => "file",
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
                            true if edit.repository.is_some() => {
                                "Local draft. Choose a destination when you review.".into()
                            }
                            true if at.stage().is_some() => {
                                "Local draft. Review before applying to the yard.".into()
                            }
                            true => format!("{over} {EDITOR_WORDS}"),
                            false => format!("{over} {ROLE_FILE_EDITOR_WORDS}"),
                        },
                        format!("{selector} words"),
                        palette.faint,
                        drawer,
                    ));
                let click = enabled
                    .then(|| cx.listener(|this, _, window, cx| this.review_stage_edit(window, cx)));
                let save_id = format!("{selector} save");
                buttons = buttons.child(
                    Button::new(SharedString::from(save_id.clone()))
                        .primary()
                        .label(if at.stage().is_some() {
                            "Review changes"
                        } else {
                            "Save…"
                        })
                        .debug_selector(move || save_id.clone())
                        .disabled(click.is_none())
                        .when_some(click, |el, click| el.on_click(click)),
                );
            }
            StageStep::Review => {
                let copies = edit.yard_write() && self.edit_copies_first(at);
                let proposal = edit.destination == Some(Destination::Repository);
                let original = at.stage().and_then(|stage| {
                    self.stage_flow_read(stage)?
                        .repository_stages
                        .iter()
                        .find(|s| s.stage == stage.stage)
                });
                let original_text =
                    original.map(|s| s.stage_file.as_ref().map_or("", |f| f.text.as_str()));
                let against_repo = if proposal {
                    original_text.map(|text| Reviewed::of(text, &proposed))
                } else {
                    None
                };
                let review = against_repo.as_ref().unwrap_or(&edit.review);
                let enabled = enabled
                    && edit.destination.is_some()
                    && (!proposal
                        || original_text.is_none_or(|text| model::line_breaks(text) != proposed));
                if let Some(repo) = &edit.repository
                    && let Some(stage) = at.stage()
                {
                    let controls = Self::destination_choices(
                        &selector,
                        edit.destination,
                        edit.sending,
                        cx,
                        |this, choice, window, cx| {
                            if let Some(edit) = this.stage_edit.as_mut()
                                && !edit.sending
                                && edit.repository.is_some()
                            {
                                edit.destination = Some(choice);
                                edit.said = None;
                                set_input_value(this.handle, &edit.typeback, String::new(), cx);
                                this.focus_stage_step(window, cx);
                                cx.notify()
                            }
                        },
                    );
                    editor = editor.child(controls);
                    if proposal {
                        let path = model::line_stage_file_path(&repo.name, &stage.stage);
                        let note = if original_text
                            .is_some_and(|text| model::line_breaks(text) == proposed)
                        {
                            "The repository already has this text."
                        } else if original_text.is_some() {
                            "Compared with the repository. Your yard override stays active after merge."
                        } else if repo.overridden {
                            "The diff is against your yard copy. Your override stays active after merge."
                        } else {
                            "The yard keeps following the repository."
                        };
                        editor = editor.child(Self::stage_words(
                            format!("File a bead with the full text of {path} for review. {note}"),
                            format!("{selector} target"),
                            palette.faint,
                            drawer,
                        ));
                    }
                }
                let restores = !proposal
                    && !proposed.is_empty()
                    && at
                        .stage()
                        .and_then(|at| self.stage_read(at))
                        .and_then(|stage| stage.stage_file.as_ref())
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
                            .child(if edit.repository.is_some() && edit.destination.is_none() {
                                "Choose a destination to continue"
                            } else {
                                "Review change"
                            }),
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
                // A save on a repository's flow copies the depot's flows
                // first, which the review says once, under the change, with
                // the copy's weight beside the save's.
                if copies {
                    editor = editor.child(Self::stage_words(
                        save_copies_words(at.depot()),
                        format!("{selector} review copies"),
                        palette.faint,
                        drawer,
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
                if edit.destination.is_some() && !proposal {
                    editor = editor.child(Self::stage_words(
                        weight,
                        format!("{selector} review weight"),
                        palette.text_accent,
                        drawer,
                    ));
                }
                if copies {
                    editor = editor.child(Self::stage_words(
                        model::weight_line("code", COPY_WEIGHT),
                        format!("{selector} review copy weight"),
                        palette.text_accent,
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
                if edit.yard_write() && !self.unlock_available() {
                    let line = match at {
                        EditAt::StageFile(at) => typeback_stage_line(&at.stage, copies),
                        EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                            typeback_prompt_line(owner)
                        }
                    };
                    editor = editor.child(self.stage_typeback(
                        &edit.typeback,
                        line,
                        &format!("{selector} review"),
                        drawer,
                        palette,
                        cx,
                    ));
                }
                let label = match edit.sending {
                    true => "Saving…",
                    false if proposal => "File proposal",
                    false if edit.destination.is_none() => "Confirm",
                    false if at.stage().is_some() => "Confirm yard change",
                    false => "Confirm save",
                };
                let back = !edit.sending;
                let confirm_id = format!("{selector} confirm");
                buttons = buttons
                    .child(
                        Self::stage_control(
                            format!("{selector} back"),
                            "Back to edit",
                            palette,
                            cx.listener(|this, _, window, cx| this.back_to_stage_edit(window, cx)),
                        )
                        .disabled(!back),
                    )
                    .child(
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
        if moved {
            editor = editor.child(Self::stage_words(
                match at {
                    EditAt::StageFile(_) => EDITOR_MOVED,
                    EditAt::Prompt { .. } | EditAt::RoleFile { .. } => PROMPT_MOVED,
                },
                format!("{selector} moved"),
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
        // The open depot's line is read again after a save or a copy, and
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
        assert_eq!(
            typeback_prompt_line(&group),
            "type the group's name, builders, to save this weighty change"
        );
        assert_eq!(
            typeback_prompt_line(&crew),
            "type the crew member's name, yardmaster, to save this weighty change"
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
}
