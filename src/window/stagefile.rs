//! A stage file or a prompt edited in place: where a stage file's text comes
//! from, what the yard found wrong with its `## Ask`, and the one editor,
//! which stands in the window's main area (`editor_pane`) wherever it was
//! opened from. Close, Esc and going elsewhere put it away with what was
//! typed, and a card where the text is read opens the draft again
//! (`draft_card`). A stage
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
//! A file of a depot's repository is the same editor again (`RepoFile`),
//! which the list under Apply mine to the repository opens (`repo.rs`) over
//! the file as `DepotFile` read it, with the yard's text proposed: Save,
//! through the same gate, is one commit on the depot's base, over the commit
//! it was read at. A save the yard refuses leaves a bead with the text as the
//! way on (`file_repo_bead`).
//! A bead's text is the same editor once more (`EditAt::Bead`), which the
//! foot of the expanded bead opens (`inspector.rs`): Save is `RewordBead` over
//! the body as it was read, with no gate, since a note asks for none either. A
//! bead read again under it is followed as a line is (`bead_read_under`).

use std::borrow::Cow;

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, FontWeight,
    SharedString, Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState, Position, TextareaState},
    tooltip::Tooltip,
};

use super::Footplate;
use super::line::sendable;
use super::metrics::{RADIUS_CARD, RAIL, READING_WIDTH, content_width};
use super::providers::waiting;
use super::screen::TIP_MAX;
use super::ui::{input as kit_input, set_input_value, textarea as kit_textarea};
use super::words::plural;
use crate::api::{
    DepotFile, DepotFileSaved, Error, FlowSave, Line, LineFlow, LinePrompt, LineStage,
    LineStageFile,
};
use crate::model::{
    self, DiffRow, GoBack, LineDiff, PromptOwner, PromptUses, STAGE_FILE_NONE, StageSource,
};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_TITLE};
use crate::unlock;

/// The heights of the editor's head, which is a page's, and of its foot at
/// the least, in pixels.
const EDITOR_HEAD: f32 = 52.;
const EDITOR_FOOT: f32 = 56.;
/// The least pane whose foot has room for words beside its buttons: under it
/// they would be cut to a stub, and are left out.
const EDITOR_WORDS_LEAST: f32 = 400.;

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

/// The same of a bead's text, once the bead was read again.
const BEAD_NOT_LANDED: &str =
    "Not saved: no answer came, and the bead read again does not have it.";

/// What the editor says of a bead that closed under it: the yard changes the
/// text of an open one alone.
const BEAD_CLOSED: &str =
    "This bead closed since you opened its text, so Save is held. Copy your text if you want it.";

/// What the editor says while a bead's text is emptied: the yard takes a blank
/// one as none given and changes nothing, so it would look saved.
const BEAD_EMPTIED: &str = "A bead's text cannot be emptied, so Save is held.";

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

/// What the review says of a change to a bead's text, in the weight's place:
/// who reads it next. `session` is who works on the bead at the moment.
fn bead_weight(session: Option<&str>) -> String {
    match session {
        Some(session) => format!("{session} is working on this: it is told that the text changed"),
        None => "The next session on this bead reads this text".to_string(),
    }
}

/// A bead's text as the yard keeps one: its line breaks as the editor has
/// them, without blank ends.
fn bead_text(text: &str) -> String {
    model::line_breaks(text).trim().to_string()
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
    /// The flow file at `path` in the depot's repository, where the yard's
    /// flow `at`, which has no stage, is proposed.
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
    /// The text of the bead `bead`, its body alone.
    Bead {
        bead: String,
    },
}

impl EditAt {
    /// What the editor's head calls it.
    pub(crate) fn title(&self) -> String {
        match self {
            EditAt::StageFile(at) => format!("Instructions of {}", at.stage),
            EditAt::FlowFile { at, .. } => format!("Flow file of {}", at.flow),
            EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => match owner {
                PromptOwner::Group(group) => format!("Prompt of {group}"),
                PromptOwner::Crew(member) => format!("Role of {member}"),
            },
            EditAt::Bead { bead } => format!("Text of {bead}"),
        }
    }

    pub(crate) fn bead(bead: &str) -> Self {
        EditAt::Bead {
            bead: bead.to_string(),
        }
    }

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

    /// The depot whose line or repository it is of; empty for a bead, whose
    /// text is of neither.
    pub(crate) fn depot(&self) -> &str {
        match self {
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => &at.depot,
            EditAt::Prompt { depot, .. } | EditAt::RoleFile { depot, .. } => depot,
            EditAt::Bead { .. } => "",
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
    /// none for a prompt's and a bead's.
    pub(crate) fn file(&self) -> Option<&StageAt> {
        match self {
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => Some(at),
            EditAt::Prompt { .. } | EditAt::RoleFile { .. } | EditAt::Bead { .. } => None,
        }
    }

    /// Whose prompt in which depot's line an editor over a prompt stands
    /// over, whichever kind of prompt it is; none for a file's and a bead's.
    pub(crate) fn prompt_of(&self) -> Option<(&str, &PromptOwner)> {
        match self {
            EditAt::StageFile(_) | EditAt::FlowFile { .. } | EditAt::Bead { .. } => None,
            EditAt::Prompt { depot, owner } | EditAt::RoleFile { depot, owner, .. } => {
                Some((depot, owner))
            }
        }
    }

    /// Whether a save is held to the weighty gate: the system's unlock, or
    /// the name typed back. A role file's is not: it files a bead, which
    /// changes nothing until a builder's commit of it has passed review. Nor
    /// is a bead's: a note on it asks for none, and what is made of the text
    /// is reviewed.
    fn gated(&self) -> bool {
        !matches!(self, EditAt::RoleFile { .. } | EditAt::Bead { .. })
    }

    /// Whether its review is opened by "Review changes" and saved by "Save",
    /// as a file's and a bead's are, where a prompt's buttons say Save… and
    /// Confirm save.
    fn reviews_changes(&self) -> bool {
        self.file().is_some() || matches!(self, EditAt::Bead { .. })
    }

    /// What it is over, in the window's words: `the stage file of review`,
    /// `the prompt of group builders`.
    pub(crate) fn words(&self) -> String {
        match self {
            EditAt::StageFile(at) => format!("the stage file of {}", at.stage),
            EditAt::FlowFile { at, .. } => format!("the flow file of {}", at.flow),
            EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                format!("the prompt of {} {}", owner.kind(), owner.name())
            }
            EditAt::Bead { bead } => format!("the text of {bead}"),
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
            EditAt::Bead { bead } => ("bead", bead),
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
    /// Where the line read the repository when the file was read
    /// (`model::repo_source`): the line read again at another has the file
    /// read again too.
    pub(crate) source: String,
    /// The file was there when it was read.
    found: bool,
    /// The file read again has another text than the one the editor opened
    /// over, or came or went since.
    moved: bool,
    /// The last save was refused, so a bead is offered beside another try.
    refused: bool,
}

impl RepoFile {
    /// `file` as it was read, while the line read the repository at `source`.
    pub(super) fn read(file: DepotFile, source: String) -> Self {
        RepoFile {
            path: file.path,
            read_at: file.commit,
            source,
            found: file.found,
            moved: false,
            refused: false,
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
    pub(crate) fn words(&self) -> String {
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
    /// The person went on with something else: the editor is not in view,
    /// and what was typed waits as a draft where its text is read
    /// (`draft_card`).
    pub(crate) away: bool,
    /// What the editor opened with in its field: anything else was typed.
    seed: String,
    /// What had the focus before the editor took it, which has it again.
    back: Option<FocusHandle>,
}

impl StageEdit {
    /// Whether a Save stands in the review, behind the weighty gate.
    fn gated(&self) -> bool {
        self.at.gated() && !self.too_old
    }

    /// Whether the way on is a bead that carries the text.
    fn offers_bead(&self) -> bool {
        self.too_old || self.repo.as_ref().is_some_and(|repo| repo.refused)
    }

    /// Whether `proposed` can be saved over the text the editor opened over.
    /// A stage whose text the yard does not have proposes a repository's file
    /// with nothing in it, which the yard reads as none.
    fn sendable(&self, proposed: &str) -> bool {
        match (&self.repo, &self.at) {
            (Some(_), EditAt::StageFile(_)) => proposed != model::line_breaks(&self.over_text),
            // The yard trims the blank ends of a bead's text.
            (_, EditAt::Bead { .. }) => sendable(&bead_text(&self.over_text), &bead_text(proposed)),
            _ => sendable(&self.over_text, proposed),
        }
    }

    /// The change to `proposed` from the text that stands. A bead's text has
    /// no line break at its end, whatever is typed there, so both are read
    /// with one: a line put after the last changes that line in nothing.
    fn reviewed(&self, proposed: &str) -> Reviewed {
        let ended = |text: &str| match bead_text(text) {
            text if text.is_empty() => text,
            text => format!("{text}\n"),
        };
        match self.at {
            EditAt::Bead { .. } => Reviewed::of(&ended(&self.over_text), &ended(proposed)),
            _ => Reviewed::of(&self.over_text, proposed),
        }
    }

    /// Whether the field holds more than the text the editor opened over.
    pub(crate) fn changed(&self, cx: &App) -> bool {
        self.field.read(cx).value() != model::line_breaks(&self.over_text)
    }

    /// Whether there is something to come back to once the editor is out of
    /// view: typed text, or what became of a save.
    fn keeps(&self, cx: &App) -> bool {
        self.sending || self.said.is_some() || self.field.read(cx).value() != self.seed
    }

    /// Whether an Edit on `at`, of the repository's file where `repo`, is on
    /// the text this editor is over. A prompt is the same one whichever
    /// commit its role file was read at.
    fn over(&self, at: &EditAt, repo: bool) -> bool {
        let prompt = at.prompt_of();
        self.repo.is_some() == repo
            && (self.at == *at || prompt.is_some() && self.at.prompt_of() == prompt)
    }

    /// What the card of a draft says after "Your draft is kept.": the change
    /// counted as it was put away, or why its last save did not go.
    pub(crate) fn draft_words(&self) -> String {
        match &self.said {
            _ if self.sending => "It is being saved.".to_string(),
            Some(said) => said.clone(),
            None => format!("{}, not saved.", self.review.words()),
        }
    }
}

/// Where a save of a line came from: the editor over a stage's text, Build's
/// review of a flow's changes, or the sheet that goes back.
#[derive(Clone)]
pub(super) enum SaveFrom {
    Editor(gpui::EntityId, StageAt),
    Build,
    Back(GoBack),
}

/// What the last save left under its stage file, flow or prompt, in words:
/// that it went and what the yard said of it. It stands while the file or
/// prompt is the one that was saved.
pub(crate) struct StageSaved {
    pub(crate) at: EditAt,
    /// The digest of the file or prompt as saved; empty where the words name
    /// a bead or a commit, which stay true of whatever the file reads since;
    /// and for a bead's text, which has no digest, the text.
    pub(crate) digest: String,
    pub(crate) words: String,
    /// The yard's warning of the file saved, which the line says in warn;
    /// a prompt has none.
    pub(crate) warning: String,
    /// The bead a role file's save filed, whose id the line draws as a
    /// link: the save wrote nothing but that bead.
    pub(crate) bead: Option<String>,
}

impl StageSaved {
    /// `words` under `at`, which stay true of whatever it reads since.
    pub(super) fn said(at: EditAt, words: String) -> Self {
        StageSaved {
            at,
            digest: String::new(),
            words,
            warning: String::new(),
            bead: None,
        }
    }

    /// A change of a file of the repository that was filed as `bead`.
    pub(super) fn filed(at: EditAt, bead: String) -> Self {
        let words =
            format!("Filed {bead} for repository review. The yard configuration is unchanged.");
        StageSaved {
            bead: Some(bead),
            ..StageSaved::said(at, words)
        }
    }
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

/// How a save that is read again where no answer came is said: that it did
/// not go, in the yard's words, or that it may have.
fn not_saved_words(err: &Error) -> String {
    match model::answer_lost(err) {
        true => format!("This may have been saved, no answer came: {err}"),
        false => format!("Not saved: {err}"),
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

/// The flow a file's editor is over a file of, which is where the line of a
/// save in the repository stands.
fn of_flow(at: EditAt) -> EditAt {
    match at {
        EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => EditAt::StageFile(StageAt {
            stage: String::new(),
            ..at
        }),
        at => at,
    }
}

impl Footplate {
    /// Whether the editor stands in the window's main area. One that was put
    /// away is a draft, which blocks nothing.
    pub(crate) fn editor_open(&self) -> bool {
        self.stage_edit.as_ref().is_some_and(|edit| !edit.away)
    }

    /// The editor, while it is put away.
    fn draft(&self) -> Option<&StageEdit> {
        self.stage_edit.as_ref().filter(|edit| edit.away)
    }

    /// The draft of the yard's text of the stage `at`.
    pub(super) fn stage_draft(&self, at: &StageAt) -> Option<&StageEdit> {
        self.draft()
            .filter(|edit| edit.repo.is_none() && edit.at.stage() == Some(at))
    }

    /// The draft of `owner`'s prompt in `depot`'s line, a role file's as well
    /// as any other's.
    pub(super) fn prompt_draft(&self, depot: &str, owner: &PromptOwner) -> Option<&StageEdit> {
        self.draft()
            .filter(|edit| edit.at.prompt_of() == Some((depot, owner)))
    }

    /// The draft of the file at `path` in `depot`'s repository.
    pub(super) fn repo_draft(&self, depot: &str, path: &str) -> Option<&StageEdit> {
        self.draft().filter(|edit| {
            edit.at.depot() == depot && edit.repo.as_ref().is_some_and(|repo| repo.path == path)
        })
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
        self.repo_sheet_read(depot, cx);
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
        if edit.step == StageStep::Review || edit.away {
            edit.review = edit.reviewed(&typed);
        }
        cx.notify();
    }

    /// The bead was read: an editor open over its text follows it, as a
    /// stage's follows the line. A save that did not go, or got no answer,
    /// is saved after all where the bead reads as the text typed.
    pub(crate) fn bead_read_under(&mut self, bead: &str, cx: &mut Context<Self>) {
        let read = (self.model.as_ref()).and_then(|m| m.bead_as_read(bead));
        let Some(body) = read.map(|bead| bead.body.clone()) else {
            return;
        };
        let Some(edit) = (self.stage_edit.as_mut())
            .filter(|edit| !edit.sending && edit.at == EditAt::bead(bead))
        else {
            return;
        };
        let typed = edit.field.read(cx).value().to_string();
        let tried = edit.lost || edit.said.is_some();
        if tried && bead_text(&body) == bead_text(&typed) {
            let editor = edit.field.entity_id();
            return self.bead_saved(editor, bead, &body, cx);
        }
        if std::mem::take(&mut edit.lost) {
            edit.said = Some(BEAD_NOT_LANDED.to_string());
        }
        if body != edit.over_text {
            edit.followed = true;
            edit.over_text = body;
            if edit.step == StageStep::Review || edit.away {
                edit.review = edit.reviewed(&typed);
            }
        }
        cx.notify();
    }

    /// A bead's text was saved as `body`: the editor shuts, and the bead says
    /// so while it reads as that.
    fn bead_saved(
        &mut self,
        editor: gpui::EntityId,
        bead: &str,
        body: &str,
        cx: &mut Context<Self>,
    ) {
        self.shut_editor(editor, cx);
        self.stage_saved = Some(StageSaved {
            digest: bead_text(body),
            ..StageSaved::said(EditAt::bead(bead), "Saved".to_string())
        });
        cx.notify();
    }

    /// What stands over a bead's text wherever it is read: the draft of it
    /// that is kept, or that the last save went.
    pub(super) fn bead_text_said(
        &self,
        bead: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let at = EditAt::bead(bead);
        if let Some(draft) = self.draft().filter(|edit| edit.at == at) {
            return Some(self.draft_card(draft, palette, cx).flex_none());
        }
        let reads = self.model.as_ref()?.bead_as_read(bead)?;
        let saved = (self.stage_saved.as_ref())
            .filter(|saved| saved.at == at && saved.digest == bead_text(&reads.body))?;
        Some(Self::saved_line(saved, "bead saved".into(), palette).flex_none())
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
        let now = (self.stage_flow_read(at)).map(|flow| model::repo_source(&flow));
        if let Some(now) = now.filter(|now| !edit.sending && *now != repo.source) {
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
                    repo.moved =
                        file.found != repo.found || now != model::line_breaks(&edit.over_text);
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
    /// under the flow, and the line is read again, and the list of the files
    /// that differ with it.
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
            warning,
            ..StageSaved::said(of_flow(at), words)
        });
        self.change_in(session, cx, |m| m.reread_line(&depot));
        cx.notify();
    }

    /// Shuts the editor `editor`, where it still is the open one, after its
    /// save went, and the focus goes back where it was. A draft that was put
    /// away meanwhile had none to give.
    fn shut_editor(&mut self, editor: gpui::EntityId, cx: &mut Context<Self>) {
        let Some(edit) = (self.stage_edit).take_if(|edit| edit.field.entity_id() == editor) else {
            return;
        };
        if edit.away {
            return;
        }
        let (focus, handle) = (edit.back.unwrap_or(self.focus.clone()), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
    }

    /// The person goes elsewhere: a session's screen that stands in the main
    /// area shuts, and the editor is put away.
    pub(crate) fn leave_main(&mut self, cx: &mut Context<Self>) {
        self.end_typing(None, cx);
        self.screen_open = None;
        self.put_editor_away(cx);
    }

    /// Puts the open editor away with what was typed in it, or drops it where
    /// there is nothing to come back to. A save on its way goes on, and its
    /// answer lands in the draft. The field is not drawn any more, so it
    /// does not keep the focus; what took it since does.
    fn put_editor_away(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_mut().filter(|edit| !edit.away) else {
            return;
        };
        let fields = [edit.field.focus_handle(cx), edit.typeback.focus_handle(cx)];
        if edit.keeps(cx) {
            let typed = edit.field.read(cx).value().to_string();
            edit.review = edit.reviewed(&typed);
            edit.away = true;
        } else {
            self.stage_edit = None;
        }
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                if fields.iter().any(|field| field.is_focused(window)) {
                    window.focus(&focus, cx);
                }
            });
        });
        cx.notify();
    }

    /// Close: the editor is put away and what stood in its place stands
    /// again, with the focus it had. While a save is on its way it stays, as
    /// Cancel leaves it.
    pub(crate) fn close_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.stage_edit.as_ref().filter(|edit| !edit.sending) else {
            return;
        };
        let back = edit.back.clone().unwrap_or(self.focus.clone());
        self.put_editor_away(cx);
        window.focus(&back, cx);
    }

    /// Esc while the editor stands: out of its field first, with what is
    /// typed kept, and from elsewhere it closes.
    pub(crate) fn leave_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.stage_field_focused(window, cx) {
            true => window.focus(&self.focus.clone(), cx),
            false => self.close_editor(window, cx),
        }
    }

    /// The draft in the main area again, at the step it was left at.
    pub(super) fn open_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let back = window.focused(cx);
        let Some(edit) = self.stage_edit.as_mut().filter(|edit| edit.away) else {
            return;
        };
        edit.away = false;
        edit.back = back;
        self.editor_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.focus_stage_step(window, cx);
        cx.notify();
    }

    /// Drop it: the draft goes with what was typed. One that is being saved
    /// stays, as under Cancel.
    fn drop_draft(&mut self, cx: &mut Context<Self>) {
        self.stage_edit.take_if(|edit| edit.away && !edit.sending);
        cx.notify();
    }

    /// Whether the line as read says the file or prompt `edit` was opened
    /// over is another now, or gone. A line not read at the moment (a read
    /// is on its way) says nothing.
    fn stage_edit_moved(&self, edit: &StageEdit) -> bool {
        if edit.repo.as_ref().is_some_and(|repo| repo.moved) {
            return true;
        }
        if let EditAt::Bead { bead } = &edit.at {
            // Another text is followed; only a bead that closed holds Save.
            let read = (self.model.as_ref()).and_then(|m| m.bead_as_read(bead));
            return read.is_some_and(|bead| bead.status == "closed");
        }
        let Some(line) = self
            .model
            .as_ref()
            .and_then(|m| m.line_read_for(edit.at.depot()))
        else {
            return false;
        };
        match &edit.at {
            // The file is no text of the line's, and `repo_line_read` reads
            // it: only a flow that the yard holds no more, or a stage gone
            // from it, holds the save.
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } if edit.repo.is_some() => {
                self.stage_flow_read(at)
                    .is_none_or(|flow| !model::held_by_yard(&flow))
                    || !at.stage.is_empty() && self.stage_read(at).is_none()
            }
            // A stage on the line alone moves only by being taken back, which
            // Build's Undo does while its text is a draft.
            EditAt::StageFile(at) if edit.kept => {
                let flow = self.stage_flow_read(at);
                !flow.zip(self.model.as_ref()).is_some_and(|(flow, model)| {
                    (model.build_flow(&at.depot, &flow).stages.iter())
                        .any(|stage| stage.stage == at.stage)
                })
            }
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => {
                model::line_stage_file_moved(&edit.over_digest, self.stage_read(at).as_ref())
            }
            // A role file has no digest to move: the yard sends none, and
            // the bead a save files tells the builder to keep both changes
            // of a file that changed since its commit. Only a prompt gone
            // from the line holds the save.
            EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. } => {
                model::line_prompt_moved(&edit.over_digest, model::line_prompt_of(line, owner))
            }
            // Said above: no line has it.
            EditAt::Bead { .. } => false,
        }
    }

    /// Whether the line is being read again, so that what a save would go
    /// over may be another by then. A bead's text is no part of a line.
    fn line_rereading(&self, edit: &StageEdit) -> bool {
        !matches!(edit.at, EditAt::Bead { .. })
            && (self.model.as_ref()).is_some_and(model::Model::line_rereading)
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

    /// Whether the editor holds typed text, or a save on its way, so that no
    /// other opens over it: the window then says which to finish or cancel
    /// first.
    fn editor_holds(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(open) = self
            .stage_edit
            .as_ref()
            .filter(|open| open.away || open.changed(cx) || open.sending)
        else {
            return false;
        };
        let of = match open.at.depot() {
            "" => open.at.words(),
            depot => format!("{} in {depot}", open.at.words()),
        };
        let words = format!("finish or cancel the open edit of {of} first");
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
    pub(super) fn open_editor(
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
        if let Some(open) = self.stage_edit.as_ref()
            && open.over(&at, repo.is_some())
            && !review
        {
            match open.away {
                true => self.open_draft(window, cx),
                false => window.focus(&open.field.focus_handle(cx), cx),
            }
            return;
        }
        if self.editor_holds(cx) {
            // What is held may be a draft of anywhere: it comes into view.
            return self.open_draft(window, cx);
        }
        let back = window.focused(cx);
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
            EditAt::StageFile(_) | EditAt::FlowFile { .. } | EditAt::Bead { .. } => None,
        };
        self.stage_edit = Some(StageEdit {
            repo,
            at,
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
            away: false,
            seed,
            back,
        });
        self.stage_saved = None;
        self.editor_scroll.set_offset(gpui::point(px(0.), px(0.)));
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
        if edit.sending || self.stage_edit_moved(edit) || !edit.sendable(&proposed) {
            return;
        }
        let review = edit.reviewed(&proposed);
        if let Some(edit) = self.stage_edit.as_mut() {
            edit.step = StageStep::Review;
            edit.review = review;
            edit.said = None;
        }
        self.editor_scroll.set_offset(gpui::point(px(0.), px(0.)));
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
        if let Some(edit) = self.stage_edit.take() {
            window.focus(&edit.back.unwrap_or(self.focus.clone()), cx);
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
    /// (`file_role_file_in`). Nor does a bead's text (`save_bead_text_in`).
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
            || self.line_rereading(edit)
            || self.stage_edit_moved(edit)
            || !edit.sendable(&proposed)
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
        let over_text = edit.over_text.clone();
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
        let path = self.stage_edit.as_ref().and_then(|edit| edit.repo.as_ref());
        let reason = match &at {
            EditAt::StageFile(at) | EditAt::FlowFile { at, .. } => match path {
                Some(repo) => unlock::repo_file_reason(&repo.path, &at.depot, &self.yard),
                None => unlock::stage_file_reason(&at.stage, &self.yard),
            },
            EditAt::Prompt { owner, .. } => {
                unlock::prompt_reason(owner.kind(), owner.name(), &self.yard)
            }
            // No gate stands before a role file's save or a bead's: none is
            // worded.
            EditAt::RoleFile { .. } | EditAt::Bead { .. } => String::new(),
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
            EditAt::Bead { bead } => {
                this.save_bead_text_in(session, bead, over_text, proposed, editor, cx)
            }
        };
        match (gated, typed_back) {
            // A bead is filed with no gate: the builder's commit passes
            // review before any text applies. So is a bead's text saved.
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
                    edit.said = Some(not_saved_words(&err));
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

    /// Saves a bead's text: the call is `RewordBead` over the text the bead
    /// was read with. One the yard took stands at once, and the bead is read
    /// again. One it refused, or that got no answer, keeps the editor with
    /// what was typed under its words, and the bead is read again under it
    /// (`bead_read_under`): it may have another text by now, have closed, or
    /// have the text typed.
    fn save_bead_text_in(
        &mut self,
        session: u64,
        bead: String,
        over: String,
        proposed: String,
        editor: gpui::EntityId,
        cx: &mut Context<Self>,
    ) {
        let asked = bead.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| client.reword_bead(&asked, &proposed, &over, me),
            move |this, saved, cx| {
                let body = saved.as_ref().ok().map(|bead| bead.body.clone());
                this.change_in(session, cx, |m| {
                    if let Some(body) = &body {
                        m.bead_reworded(&bead, body);
                    }
                    vec![model::Effect::Bead { bead: bead.clone() }]
                });
                // A yard that is not open any more shows nothing of this.
                if this.session != session {
                    return;
                }
                let edit =
                    (this.stage_edit.as_mut()).filter(|edit| edit.field.entity_id() == editor);
                match (saved, edit) {
                    (Ok(saved), _) => this.bead_saved(editor, &bead, &saved.body, cx),
                    (Err(err), Some(edit)) => {
                        edit.sending = false;
                        edit.lost = model::answer_lost(&err);
                        edit.said = Some(not_saved_words(&err));
                    }
                    (Err(_), None) => {}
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
                        match &from {
                            SaveFrom::Back(_) => this.not_gone_back(&err),
                            _ => this.line_not_saved(&from, &err),
                        }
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
                if let SaveFrom::Back(back) = from {
                    return this.gone_back(back, cx);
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
            SaveFrom::Build | SaveFrom::Back(_) => (String::new(), String::new()),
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
            SaveFrom::Build | SaveFrom::Back(_) => {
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
    /// committed by a builder and reviewed, where the yard refused the save.
    /// Nothing changes until it has landed, so it passes no gate.
    fn file_repo_bead(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting() {
            return;
        }
        let Some(edit) = self.stage_edit.as_mut().filter(|edit| !edit.sending) else {
            return;
        };
        let Some(repo) = edit.repo.as_ref().filter(|repo| repo.refused) else {
            return;
        };
        let path = model::markdown_code_span(&repo.path);
        let read_at = model::markdown_code_span(&repo.read_at);
        let title = format!("Update the flow in {path}");
        let body = format!(
            "Create or update {path} in a reviewed commit. Compare the draft below with the repository at {read_at} and preserve unrelated changes since then. Leave the yard configuration unchanged.\n\n{}",
            model::markdown_block(edit.field.read(cx).value().as_ref())
        );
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
                        let repo = (this.stage_edit.as_ref())
                            .is_some_and(|edit| mine(this) && edit.repo.is_some());
                        this.shut_editor(editor, cx);
                        this.stage_saved = Some(match (repo, at.file()) {
                            (true, _) => StageSaved::filed(of_flow(at), bead.id),
                            (false, of) => {
                                let words = match of {
                                    Some(_) => line_filed_words(&bead.id),
                                    None => filed_words(&bead.id, &depot),
                                };
                                StageSaved {
                                    bead: Some(bead.id),
                                    ..StageSaved::said(at, words)
                                }
                            }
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

    /// A line of the section's words, in the meta size.
    pub(super) fn stage_words(words: impl IntoElement, selector: String, color: gpui::Rgba) -> Div {
        div()
            .debug_selector(move || selector.clone())
            .text_color(color)
            .text_size(rems(TYPE_META))
            .child(words)
    }

    /// A file or a command on the `code` ground, in the code face, as a path
    /// stands on Build's sheet.
    pub(super) fn code_chip(
        text: String,
        selector: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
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
    /// kept the text before the last save; and what the last save left. Where
    /// the flow's stage files come from is not said here: it is said once, on the flow's top line (`flow_source_line`).
    /// `selector` is where the section's parts are found. The context
    /// drawer and Build draw it, each over its own head and text.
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
                )
                .into_any_element(),
            );
        }
        if !open {
            return (warning, Vec::new());
        }
        let mut section: Vec<AnyElement> = Vec::new();
        if source.editable() {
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
                        "Add instructions",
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
                Self::saved_line(saved, format!("{selector} saved"), palette).into_any_element(),
            );
        }
        (warning, section)
    }

    /// What the last save at `at` left, while the file it saved still stands.
    /// A flow is found by its bead type: a save, and going back, may give it
    /// another name.
    pub(super) fn saved_at(&self, at: &StageAt) -> Option<&StageSaved> {
        let same = |of: &StageAt| {
            (&of.depot, &of.flow_type, &of.stage) == (&at.depot, &at.flow_type, &at.stage)
        };
        self.stage_saved.as_ref().filter(|saved| {
            saved.at.file().is_some_and(same)
                && (saved.digest.is_empty()
                    || self
                        .stage_read(at)
                        .and_then(|stage| stage.stage_file)
                        .is_some_and(|file| file.digest == saved.digest))
        })
    }

    /// What the last save left, in red where the yard warns of the file.
    pub(super) fn saved_line(saved: &StageSaved, selector: String, palette: Palette) -> Div {
        let color = match saved.warning.is_empty() {
            true => palette.faint,
            false => palette.warn,
        };
        Self::stage_words(saved.words.clone(), selector, color)
    }

    /// What stands under the flow in Build: what the last save left.
    pub(super) fn line_said(&self, at: &StageAt, selector: &str, palette: Palette) -> Option<Div> {
        Some(Self::saved_line(
            self.saved_at(at)?,
            format!("{selector} saved"),
            palette,
        ))
    }

    /// The same source is shown beside the track, on the narrow page
    /// and in the editor's head.
    pub(super) fn editor_source(&self, flow: &LineFlow) -> String {
        model::line_source(flow).unwrap_or_else(|| match flow.source.is_empty() {
            true => "Source unknown".into(),
            false => flow.source.clone(),
        })
    }

    /// Whether the flow's source has a panel: a file it is read from.
    fn has_line_details(flow: &LineFlow) -> bool {
        matches!(
            model::line_stage_source(flow),
            StageSource::Repo(_) | StageSource::Directory
        )
    }

    /// The flow Build stands on, where no editor, view of cards or sheet is
    /// in the way.
    pub(super) fn building_flow(&self) -> Option<StageAt> {
        if self.editor_open() || self.build_cards.is_some() || self.repo_sheet.is_some() {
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
                    && !self.editor_open()
                    && self.build_cards.is_none()
                    && self.repo_sheet.is_none(),
                |el| {
                    el.when(!expanded, |el| {
                        el.tooltip(move |w, cx| {
                            gpui_kit::component::tooltip::Tooltip::new("Line source  ·  Alt+S")
                                .build(w, cx)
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

    /// The flow's top line: its source and what the flow holds; under it how
    /// it stands to the depot's repository (`repo_gap_line`), and what the
    /// last save of the flow or of a file of the repository left.
    pub(super) fn flow_source_line(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let at = StageAt::of(depot, flow, "");
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(self.source_trigger(depot, flow, palette, cx))
            .child(Self::stage_words(
                format!("·  {}", model::build_meta(flow)),
                "build meta".into(),
                palette.faint,
            ));
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(row)
            .children(self.repo_gap_line(depot, flow, palette, cx))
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
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .text_size(rems(crate::theme::TYPE_TITLE))
            .font_weight(FontWeight::SEMIBOLD)
            .child("Line source")
            .child(
                Button::new("build source close")
                    .debug_selector(|| "build source close".into())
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

    /// The name typed back where this window has no gate: what to type and
    /// why, and the field that takes it. The name is no secret, and is drawn
    /// as typed.
    pub(super) fn stage_typeback(
        input: &Entity<InputState>,
        words: String,
        selector: &str,
        palette: Palette,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Self::stage_words(
                words,
                format!("{selector} typeback words"),
                palette.faint,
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
            EditAt::StageFile(_) | EditAt::FlowFile { .. } | EditAt::Bead { .. } => false,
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
        Some(line.text_size(rems(TYPE_META)))
    }

    /// The editor in the window's main area, where a session's screen stands:
    /// a head with what is edited, where the text comes from and Close; the
    /// text at the pane's full height, or the review of what it changes; and
    /// a foot with the step's words and its buttons. Between the text and the
    /// foot, always whole, stand the name to type back where no unlock is
    /// offered, why Save is held where the text moved, and why the last save
    /// did not go. `listed` is whether a list column stands beside it, whose
    /// head says that the yard is reconnected to.
    pub(crate) fn editor_pane(
        &self,
        model: &model::Model,
        listed: bool,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(edit) = self.stage_edit.as_ref() else {
            return div();
        };
        let (pane, column) = Self::main_widths(model, listed, window);
        let inset = main_inset(pane, column);
        let reconnecting = self.main_reconnect(listed, palette, cx);
        let moved = self.stage_edit_moved(edit);
        let proposed = edit.field.read(cx).value().to_string();
        let enabled =
            !edit.sending && !moved && !self.line_rereading(edit) && edit.sendable(&proposed);
        let (body, words, buttons) = match edit.step {
            StageStep::Edit => self.editor_text(edit, enabled, palette, window, cx),
            StageStep::Review => self.editor_review(edit, &proposed, enabled, palette, cx),
        };
        let mut notes: Vec<Div> = Vec::new();
        if edit.step == StageStep::Review && edit.gated() && !self.unlock_available() {
            notes.push(Self::stage_typeback(
                &edit.typeback,
                edit.at.typeback_line(),
                "editor review",
                palette,
            ));
        }
        if moved {
            let words = match &edit.at {
                EditAt::Bead { .. } => BEAD_CLOSED,
                at if at.file().is_some() => EDITOR_MOVED,
                _ => PROMPT_MOVED,
            };
            notes.push(Self::stage_words(
                words,
                "editor moved".into(),
                palette.faint,
            ));
        }
        if matches!(edit.at, EditAt::Bead { .. })
            && !moved
            && proposed.trim().is_empty()
            && !edit.over_text.trim().is_empty()
        {
            notes.push(Self::stage_words(
                BEAD_EMPTIED,
                "editor emptied".into(),
                palette.faint,
            ));
        }
        if edit.followed && !moved {
            notes.push(Self::stage_words(
                EDITOR_FOLLOWED,
                "editor followed".into(),
                palette.faint,
            ));
        }
        if let Some(said) = &edit.said {
            notes.push(Self::stage_words(
                said.clone(),
                "editor said".into(),
                palette.warn,
            ));
        }
        let foot = self.main_foot("editor", pane, inset, words, buttons, palette);
        div()
            .debug_selector(|| "editor pane".into())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .text_color(palette.text)
            .child(self.editor_head(edit, inset, palette, cx))
            .children(reconnecting)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .w(px(column))
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(body),
                    ),
            )
            .when(!notes.is_empty(), |el| {
                let notes = div()
                    .w(px(column))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(notes);
                el.child(
                    div()
                        .flex_none()
                        .flex()
                        .justify_center()
                        .pt_2()
                        .pb_3()
                        .child(notes),
                )
            })
            .child(foot)
    }

    /// The widths of the main area, beside a list column where `listed`, and
    /// of the reading column centred in it.
    pub(super) fn main_widths(model: &model::Model, listed: bool, window: &Window) -> (f32, f32) {
        let pane = match listed {
            true => Self::flow_pane(model, window),
            false => f32::from(window.viewport_size().width) - RAIL,
        };
        let column = content_width(pane, f32::from(window.rem_size()), READING_WIDTH);
        (pane, column)
    }

    /// The main area's word that the yard is reconnected to, which the list's
    /// head has where one stands beside it.
    pub(super) fn main_reconnect(
        &self,
        listed: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match listed {
            true => self
                .reconnect_strip(palette)
                .map(IntoElement::into_any_element),
            false => self.reconnect_head(palette, cx),
        }
    }

    /// The foot of what stands in the main area, the editor's and the
    /// expanded bead's: a hairline over it, a quiet line where the pane has
    /// the room, and the buttons at its right. A test finds it by `<name>
    /// foot` and the line by `<name> words`.
    pub(super) fn main_foot(
        &self,
        name: &'static str,
        pane: f32,
        inset: f32,
        words: String,
        buttons: Div,
        palette: Palette,
    ) -> Div {
        div()
            .debug_selector(move || format!("{name} foot"))
            .flex_none()
            .min_h(px(EDITOR_FOOT))
            .px(px(inset))
            .py(px(11.))
            .flex()
            .items_center()
            .gap_2()
            .border_t_1()
            .border_color(palette.line)
            .justify_end()
            .when(pane >= EDITOR_WORDS_LEAST, |el| {
                el.child(
                    Self::stage_words(words, format!("{name} words"), palette.faint)
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
            })
            .child(self.clear_of_toast(buttons))
    }

    /// The editor's head: what is edited over the line of where its text
    /// comes from, cut where there is no room and whole under the pointer,
    /// and Close.
    fn editor_head(
        &self,
        edit: &StageEdit,
        inset: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let from = self.editor_from(edit);
        let tip = from.clone();
        div()
            .debug_selector(|| "editor head".into())
            .flex_none()
            .h(px(EDITOR_HEAD))
            .pl(px(inset))
            .pr_3()
            .flex()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(palette.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .debug_selector(|| "editor title".into())
                            .truncate()
                            .text_size(rems(TYPE_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(edit.at.title()),
                    )
                    .child(
                        Self::stage_words(from, "editor from".into(), palette.faint)
                            .id("editor from")
                            .truncate()
                            .tooltip(move |window, cx| {
                                Tooltip::new(tip.clone())
                                    .max_w(rems(TIP_MAX))
                                    .build(window, cx)
                            }),
                    ),
            )
            .child(
                // In words where a Screen's head has a glyph: Cancel stands in
                // the foot, and this is not it.
                Button::new("editor close")
                    .ghost()
                    .small()
                    .flex_none()
                    .label("Close  ·  Esc")
                    .text_color(palette.faint)
                    .debug_selector(|| "editor close".into())
                    .on_click(cx.listener(|this, _, window, cx| this.close_editor(window, cx))),
            )
    }

    /// The line under the editor's title: the text's path, where a file's
    /// flow is read from and which flow it is, or whose prompt it is and when
    /// it is read; and for a bead its title.
    fn editor_from(&self, edit: &StageEdit) -> String {
        if let EditAt::Bead { bead } = &edit.at {
            let read = (self.model.as_ref()).and_then(|m| m.bead_as_read(bead));
            return read.map_or(String::new(), |bead| bead.title.clone());
        }
        let mut path = edit.repo.as_ref().map(|repo| repo.path.clone());
        let mut parts = Vec::new();
        if let Some(at) = edit.at.file() {
            if edit.repo.is_none() {
                let file = self.stage_read(at).and_then(|stage| stage.stage_file);
                path = file.map(|file| file.path);
            }
            if let Some(flow) = self.stage_flow_read(at) {
                parts.push(self.editor_source(&flow));
                parts.push(model::line_flow_heading(&flow));
            }
            parts.push(at.depot.clone());
        } else if let Some((depot, owner)) = edit.at.prompt_of() {
            let line = (self.model.as_ref()).and_then(|m| m.line_read_for(depot));
            path = line
                .and_then(|line| model::line_prompt_of(line, owner))
                .map(|prompt| prompt.path.clone());
            parts.push(match owner {
                PromptOwner::Group(group) => {
                    format!(
                        "the prompt of the group {group} · read when each of its sessions starts"
                    )
                }
                PromptOwner::Crew(member) => {
                    format!("the role of the crew member {member} · read when its session starts")
                }
            });
        }
        let path = path.filter(|path| !path.is_empty());
        let path = path.map(|path| model::build_path_words(&path, 4));
        path.into_iter()
            .chain(parts)
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// The editor while the text is edited: the field, which takes the height
    /// its column has and scrolls itself, under what a save of a prompt
    /// reaches; what a save does; and Cancel and the way on, which is held
    /// while the text is blank or is what stands.
    fn editor_text(
        &self,
        edit: &StageEdit,
        enabled: bool,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, String, Div) {
        let (kept, reviews) = (edit.kept, edit.at.reviews_changes());
        let thing = match reviews {
            true => "file",
            false => "prompt",
        };
        let over = match edit.over_digest.as_str() {
            STAGE_FILE_NONE => "No file stands for this stage yet.".to_string(),
            "" => format!("Over the {thing} as read."),
            digest => format!(
                "Over the {thing} as read (digest {}).",
                model::line_short_digest(digest)
            ),
        };
        let words = match edit.at.gated() {
            _ if kept => KEEP_WORDS.into(),
            _ if reviews => "Local draft. Nothing is saved before you review it.".into(),
            true => format!("{over} {EDITOR_WORDS}"),
            false => format!("{over} {ROLE_FILE_EDITOR_WORDS}"),
        };
        let mut field = kit_textarea(&edit.field)
            .flex_1()
            .h_full()
            .text_size(rems(TYPE_CODE));
        if let Some(mono) = select::mono(cx) {
            field = field.font_family(mono);
        }
        let reach = self.reach_view(edit, "editor reach", true, palette, cx);
        let body = div()
            .flex_1()
            .min_h_0()
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            // The whole list, once asked for, leaves the field its room.
            .children(reach.map(|reach| {
                div()
                    .id("editor reach")
                    .flex_none()
                    .max_h(window.viewport_size().height / 3.)
                    .overflow_y_scroll()
                    .child(reach)
            }))
            .child(
                div()
                    .debug_selector(|| "editor field".into())
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(field),
            );
        let click = enabled.then(|| {
            cx.listener(move |this, _, window, cx| match kept {
                true => this.keep_stage_text(cx),
                false => this.review_stage_edit(window, cx),
            })
        });
        let buttons = self.editor_buttons(palette, cx).child(
            Button::new("editor save")
                .primary()
                .label(match (kept, reviews) {
                    (true, _) => "Keep",
                    (false, true) => "Review changes",
                    (false, false) => "Save…",
                })
                .debug_selector(|| "editor save".into())
                .disabled(click.is_none())
                .when_some(click, |el, click| el.on_click(click)),
        );
        (body.into_any_element(), words, buttons)
    }

    /// The editor's buttons, with the one both steps have: Cancel, which
    /// drops the text.
    fn editor_buttons(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        div()
            .min_w_0()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap_2()
            .child(Self::stage_control(
                "editor cancel".into(),
                "Cancel",
                palette,
                cx.listener(|this, _, window, cx| this.cancel_stage_edit(window, cx)),
            ))
    }

    /// The editor at its review, which scrolls under the head: the weighty
    /// line and whom the save reaches, then what changes line by line; and
    /// Cancel, Back to edit and Save, with File a bead where the yard did not
    /// or cannot take the save.
    fn editor_review(
        &self,
        edit: &StageEdit,
        proposed: &str,
        enabled: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> (AnyElement, String, Div) {
        let (at, review, gated) = (&edit.at, &edit.review, edit.gated());
        let yards = at.stage().filter(|_| edit.repo.is_none());
        let restores = !proposed.is_empty()
            && yards
                .and_then(|at| self.stage_read(at))
                .and_then(|stage| stage.stage_file)
                .is_some_and(|file| file.prior_text == proposed);
        // What the save does: a repository's file names the commit it makes,
        // and that the yard's flow stays in force. A role file's line stands
        // in the weight's place and says what the save does, with no weighty
        // class: a bead is filed, and no gate stands before it.
        let weighs = match (&edit.repo, at) {
            (Some(repo), _) => format!(
                "commits {} to the repository of {}. The yard's flow goes on governing",
                repo.path,
                at.depot()
            ),
            (None, EditAt::StageFile(_) | EditAt::FlowFile { .. }) => SAVE_WEIGHT.to_string(),
            (None, EditAt::Prompt { owner, .. } | EditAt::RoleFile { owner, .. }) => {
                prompt_weight(owner)
            }
            (None, EditAt::Bead { .. }) => String::new(),
        };
        let weight = match at {
            EditAt::RoleFile { depot, .. } => role_file_weight(depot),
            EditAt::Bead { bead } => {
                let session = (self.model.as_ref()).and_then(|m| m.bead_session(bead));
                bead_weight(session.as_deref())
            }
            _ => model::weight_line("code", &weighs),
        };
        // Whom else a shared flow's text is of, beside the weight.
        let others = yards.and_then(|at| {
            let flow = self.stage_flow_read(at)?;
            model::also_changes(&flow, &at.depot, &at.flow_type)
        });
        let count = match restores {
            true => format!(
                "Puts back the text the file stood as before its last save: {}",
                review.words()
            ),
            false => review.words(),
        };
        let body = div()
            .id("editor review body")
            .debug_selector(|| "editor review body".into())
            .track_scroll(&self.editor_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .py_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "editor review".into())
                    .flex_none()
                    .text_size(rems(TYPE_LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Review change"),
            )
            .child(
                Self::stage_words(weight, "editor review weight".into(), palette.text_accent)
                    .flex_none(),
            )
            .children(others.map(|others| {
                Self::stage_words(others, "editor review others".into(), palette.text).flex_none()
            }))
            // The save is confirmed with what it reaches in view.
            .children(
                self.reach_view(edit, "editor review reach", false, palette, cx)
                    .map(Styled::flex_none),
            )
            .child(
                Self::stage_words(count, "editor review count".into(), palette.faint).flex_none(),
            )
            .child(
                change_box(&review.rows, "editor review", select::mono(cx), palette).flex_none(),
            );
        let mut buttons = self.editor_buttons(palette, cx).child(
            Self::stage_control(
                "editor back".into(),
                "Back to edit",
                palette,
                cx.listener(|this, _, window, cx| this.back_to_stage_edit(window, cx)),
            )
            .disabled(edit.sending),
        );
        let bead = edit.offers_bead();
        if bead {
            buttons = buttons.child(
                Self::stage_control(
                    "editor bead".into(),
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
        // A yard that cannot save the text has the bead alone.
        if gated || !at.gated() {
            let label = match (edit.sending && !bead, at.reviews_changes()) {
                (true, _) => "Saving…",
                (false, true) => "Save",
                (false, false) => "Confirm save",
            };
            buttons = buttons.child(
                Button::new("editor confirm")
                    .primary()
                    .label(label)
                    .debug_selector(|| "editor confirm".into())
                    .disabled(!enabled)
                    .when(enabled, |el| {
                        el.on_click(cx.listener(|this, _, _, cx| this.confirm_stage_edit(cx)))
                    }),
            );
        }
        (body.into_any_element(), String::new(), buttons)
    }

    /// The way back to `draft`, which stands where its text is read: that it
    /// is kept, what it changes or why its save did not go, Drop it and Open
    /// the draft.
    pub(super) fn draft_card(
        &self,
        draft: &StageEdit,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let color = match draft.said.is_some() && !draft.sending {
            true => palette.warn,
            false => palette.text,
        };
        div()
            .debug_selector(|| "editor draft".into())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_3()
            .py(px(10.))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.strong)
            .bg(palette.raised)
            .text_size(rems(TYPE_BODY))
            .child(
                div()
                    .flex_1()
                    .min_w(rems(14.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(8.))
                            .rounded_full()
                            .bg(palette.accent),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .gap_x_1()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Your draft is kept."),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "editor draft words".into())
                                    .min_w_0()
                                    .text_color(color)
                                    .child(draft.draft_words()),
                            ),
                    ),
            )
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("editor draft drop")
                            .ghost()
                            .label("Drop it")
                            .text_color(palette.faint)
                            .debug_selector(|| "editor draft drop".into())
                            .disabled(draft.sending)
                            .on_click(cx.listener(|this, _, _, cx| this.drop_draft(cx))),
                    )
                    .child(
                        Button::new("editor draft open")
                            .primary()
                            .label("Open the draft")
                            .debug_selector(|| "editor draft open".into())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_draft(window, cx)),
                            ),
                    ),
            )
    }

    /// What a save of a prompt reaches, which the editor shows over its field
    /// and the review under its weight line: whose the prompt is, and every
    /// stage and crew member that reads the same file, in every depot
    /// (`model::prompt_uses`, over the open depot's line as the model holds
    /// it now and the other depots' as they were read). The first rows stand
    /// and the rest wait behind "and K more". Until every other depot has
    /// answered it says that it is reading; a depot whose line was not read
    /// is named under the list, and the rest still show. With `folded`, over
    /// the field, every row waits behind the control. None over a stage file.
    fn reach_view(
        &self,
        edit: &StageEdit,
        selector: &str,
        folded: bool,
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
            ));
        }
        // The open depot's line is read again after a save, and
        // stands unread meanwhile: nothing is said of the uses then.
        let Some(line) = line.filter(|_| !reach.reading()) else {
            return Some(view.child(waiting(
                format!("{selector} reading"),
                REACH_READING,
                palette,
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
            let total = rows.len();
            let shown = match folded && !reach.all {
                true => 0,
                false => reach_shown(total, reach.all),
            };
            let left = total - shown;
            let more = (left > 0).then(|| {
                let words = match shown {
                    0 => "Show where".to_string(),
                    _ => reach_more(left),
                };
                Self::stage_control(
                    format!("{selector} more"),
                    &words,
                    palette,
                    cx.listener(|this, _, _, cx| this.show_reach(cx)),
                )
                .xsmall()
            });
            // With no row under it, the control stands beside the head.
            let (beside, under) = match shown {
                0 => (more, None),
                _ => (None, more),
            };
            view = view.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x_2()
                    .child(Self::stage_words(
                        reach_head(&uses),
                        format!("{selector} uses"),
                        palette.text,
                    ))
                    .children(beside),
            );
            for (n, row) in rows.into_iter().take(shown).enumerate() {
                view = view.child(
                    Self::stage_words(row, format!("{selector} use {n}"), palette.faint).pl_2(),
                );
            }
            view = view.children(under.map(|more| div().flex().child(more)));
        }
        for (name, read) in &reach.reads {
            if let DepotRead::Failed(why) = read {
                view = view.child(Self::stage_words(
                    reach_unread(name, why),
                    format!("{selector} unread {name}"),
                    palette.warn,
                ));
            }
        }
        Some(view)
    }
}

/// How far the head and the foot of the main area stand in: where the column
/// begins, at most the drawing's 24.
pub(super) fn main_inset(pane: f32, column: f32) -> f32 {
    ((pane - column) / 2.).min(24.)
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

    /// A bead's review says who reads the text next, with no weight's word.
    #[test]
    fn a_bead_s_review_says_who_reads_its_text_next() {
        assert_eq!(
            bead_weight(Some("yd-1-new")),
            "yd-1-new is working on this: it is told that the text changed"
        );
        assert_eq!(
            bead_weight(None),
            "The next session on this bead reads this text"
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
