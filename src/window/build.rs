//! Build, where a flow is edited: the depot's line drawn from the yard's
//! `Line` read, with its name and where it is read from over it. The stages
//! stand under one another on one thin line, each a disc with its runner's
//! glyph, its name and who works it; every gap has a "+" that puts a stage
//! there and, by name, the ways out of the stage above it. The track scrolls
//! by itself. A press on a stage picks it, and its panel stands beside the
//! track, or as a page of its own where the pane has no room for both
//! (`metrics::build_rail`): who works the stage, and the texts it reads, each
//! in place and folded at eight lines. A stage that is added has its form in
//! the panel's place (`build/add.rs`). The stage file's Edit opens the
//! window's stage file editor (`src/window/stagefile.rs`) in a sheet over the
//! pane below the line's name, and the save is that editor's: a review, the
//! weighty gate, then a write to the yard. A group's prompt has the same
//! Edit, sheet and save over the prompt (`PutPrompt`), and a script's command
//! an Edit in the panel that saves at once (`build/command.rs`). Nothing is
//! collected here to be sent later: each edit is written as it is saved, and
//! has its Undo. A yard at an address takes few of them from here, and its
//! yardmaster is asked for the others (`LineChanges`). The read is the
//! drawer's `Line` read (`Model::read_build_line`); what is drawn of the
//! outcomes and who works a stage are the model's rules (`build_routes`,
//! `build_works`).

use gpui::{
    AnyElement, App, Context, Div, Entity, ExternalPaths, Focusable, FontWeight, SharedString,
    Window, div, prelude::*, px, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Disableable as _, Icon,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState},
    list::ListItem,
};

use super::chrome::{fault_line, read_failed};
use super::keys;
use super::metrics::{
    BUILD_DISC, BUILD_FOLD_LINES, BUILD_PLUS, BUILD_PLUS_HALO, BUILD_SHEET_HIGH, BUILD_STAGE_GAP,
    CONTROL_H, PANE_SIDE, RADIUS_CARD, RADIUS_CONTROL, READING_WIDTH, build_floor, build_margin,
    build_pane, build_rail, build_sheet_wide,
};
use super::motion;
use super::stagefile::{EditAt, READING, RESTORE, StageAt, StageEdit};
use super::state::SwitchFor;
use super::ui::{
    self, Choice, Picker, SEARCH_AT, bot_glyph, input as kit_input, kit_link, person_glyph,
    plus_glyph, select as kit_select, terminal_glyph_at, text_measured,
};
use super::words::begun;
use super::{Footplate, expanded_text_key};
use crate::api::{Client, LineFlow, LineGroup, LinePrompt, LineStage, LineStageFile, ReadyStage};
use crate::line_draft;
use crate::model::{self, FlowView, Model, PromptOwner, Selected, TextHeld};
use crate::select;
use crate::theme::{
    Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_QUESTION, TYPE_TITLE, veiled,
};

/// What the button that asks the yardmaster for a change of a line says.
pub(crate) const ASK_YARDMASTER: &str = "Ask Yardmaster";

/// How a line is changed from this window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LineChanges {
    /// On the track alone, until one save writes all of them: a yard that
    /// takes a flow whole, on any machine (`build/draft.rs`).
    Draft,
    /// By this machine's yardr, at once.
    Here,
    /// By the yardmaster of a yard at an address, who is asked: such a yard
    /// takes no flow, no route of a depot and no new group from here.
    Asked,
}

/// The stage Build has picked: its depot, flow (name and type) and stage.
/// A press on a stage picks it, and another press on it lets it go.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BuildPick {
    pub(crate) depot: String,
    pub(crate) flow: String,
    pub(crate) flow_type: String,
    pub(crate) stage: String,
}

impl BuildPick {
    /// The line itself, which no stage is picked of: what a rename of the line
    /// is of.
    pub(crate) fn line(depot: &str, flow: &str, flow_type: &str) -> Self {
        Self {
            depot: depot.into(),
            flow: flow.into(),
            flow_type: flow_type.into(),
            stage: String::new(),
        }
    }

    pub(crate) fn is_line(&self) -> bool {
        self.stage.is_empty()
    }

    /// The name of what is picked: the stage's, or the line's.
    pub(crate) fn name(&self) -> &str {
        match self.is_line() {
            true => &self.flow,
            false => &self.stage,
        }
    }
}

mod add;
mod command;
mod delete;
mod draft;
mod fromfile;
mod newline;
mod prompt;
mod repo;
mod role;
mod runs;
mod worker;
pub(super) use add::check_name;
pub(crate) use add::{BuildPlus, StationForm};
pub(crate) use command::BuildCmd;
pub(crate) use draft::LineSheet;
pub(crate) use fromfile::FileFor;
pub(crate) use newline::{
    BuildNewLine, NEW_LINE, NEW_LINE_KEY, Stood, Wanted as LineWanted, first_line_depot, flowless,
    followed_flows, make_line, name_held as line_name_held, starts_choices,
};
pub(crate) use role::BuildRole;
mod rename;
pub(crate) use rename::BuildRename;
pub(crate) use worker::WorkerEdit;

/// A glyph's size in a disc, as the kit draws it.
const GLYPH: f32 = 18.;

/// The stage where beads wait until they are asked for, by its name, which the
/// yard gives it.
const BACKLOG: &str = "backlog";

/// The glyph of a stage that no group of this yard works, by the word of
/// [`model::line_who`]: a flag where the bead's way ends, a link where another
/// yard serves it, a tray for the backlog, where beads wait and nobody is
/// missed, and a person to add anywhere else.
fn unworked_icon(who: &str, stage: &str) -> IconName {
    match (who, stage) {
        ("end", _) => IconName::Flag,
        ("peer", _) => IconName::Link,
        (_, BACKLOG) => IconName::Inbox,
        _ => IconName::UserPlus,
    }
}

/// Whether beads would come to `stage` and find nobody.
fn seat_free(stage: &LineStage) -> bool {
    model::line_who(stage) == "nobody" && stage.stage != BACKLOG
}

/// What stands between a disc and its words.
const BUILD_WORDS_GAP: f32 = 12.;

/// The width of the panel's quiet labels, and the height of the row over the
/// narrow page, in rems.
const FACT_LABEL: f32 = 7.;
const PAGE_HEAD: f32 = 2.5;

/// The float that says where a flow is read from: its width, and how far in
/// from the pane's side it stands, under the words it hangs from.
const BUILD_SOURCE_WIDE: f32 = 440.;
const BUILD_SOURCE_SIDE: f32 = 24.;

/// What stands under the buttons of a form in Build: its padding, which comes
/// in view with them so that the form is seen to end.
const FORM_EDGE: f32 = 16.;

impl Footplate {
    /// After each read of a depot's line: lets go of the undo kept
    /// (`build_undo`) where the line no longer stands as its write left it,
    /// since what it would put back is not what was changed any more.
    pub(crate) fn drop_stale_build_undo(&mut self, depot: &str) {
        let line = self.model.as_ref().and_then(|m| m.line_now(depot));
        if let (Some(undo), Some(line)) = (&self.build_undo, line)
            && !undo_holds(undo, line)
        {
            self.build_undo = None;
        }
    }

    /// The last write of Build that ⌘Z takes back, where Build stands on its
    /// depot.
    pub(crate) fn build_undoes(&self) -> Option<&model::Undo> {
        let undo = (self.build_undo.as_ref())
            .filter(|undo| self.build_writes(matches!(undo, model::Undo::Runs(_))))?;
        let depot = match undo {
            model::Undo::Flow(flow) => &flow.depot,
            model::Undo::Worker(worker) => &worker.depot,
            model::Undo::Command(command) => &command.depot,
            model::Undo::Runs(runs) => &runs.depot,
            model::Undo::Prompt(prompt) => &prompt.depot,
            model::Undo::Line(line) => &line.depot,
            model::Undo::LineNamed(line) => &line.depot,
            // It left the depot's page, or the one it was asked on.
            model::Undo::LineGone(line) => {
                let on = self.model.as_ref()?.selected()?;
                let here = matches!(on, Selected::Line(at) | Selected::Flow(at, _, _)
                    if *at == line.depot);
                return here.then_some(undo);
            }
            _ => return None,
        };
        let model = self.model.as_ref()?;
        (model.building()
            && matches!(model.selected(), Some(Selected::Flow(at, _, _)) if at == depot))
        .then_some(undo)
    }

    /// Whether what Build writes waits: another write of it is with the yard,
    /// or the line on screen is from before the last one, read again and not
    /// yet answered. The line stays in view meanwhile, and what is made of it
    /// could put back what that write changed.
    pub(crate) fn line_held(&self) -> bool {
        self.line_filing || self.line_stale()
    }

    /// Whether the line on screen is from before the last write, being read
    /// again or not read: no text of it is opened to be edited.
    pub(crate) fn line_stale(&self) -> bool {
        self.model.as_ref().is_some_and(Model::line_stale)
    }

    /// The panel follows a stage to its new name once the line that has it
    /// is read: until then the line on screen has the old one. A pick made
    /// meanwhile stays.
    pub(crate) fn build_pick_follows(&mut self, depot: &str) {
        let Some((pick, _)) = self.build_pick_to.as_ref() else {
            return;
        };
        let Some(line) = (self.model.as_ref())
            .filter(|_| pick.depot == depot)
            .and_then(|m| m.line_now(depot))
        else {
            return;
        };
        let flow = (line.flows.iter())
            .find(|flow| flow.name == pick.flow && flow.flow_type == pick.flow_type);
        let stages: Vec<String> = flow
            .map(|flow| flow.stages.iter().map(|s| s.stage.clone()).collect())
            .unwrap_or_default();
        if let Some((pick, to)) = self.build_pick_to.take()
            && stages.contains(&to)
            && let Some(open) = self.build_pick.as_mut().filter(|now| **now == pick)
        {
            open.stage = to;
        }
    }

    /// Undo of a rename takes the panel back to the old name, once the line
    /// has it. One pressed before the new name was read leaves the panel
    /// where it stands.
    fn build_pick_back(&mut self, edit: &model::FlowRestore) {
        let Some(renamed) = &edit.renamed else {
            return;
        };
        self.build_pick_to = (self.build_pick.clone())
            .filter(|pick| {
                pick.depot == edit.depot && pick.flow == edit.flow && pick.stage == edit.stage
            })
            .map(|pick| (pick, renamed.from.clone()));
    }

    /// Whether the panel of the stage picked, in the flow Build shows, is of
    /// what `at` edits: what a save of it left is said there.
    pub(crate) fn build_panel_is_of(&self, at: &EditAt) -> bool {
        let Some((pick, model)) = self.build_pick.as_ref().zip(self.model.as_ref()) else {
            return false;
        };
        let BuildPick {
            depot,
            flow,
            flow_type,
            stage,
        } = pick;
        let open = Selected::Flow(depot.clone(), flow.clone(), flow_type.clone());
        if model.selected() != Some(&open) {
            return false;
        }
        // A flow's own file is said of in the head, which stands over the
        // panel.
        if let EditAt::FlowFile { at, .. } = at {
            return (&at.depot, &at.flow, &at.flow_type) == (depot, flow, flow_type);
        }
        if let Some(at) = at.stage() {
            return (&at.depot, &at.flow, &at.flow_type, &at.stage)
                == (depot, flow, flow_type, stage);
        }
        let Some((of, PromptOwner::Group(group))) = at.prompt_of() else {
            return false;
        };
        of == depot
            && model.line_read_for(depot).is_some_and(|line| {
                (line.flows.iter())
                    .filter(|read| read.name == *flow && read.flow_type == *flow_type)
                    .flat_map(|read| &read.stages)
                    .filter(|read| read.stage == *stage)
                    .filter_map(|read| read.route.as_ref()?.chain.first())
                    .any(|served| served.name == *group)
            })
    }

    /// After each read of a depot's line: a question before a stage is
    /// deleted, or the field of its name, goes with a stage that is gone from
    /// its flow, and a new stage's form with its flow, since none of them is
    /// drawn any more and each would keep the keys. All else that is open
    /// stays with what was typed in it.
    pub(crate) fn build_forms_follow(&mut self, depot: &str, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let Some(line) = model.line_now(depot) else {
            return;
        };
        let gone = |name: &str, kind: &str, stage: Option<&str>| {
            !(line.flows.iter())
                .filter(|flow| flow.name == name && flow.flow_type == kind)
                .any(|flow| stage.is_none_or(|stage| flow.stages.iter().any(|s| s.stage == stage)))
        };
        let left = |pick: &BuildPick| {
            let stage = (!pick.is_line()).then_some(pick.stage.as_str());
            pick.depot == depot && gone(&pick.flow, &pick.flow_type, stage)
        };
        let delete = self.build_delete.as_ref().is_some_and(left);
        let rename =
            (self.build_rename.as_ref()).is_some_and(|open| !open.sending && left(&open.pick));
        let plus = self.build_plus.as_ref().is_some_and(|form| {
            !form.fields.sending && form.depot == depot && gone(&form.flow, &form.flow_type, None)
        });
        let mut fields = Vec::new();
        if delete {
            self.build_delete = None;
        }
        if rename {
            fields.extend(self.build_rename.take().map(|open| open.field));
        }
        if plus && let Some(form) = self.build_plus.take() {
            fields.extend([form.field, form.fields.group, form.fields.cmd]);
        }
        if fields.is_empty() {
            return;
        }
        // The keys are the window's again where one of the fields had them.
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                if (fields.iter()).any(|field| field.focus_handle(cx).is_focused(window)) {
                    window.focus(&focus, cx);
                }
            });
        });
    }

    /// How the operator changes a line from this window, if they can.
    pub(crate) fn line_changes(&self) -> Option<LineChanges> {
        let model = self.model.as_ref().filter(|model| model.is_operator())?;
        if self.switch_yardr().is_some() {
            return Some(LineChanges::Here);
        }
        let far = matches!(self.switch_for(), SwitchFor::Far);
        (far && model.can_write(model::YARDMASTER)).then_some(LineChanges::Asked)
    }

    /// Whether a change of a line is the yardmaster's to make, who is asked.
    pub(super) fn line_asked(&self) -> bool {
        self.line_changes() == Some(LineChanges::Asked)
    }

    /// What the button that makes a change of a line is called: `here`, or
    /// that the yardmaster is asked for it.
    pub(super) fn line_act(&self, here: &'static str) -> &'static str {
        match self.line_asked() {
            true => ASK_YARDMASTER,
            false => here,
        }
    }

    /// Puts what is asked of the yardmaster in their line, for the person to
    /// read and send.
    pub(super) fn ask_for_line(&self, asked: model::LineAsked, cx: &mut Context<Self>) {
        self.ask_line_words(asked.words(), cx)
    }

    /// The same with `words` of several.
    fn ask_line_words(&self, words: String, cx: &mut Context<Self>) {
        let (handle, this) = (self.handle, cx.entity());
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| this.open_line_chat(words, window, cx))
            });
        });
        cx.notify();
    }

    /// Whether a write of Build's would be made now: the operator's, with the
    /// yard there and no other write on its way. All of them go through this
    /// machine's yardr but `runs`, how a group runs, which a yard at an address
    /// takes as well.
    fn build_writes(&self, runs: bool) -> bool {
        !self.line_filing
            && !self.reconnecting()
            && match self.line_changes() {
                Some(LineChanges::Here) => true,
                Some(LineChanges::Asked) => runs,
                Some(LineChanges::Draft) | None => false,
            }
    }

    /// Whether what a toast offers can be done now. An undo of Build's that
    /// would not be made stays offered: a press does not spend it.
    pub(crate) fn can_act(&self, act: &model::NoticeAct) -> bool {
        use model::{NoticeAct, Undo};
        match act {
            NoticeAct::Undo(
                Undo::Flow(_)
                | Undo::Worker(_)
                | Undo::Command(_)
                | Undo::Prompt(_)
                | Undo::Line(_)
                | Undo::LineGone(_)
                | Undo::LineNamed(_),
            ) => self.build_writes(false),
            NoticeAct::Undo(Undo::Runs(_)) => self.build_writes(true),
            _ => true,
        }
    }

    /// Which view of the flow stands. Build replaces the list or the board in
    /// place and reads the depot's line; the stage the context drawer stands
    /// on comes with it as the picked one, and the list is come back to where
    /// it stood. What is begun in a form or an editor waits for Build to be
    /// back; what a press opened on the line, and a question, do not.
    pub(crate) fn set_flow_view(&mut self, view: FlowView, cx: &mut Context<Self>) {
        let selected = self.model.as_ref().and_then(Model::selected).cloned();
        let was = self.model.as_ref().is_some_and(Model::building);
        if view == FlowView::Build {
            if !was {
                self.build_takes_context(cx);
                self.build_return = selected.map(|row| (row, self.decision.offset().y));
                self.decision.set_offset(gpui::point(px(0.), px(0.)));
                self.build_opening = true;
            }
        } else {
            if was {
                let back =
                    (self.build_return.take()).filter(|(row, _)| Some(row) == selected.as_ref());
                let y = back.map_or(px(0.), |(_, y)| y);
                self.decision.set_offset(gpui::point(px(0.), y));
            }
            self.build_opening = false;
            self.build_whole.clear();
            self.build_new_line = None;
            self.build_delete = None;
        }
        self.source_details = None;
        self.line_sheet = None;
        self.build_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.change(cx, |m| m.set_flow_view(view));
    }

    /// The stage the context drawer stands on is the picked one as its flow
    /// opens in Build, and the drawer shuts: the panel says the same of it.
    /// Not where something is begun on another stage, nor from a drawer with
    /// an editor in it, which stands on.
    fn build_takes_context(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.context.as_ref().filter(|_| self.stage_edit.is_none()) else {
            return;
        };
        if let model::ContextSubject::Stage {
            depot,
            flow,
            flow_type,
            stage,
        } = &open.subject
            && self.build_cmd.is_none()
            && self.build_rename.is_none()
            && self.build_plus.is_none()
            && !self.worker_chosen()
            && matches!(self.model.as_ref().and_then(Model::selected),
                Some(Selected::Flow(d, f, t)) if (d, f, t) == (depot, flow, flow_type))
        {
            self.build_pick = Some(BuildPick {
                depot: depot.clone(),
                flow: flow.clone(),
                flow_type: flow_type.clone(),
                stage: stage.clone(),
            });
        }
        self.shut_context(cx);
    }

    /// The stage Build opens on: the first of the flow with a bead at work,
    /// where the pane holds its panel beside the track. A stage that is picked
    /// already on this flow, or a stage being added to it, stands instead.
    fn sync_build_opening(&mut self, window: &Window) {
        if !std::mem::take(&mut self.build_opening) {
            return;
        }
        let rem = f32::from(window.rem_size());
        let Some(model) = self.model.as_ref().filter(|model| model.building()) else {
            return;
        };
        let pane = build_pane(window.viewport_size().width, rem, model.beside());
        let Some(Selected::Flow(depot, name, flow_type)) = model.selected() else {
            return;
        };
        let here = |d: &String, f: &String, t: &String| (d, f, t) == (depot, name, flow_type);
        let stands = (self.build_pick.as_ref())
            .is_some_and(|pick| here(&pick.depot, &pick.flow, &pick.flow_type))
            || (self.build_plus.as_ref())
                .is_some_and(|plus| here(&plus.depot, &plus.flow, &plus.flow_type));
        if stands || build_rail(pane, rem).is_none() {
            return;
        }
        let working = (model.flow(depot, name, flow_type))
            .and_then(|flow| {
                (flow.stages.iter()).find(|stage| stage.beads.iter().any(|bead| bead.working))
            })
            .map(|stage| BuildPick {
                depot: depot.clone(),
                flow: name.clone(),
                flow_type: flow_type.clone(),
                stage: stage.stage.clone(),
            });
        if working.is_some() {
            self.build_pick = working;
        }
    }

    /// A press on a stage picks it, and a press on the one picked lets it
    /// go.
    fn build_pick_stage(&mut self, pick: BuildPick, cx: &mut Context<Self>) {
        self.decision.set_offset(gpui::point(px(0.), px(0.)));
        self.build_plus = None;
        self.build_pick = match self.build_pick.as_ref() == Some(&pick) {
            true => None,
            false => Some(pick),
        };
        // The command editor is of the stage that was picked: what is typed
        // in it goes with the pick, as Cancel drops it. The line's name is over
        // every stage of it.
        self.build_cmd = None;
        self.build_rename.take_if(|open| !open.pick.is_line());
        self.build_file_said = None;
        cx.notify();
    }

    /// The head's way to the yardmaster's conversation beside the line, and
    /// away from it again.
    pub(crate) fn build_chat_button(&self, model: &Model, cx: &mut Context<Self>) -> Button {
        let label = match model.beside() {
            true => "Hide Chat",
            false => ASK_YARDMASTER,
        };
        let button = ui::button_plain("build chat", label)
            .icon(IconName::MessageCircle)
            .on_click(cx.listener(|this, _, window, cx| this.toggle_build_chat(window, cx)));
        let key = keys::spell("alt-y", super::MAC);
        ui::tipped(button, "build chat", ui::tip_of(label, Some(key)))
    }

    /// Whether a page of the keys scrolls the track: nothing is picked or
    /// being added on it, and no editor or form stands over it.
    pub(crate) fn build_track_scrolls(&self) -> bool {
        self.new_line_form().is_none()
            && !self.build_editor_stands()
            && !self.station_form_shown(StationForm::Add)
            && self.build_picked_place().is_none()
            && self.model.as_ref().is_some_and(|model| {
                matches!(model.selected(), Some(Selected::Flow(depot, _, _))
                    if model.line_read_for(depot).is_some())
            })
    }

    /// Where on the flow that shows the picked stage stands.
    fn build_picked_place(&self) -> Option<usize> {
        let pick = self.build_pick.as_ref()?;
        let model = self.model.as_ref()?;
        let Some(Selected::Flow(depot, name, kind)) = model.selected() else {
            return None;
        };
        if (&pick.depot, &pick.flow, &pick.flow_type) != (depot, name, kind) {
            return None;
        }
        let line = model.line_read_for(depot)?;
        let flow = (line.flows.iter()).find(|f| f.name == *name && f.flow_type == *kind)?;
        flow.stages
            .iter()
            .position(|stage| stage.stage == pick.stage)
    }

    /// Ask Yardmaster, and its key: the shared conversation in a column
    /// beside the line, or, pressed again, away. Where the window has no room
    /// for the column it is Crew, with what Build shows in the draft, since
    /// nothing else says there what is asked about.
    pub(crate) fn toggle_build_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self
            .model
            .as_ref()
            .filter(|m| m.building() && m.can_write(model::YARDMASTER))
        else {
            return;
        };
        if self.build_editor_stands() && !model.room() {
            return;
        }
        if model.beside() {
            self.change_in_window(Some(window), cx, |m| m.set_build_chat(false));
            window.focus(&self.focus.clone(), cx);
        } else {
            let context = match model.room() {
                true => String::new(),
                false => format!("{} — ", self.build_on()),
            };
            self.open_line_chat(context, window, cx);
        }
    }

    /// At the start of each frame where Build or the form of a new line
    /// stands: the depot picker's kit Select made where missing, given its
    /// depots and the shown one (or the one a new line is made for), and
    /// opened where the `build-depots` shot asked it open.
    pub(crate) fn sync_build_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet_open() {
            return;
        }
        self.sync_build_opening(window);
        self.sync_worker(window, cx);
        self.sync_role(window, cx);
        self.sync_add(window, cx);
        #[cfg(debug_assertions)]
        if self.build_new_line_pending && self.makes_lines() {
            self.shot_new_line("build-new-line", window, cx);
        }
        #[cfg(debug_assertions)]
        if self.build_line_menu_pending && self.makes_lines() {
            self.build_line_menu_pending = false;
            self.providers_menu = Some("line yardr default ".into());
            cx.notify();
        }
        self.sync_new_line(window, cx);
        let making = self.new_line_form().map(|form| form.depot.clone());
        let makes = self.offers_new_line();
        let Some((items, chosen)) = self.model.as_ref().and_then(|model| {
            (model.building() || making.is_some()).then(|| {
                let depot = match (making, model.selected()) {
                    (Some(depot), _) => depot,
                    (None, Some(Selected::Flow(depot, _, _))) => depot.clone(),
                    _ => String::new(),
                };
                (Self::build_depot_choices(model, makes), depot)
            })
        }) else {
            return;
        };
        let make = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            Picker::new(
                searchable,
                |this, value, window, cx| {
                    window.focus(&this.focus, cx);
                    this.build_pick_depot(&value, window, cx);
                },
                window,
                cx,
            )
        };
        let mut picker = self
            .build_depot_picker
            .take()
            .unwrap_or_else(|| make(items.len() > SEARCH_AT, window, cx));
        picker.sync(items, &chosen, make, window, cx);
        #[cfg(debug_assertions)]
        if self.build_depots_asked && !chosen.is_empty() {
            self.build_depots_asked = false;
            picker.open_later(window, cx);
        }
        self.build_depot_picker = Some(picker);
    }

    /// Whether Build's depot picker list stands open and in view, in its
    /// head or in the form of a new line.
    pub(crate) fn build_depot_open(&self, cx: &App) -> bool {
        !self.sheet_open()
            && (self.model.as_ref().is_some_and(Model::building) || self.new_line_form().is_some())
            && (self.build_depot_picker.as_ref()).is_some_and(|picker| picker.is_open(cx))
    }

    /// Whether the focus is in one of Build's fields (the command's or a new
    /// stage's name): its keys are text, as the editor's are. The prompt's
    /// and the stage file's fields are the editor's (`stage_field_focused`).
    pub(crate) fn build_field_focused(&self, window: &Window, cx: &App) -> bool {
        let focused = |field: &Entity<InputState>| field.focus_handle(cx).is_focused(window);
        // A form that waits out of view has no key, whatever list of its was
        // left open.
        let worker = (self.build_worker.as_ref())
            .filter(|_| self.station_form_shown(StationForm::Worker))
            .map(|edit| &edit.fields);
        let add = (self.build_plus.as_ref()).filter(|_| self.station_form_shown(StationForm::Add));
        worker.is_some_and(|fields| {
            focused(&fields.group) || focused(&fields.cmd) || fields.list_open(cx)
        }) || (self.build_worker.as_ref()).is_some_and(|edit| edit.runs.list_open(cx))
            && self.station_form_shown(StationForm::Worker)
            || self
                .build_cmd
                .as_ref()
                .is_some_and(|edit| focused(&edit.field))
            || self.new_line_focused(window, cx)
            || self.role_open(window, cx)
            || (self.line_sheet.as_ref())
                .is_some_and(|sheet| self.line_sheet_stands() && focused(&sheet.typeback))
            || add.is_some_and(|edit| {
                focused(&edit.field)
                    || focused(&edit.fields.group)
                    || focused(&edit.fields.cmd)
                    || edit.fields.list_open(cx)
            })
            || self
                .build_rename
                .as_ref()
                .is_some_and(|edit| focused(&edit.field))
    }

    /// What Build shows, as the `on` line of what is mailed from the
    /// yardmaster's column beside it: the flow it stands on in its depot, and
    /// the stage picked on that flow, if one is; or the depot whose new line's
    /// form stands in the track's place.
    pub(crate) fn build_on(&self) -> String {
        if let Some(form) = self.new_line_form() {
            return model::on_line(&["Build", &form.depot, "New Line"]);
        }
        let Some(Selected::Flow(depot, flow, flow_type)) =
            self.model.as_ref().and_then(Model::selected)
        else {
            return model::on_line(&["Build"]);
        };
        let stage = self
            .build_pick
            .as_ref()
            .filter(|pick| (&pick.depot, &pick.flow, &pick.flow_type) == (depot, flow, flow_type))
            .map_or("", |pick| pick.stage.as_str());
        model::on_line(&["Build", depot, flow, stage])
    }

    /// Both presses replace one store flow as the local operator. The old
    /// text is kept for the toast's Undo and ⌘Z (`build_undo`). The yard is
    /// asked right before the write whether the flow is still the one it was
    /// made from ([`flow_now`]).
    pub(crate) fn build_set_flow(
        &mut self,
        edit: model::FlowRestore,
        undo: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(mut yardr) = self.switch_yardr() else {
            return;
        };
        let (Some(model), Some(client)) = (&self.model, self.client.clone()) else {
            return;
        };
        // An undo puts back what the last write changed, whatever the line on
        // screen says of it, so it waits for no read but the write's own.
        let held = match undo {
            true => self.line_filing,
            false => self.line_held(),
        };
        if held || self.reconnecting() || !model.is_operator() {
            return;
        }
        let name = edit.flow.clone();
        let text = if undo {
            edit.text.clone()
        } else {
            edit.after.clone()
        };
        if let Some(line) = model.line_now(&edit.depot) {
            let expected = if undo { &edit.after } else { &edit.text };
            if !line.flows.iter().any(|flow| {
                flow.in_store()
                    && flow.name == name
                    && model::line_flow_json(&flow.stages) == *expected
            }) {
                self.build_undo = None;
                self.notice(format!("{name} changed since."), cx);
                return self.build_read_again(&edit.depot, cx);
            }
        }
        yardr.actor = Some(model.me().to_string());
        self.line_filing = true;
        self.build_undo = None;
        // The yard tells of the flow before its routes are back.
        if undo {
            self.build_pick_back(&edit);
        }
        cx.notify();
        let session = self.session;
        let added = edit.added.clone();
        let renamed = edit.renamed.clone();
        let written = edit.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    flow_now(&client, &written)?;
                    if undo && let Some(renamed) = &renamed {
                        rename::moved_since(&client, renamed)?;
                    }
                    yardr.set_flow(&name, &text)?;
                    if undo && let Some(renamed) = &renamed {
                        rename::unrename(&yardr, renamed)?;
                    }
                    if undo && let Some(added) = added {
                        for id in added.route_ids {
                            yardr.remove_route(&id).map_err(|e| {
                                format!("Flow restored but route {id} could not be removed: {e}")
                            })?;
                        }
                    }
                    Ok::<_, String>(())
                })
                .await;
            this.update(cx, |this, cx| {
                if this.session == session {
                    this.line_filing = false;
                    this.build_undo = (result.is_ok() && !undo)
                        .then(|| model::Undo::Flow(Box::new(edit.clone())));
                    // One that went half way has put the flow back.
                    if undo {
                        this.build_pick_back(&edit);
                    }
                    if result.is_ok()
                        && !undo
                        && this.build_pick.as_ref().is_some_and(|pick| {
                            pick.depot == edit.depot
                                && pick.flow == edit.flow
                                && pick.stage == edit.stage
                        })
                    {
                        this.build_pick = None;
                        this.build_cmd = None;
                    }
                } else if let Some(held) = this.held.values_mut().find(|h| h.session == session) {
                    held.line_filing = false;
                }
                match result {
                    Ok(()) => this.change_in(session, cx, |m| {
                        let mut effects = m.reread_line(&edit.depot);
                        if edit.added.is_some() || edit.renamed.is_some() {
                            effects.extend(m.reread_groups());
                        }
                        m.notice = if undo {
                            model::Notice::done(if edit.added.is_some() {
                                format!("{} removed", edit.stage)
                            } else if let Some(renamed) = &edit.renamed {
                                format!("{} is {} again", edit.stage, renamed.from)
                            } else {
                                format!("{} restored", edit.stage)
                            })
                        } else {
                            edit.applied()
                        };
                        effects
                    }),
                    Err(why) => {
                        // Some of it may be written, or the flow is another's
                        // now: Build shows what the yard has.
                        this.change_in(session, cx, |m| {
                            let mut effects = m.reread_line(&edit.depot);
                            effects.extend(m.reread_groups());
                            effects
                        });
                        let action = if edit.added.is_some() || undo && edit.renamed.is_some() {
                            "Undo failed"
                        } else if undo {
                            "Not restored"
                        } else {
                            "Not deleted"
                        };
                        this.notice_in(
                            session,
                            format!("{action}: {}.", why.trim_end_matches('.')),
                            cx,
                        );
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Cancel, on the naming of a stage: shuts the question, and what was
    /// typed goes with it.
    pub(super) fn build_cancel_plus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.build_plus.take().is_some() {
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// Try Again: reads the depot's line again, after a read that failed.
    pub(crate) fn build_read_again(&mut self, depot: &str, cx: &mut Context<Self>) {
        let depot = depot.to_string();
        self.change(cx, move |m| m.reread_line(&depot));
    }

    /// The depot's line could not be read: what was said of it, and Try
    /// Again. It stands where the track would, or over the track the last
    /// read left. None where nothing failed.
    pub(crate) fn line_failed_row(
        &self,
        model: &Model,
        depot: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let why = model.line_why()?;
        let at = depot.to_string();
        Some(read_failed(
            "build unread",
            "The line could not be read.",
            why,
            ui::button_bezel("build again", "Try Again")
                .on_click(cx.listener(move |this, _, _, cx| this.build_read_again(&at, cx))),
            palette,
        ))
    }

    /// A pick in the depot picker opens that depot's own flow in Build (the
    /// flow with no type, else its first), or the form of its first line
    /// where it has none.
    pub(crate) fn build_pick_depot(
        &mut self,
        depot: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bare = |model: &Model| model.depot(depot).is_some_and(|d| d.flows.is_empty());
        if self.model.as_ref().is_some_and(bare) {
            return self.build_open_new_line(depot, window, cx);
        }
        self.build_new_line = None;
        let Some(to) = self.model.as_ref().and_then(|model| {
            let flows = &model.depot(depot)?.flows;
            let flow = flows
                .iter()
                .find(|flow| flow.flow_type.is_empty())
                .or_else(|| flows.first())?;
            Some(Selected::Flow(
                depot.to_string(),
                flow.name.clone(),
                flow.flow_type.clone(),
            ))
        }) else {
            return cx.notify();
        };
        self.select(to, window, cx);
        // The form over the Overview may stand while a depot gets a flow.
        self.change(cx, |m| m.set_flow_view(FlowView::Build));
    }

    /// The depots Build's depot picker offers, in the served order: those
    /// with a flow to draw and, where the window `makes` lines, those with
    /// none, which say so where others have one. A depot whose flows could
    /// not be read is not one with none.
    pub(crate) fn build_depot_choices(model: &Model, makes: bool) -> Vec<Choice> {
        let mixed = model.depots().iter().any(|depot| !depot.flows.is_empty());
        (model.depots().iter())
            .filter_map(|depot| {
                let name = depot.name.clone();
                let selector = format!("build depot {name}");
                let choice = Choice::new(name.clone(), name, selector);
                match depot.flows.is_empty() {
                    false => Some(choice),
                    true => (makes && flowless(depot)).then(|| match mixed {
                        true => choice.note("no flow"),
                        false => choice,
                    }),
                }
            })
            .collect()
    }

    /// The depot picker of Build's head and of the Overview's new line: the
    /// kit's Select over `build_depot_choices`, as wide as it is given room.
    /// Where that is too little its name is cut and not its mark. Its list is
    /// as wide as it, or `list` where a name wants more than the head has. It
    /// is off as the form's fields are while a line is being made.
    pub(crate) fn build_depot_picker(&self, depot: &str, list: Option<gpui::Rems>) -> Div {
        let making = self.new_line_form().is_some_and(|form| form.sending);
        div()
            .min_w_0()
            .debug_selector(|| "build depot".to_string())
            .when_some(self.build_depot_picker.as_ref(), |el, picker| {
                el.child(
                    kit_select(picker)
                        .when_some(list, |el, list| el.menu_width(list))
                        .placeholder(depot.to_string())
                        .disabled(making),
                )
            })
    }

    /// The flow's pane in Build: its track, or the form of a new line in its
    /// place. It says where the line is not read: on its way, refused, from a
    /// yard too old for it, or for a window that is not the operator's.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flow_build(
        &self,
        model: &Model,
        depot: &str,
        name: &str,
        flow_type: &str,
        pane: f32,
        rem: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = div()
            .id("flow build")
            .debug_selector(|| "flow build".to_string())
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col();
        let quiet = |at: &'static str, words: String| {
            body_quiet(div().debug_selector(move || at.to_string()), palette).child(words)
        };
        if model.line_unserved() {
            return body
                .overflow_y_scroll()
                .track_scroll(&self.decision)
                .child(quiet("build too old", model::LINE_TOO_OLD.to_string()))
                .into_any_element();
        }
        if !model.is_operator() {
            return body
                .overflow_y_scroll()
                .track_scroll(&self.decision)
                .child(quiet("build operator", "Build is the operator's.".into()))
                .into_any_element();
        }
        let unread = self
            .line_failed_row(model, depot, palette, cx)
            .map(|row| row.px(px(PANE_SIDE)).pt_4());
        // The form of a new line stands in the track's place, which may be
        // another depot's.
        if let Some(form) = self.new_line_form() {
            return body
                .overflow_y_scroll()
                .track_scroll(&self.decision)
                .child(self.build_new_line_block(model, form, pane, palette, cx))
                .into_any_element();
        }
        // A line that is being renamed has its name in view before it is read.
        let this = BuildPick::line(depot, name, flow_type);
        let naming_line = self
            .build_rename
            .as_ref()
            .is_some_and(|open| open.pick == this);
        let Some(line) = model.line_read_for(depot) else {
            let head = naming_line.then(|| self.build_name(this, None, false, palette, cx));
            let body = body
                .overflow_y_scroll()
                .track_scroll(&self.decision)
                .children(head);
            return match unread {
                Some(unread) => body.child(unread),
                None => body.child(quiet("build reading", "Reading the line…".to_string())),
            }
            .into_any_element();
        };
        let Some(flow) = line
            .flows
            .iter()
            .find(|flow| flow.name == name && flow.flow_type == flow_type)
        else {
            // One made or gone back to a moment ago is in no read yet.
            let body = body.overflow_y_scroll().track_scroll(&self.decision);
            return match unread {
                Some(unread) => body.child(unread),
                None if model.line_stale() => {
                    body.child(quiet("build reading", "Reading the line…".to_string()))
                }
                None => body.child(quiet("build gone", format!("The line has no flow {name}."))),
            }
            .into_any_element();
        };

        let floor = build_floor(pane, rem);
        let adds = self.flow_changes(flow).is_some();
        let rail = build_rail(pane, rem);
        let detail = pane - rail.unwrap_or(0.);
        let naming = self.build_naming(depot, flow, palette, cx);
        // One with no place of its own left is drawn over any flow.
        let unplaced = self.editor_unplaced(depot);
        let editing = self.stage_edit.as_ref().filter(|edit| {
            edit.at.file().is_some_and(|at| {
                unplaced
                    || (at.depot == depot && at.flow == flow.name && at.flow_type == flow.flow_type)
            })
        });
        let picked = self
            .build_pick
            .as_ref()
            .filter(|pick| {
                pick.depot == depot && pick.flow == flow.name && pick.flow_type == flow.flow_type
            })
            .and_then(|pick| {
                flow.stages
                    .iter()
                    .position(|stage| stage.stage == pick.stage)
            });
        // The layer over the pane, where one stands: the stage file's
        // editor, or a group's prompt's (of a group a stage of this flow
        // names), or where the flow is read from. One stands at a time, since
        // each is a layer that takes the presses.
        let prompting = (self.stage_edit.as_ref())
            .and_then(|edit| edit.at.prompt_of())
            .filter(|(at, owner)| match owner {
                _ if unplaced => true,
                PromptOwner::Group(group) if *at == depot => flow.stages.iter().any(|stage| {
                    (stage.route.as_ref())
                        .is_some_and(|route| route.chain.iter().any(|on| on.name == *group))
                }),
                _ => false,
            });
        // Without the room for both, what is picked or added is a page in the
        // track's place.
        let single = rail.is_none() && (picked.is_some() || naming.is_some());
        let editor: Option<AnyElement> = if let Some(edit) = editing {
            Some(self.build_sheet(edit, flow, floor, pane, palette, cx))
        } else if let Some((at, owner)) = prompting {
            let of = match unplaced {
                true => format!("in {at}"),
                false => model::line_flow_heading(flow),
            };
            Some(self.build_prompt_sheet(at, owner, of, floor, pane, palette, cx))
        } else {
            None
        };
        let covered = editor.is_some();
        let named = naming_line || !(single && (floor || !covered));
        let sheet = editor.or_else(|| self.build_line_sheet(depot, flow, floor, pane, palette, cx));
        let covered = covered || sheet.is_some();
        let sheet = sheet.or_else(|| {
            self.build_source_layer(depot, flow, single && picked.is_some(), pane, palette, cx)
        });
        let mut content = div().relative().flex().flex_1().min_h_0().overflow_hidden();
        if !single {
            content = content.child(self.build_vertical(depot, flow, adds, palette, cx));
        }
        let panel = match naming {
            Some(naming) => Some(naming.into_any_element()),
            None => picked.map(|place| match single {
                true => self.build_page(depot, flow, place, palette, cx),
                false => self.build_panel(depot, flow, place, palette, cx),
            }),
        };
        if let Some(panel) = panel {
            content = content.child(
                div()
                    .id("stage details")
                    .debug_selector(|| "build details".to_string())
                    .w(px(detail))
                    .flex_none()
                    .min_h_0()
                    .when(!single, |el| el.border_l_1().border_color(palette.line))
                    // An editor's sheet has the scroll while it stands.
                    .when(!covered, |el| {
                        el.overflow_y_scroll().track_scroll(&self.decision)
                    })
                    .when(covered, |el| el.overflow_hidden())
                    .child(panel),
            );
        }
        body.children(unread)
            .when(named, |el| {
                let source = (self.flow_source_line(depot, flow, palette, cx))
                    .children(self.repo_gap_line(depot, flow, covered, palette, cx))
                    .children(self.draft_row(depot, flow, covered, palette, cx));
                el.child(self.build_name(this, Some(source), covered, palette, cx))
            })
            .child(content.children(sheet))
            .into_any_element()
    }

    /// Where the flow is read from, or how its two sources differ, as a layer
    /// over the pane: a small float under the source it was opened from, or a
    /// sheet for the comparison. On the narrow page its trigger is beside
    /// Back, and both stay in view over it.
    fn build_source_layer(
        &self,
        depot: &str,
        flow: &LineFlow,
        paged: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self.source_panel(depot, flow, palette, cx)?;
        let compares = flow.shadows.is_some();
        let (name, level) = match compares {
            true => ("build comparison", ui::Level::Sheet),
            false => ("build source panel", ui::Level::Pop),
        };
        let wide = match compares {
            true => build_sheet_wide(pane),
            false => (pane - 2. * BUILD_SOURCE_SIDE).min(BUILD_SOURCE_WIDE),
        };
        let card = div()
            .id(name)
            .debug_selector(move || name.to_string())
            .flex_none()
            .max_h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .p_4()
            .bg(palette.raised)
            .on_mouse_down_out(cx.listener(|this, press: &gpui::MouseDownEvent, _, cx| {
                // The words it was opened from shut it by their own press.
                let own = this.panel_spots.spot(super::stagefile::SOURCE_SPOT);
                if own.is_some_and(|own| own.contains(&press.position)) {
                    return;
                }
                this.source_details = None;
                cx.notify();
            }))
            .child(panel);
        let card = ui::floating(card, level, palette).w(px(wide));
        let layer = div()
            .id(SharedString::from(format!("{name} overlay")))
            .debug_selector(move || format!("{name} overlay"))
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .top(rems(match paged {
                true => PAGE_HEAD,
                false => 0.,
            }))
            .occlude()
            .pt_4()
            .pb_2()
            .flex()
            .flex_col()
            .px(px(match compares {
                true => build_margin(pane),
                false => BUILD_SOURCE_SIDE,
            }))
            .when(compares, |el| el.items_center())
            .child(motion::enter(
                card,
                name,
                motion::Kind::Drop,
                motion::Side::Below,
                cx,
            ));
        Some(layer.into_any_element())
    }

    /// The track, down the pane: a row for each stage on one thin line, and
    /// in each gap the "+" that puts a stage there and, by name, the ways out
    /// of the stage above it. A way back stands with the stage it leaves.
    fn build_vertical(
        &self,
        depot: &str,
        flow: &LineFlow,
        adds: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut track = div()
            .id("build row")
            .debug_selector(|| "build row".to_owned())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.build_scroll)
            .p_6()
            .flex()
            .flex_col();
        let mono = select::mono(cx);
        let (exits, ways) = model::build_routes(&flow.stages);
        for (at, stage) in flow.stages.iter().enumerate() {
            let next = flow.stages.get(at + 1);
            let mut item = div().relative().flex_none().flex().flex_col();
            if next.is_some() {
                item = item.child(
                    div()
                        .absolute()
                        .left(px(BUILD_DISC / 2.))
                        .top(px(BUILD_DISC / 2.))
                        .bottom(px(-BUILD_DISC / 2.))
                        .w_px()
                        .bg(palette.strong),
                );
            }
            item = item.child(self.build_stage_row(
                (depot, flow),
                stage,
                adds,
                mono.clone(),
                palette,
                cx,
            ));
            let branching = ways.iter().any(|way| way.from == at);
            let mut gap = div()
                .relative()
                .flex_none()
                .when(next.is_some(), |el| el.min_h(px(BUILD_STAGE_GAP)))
                .when(branching, |el| el.pt_1().pb_3().gap_1())
                .flex()
                .flex_col()
                .justify_center()
                .pl(px(BUILD_DISC + BUILD_WORDS_GAP))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint);
            // A stage goes in where the one above leads to the one below.
            if adds && next.is_some_and(|next| stage.next.contains(&next.stage)) {
                gap = gap.child(self.build_plus_control(
                    at,
                    (BUILD_DISC / 2., BUILD_STAGE_GAP / 2.),
                    (depot, &flow.name, &flow.flow_type),
                    stage.stage.clone(),
                    palette,
                    cx,
                ));
            }
            for exit in exits.iter().filter(|exit| exit.from == at) {
                let words = format!("{} → {}", exit.word, flow.stages[at + 1].stage);
                gap = gap.child(
                    div()
                        .debug_selector({
                            let key = format!("build exit {words}");
                            move || key.clone()
                        })
                        .child(words),
                );
            }
            for way in ways.iter().filter(|way| way.from == at) {
                gap = gap.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .debug_selector({
                            let key = format!("build route {}", way.words);
                            move || key.clone()
                        })
                        .child(div().text_color(palette.curve()).child(match way.to < at {
                            true => "↰",
                            false => "↳",
                        }))
                        .child(div().flex_1().min_w_0().child(way.words.clone())),
                );
            }
            track = track.child(item.child(gap));
        }
        track
    }

    pub(crate) fn cancel_build_delete(&mut self, cx: &mut Context<Self>) {
        self.build_delete = None;
        cx.notify();
    }

    fn build_delete_button(
        &self,
        pick: BuildPick,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<(Button, Option<gpui::Div>)> {
        let model = self.model.as_ref()?;
        let read = model
            .line_read_for(&pick.depot)?
            .flows
            .iter()
            .find(|flow| flow.name == pick.flow && flow.flow_type == pick.flow_type)?;
        let changes = self.flow_changes(read)?;
        let reason = model.build_delete_held(&pick.depot, read, &pick.stage);
        let selector = format!("build delete {}", pick.stage);
        let hang = (self.panel_spots).hang(&selector, super::agents::CONFIRM_TALL);
        let panel = if self.build_delete.as_ref() != Some(&pick) {
            None
        } else if let Some(why) = &reason {
            let ok = super::ui::button_bezel("build held ok", "Close")
                .on_click(cx.listener(|this, _, _, cx| this.cancel_build_delete(cx)));
            Some(super::agents::question_box(
                super::agents::Question::new("build held".into(), why.clone(), hang)
                    .wide(super::agents::EDIT_WIDE),
                div().flex().justify_end().child(ok),
                palette,
                cx,
                Self::cancel_build_delete,
            ))
        } else {
            let question =
                model::build_delete_question(model.depots(), &pick.depot, read, &pick.stage)?;
            let onto = model::build_onto(read, &pick.stage)?.to_string();
            let act = self.flow_act(read, "Delete");
            let kind = read.flow_type.clone();
            let edit = model::FlowRestore {
                added: None,
                renamed: None,
                depot: pick.depot.clone(),
                flow: pick.flow.clone(),
                stage: pick.stage.clone(),
                text: model::line_flow_json(&read.stages),
                after: model::line_flow_json(&model::without_stage(read, &pick.stage)?),
            };
            Some(super::agents::confirm_popover(
                super::agents::Question::new("build confirm".into(), question, hang)
                    .wide(super::agents::EDIT_WIDE)
                    .held(self.line_held()),
                "delete",
                act,
                changes == LineChanges::Here,
                palette,
                cx,
                Self::cancel_build_delete,
                move |this, cx| {
                    if this.line_held() {
                        return;
                    }
                    this.cancel_build_delete(cx);
                    match changes {
                        LineChanges::Draft => {
                            let stage = edit.stage.clone();
                            this.build_pick.take_if(|pick| {
                                (&pick.depot, &pick.stage) == (&edit.depot, &edit.stage)
                            });
                            let step = line_draft::Step::Removed { stage };
                            this.draft_take(&edit.depot, &kind, step, cx)
                        }
                        LineChanges::Here => this.build_set_flow(edit.clone(), false, cx),
                        LineChanges::Asked => this.ask_for_line(
                            model::LineAsked::StageRemoved {
                                line: &edit.flow,
                                stage: &edit.stage,
                                onto: &onto,
                            },
                            cx,
                        ),
                    }
                },
            ))
        };
        let tip = ui::tip_of(format!("Delete {}", pick.stage), None);
        let tip = match reason.clone() {
            Some(why) => tip.help(why),
            None => tip,
        };
        let button = ui::button_symbol(selector, IconName::Close, tip)
            .rounded_full()
            .size(px(BUILD_PLUS))
            .disabled(self.line_held() || self.reconnecting())
            .when(reason.is_some(), |el| el.opacity(0.5))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.build_plus = None;
                this.build_delete = Some(pick.clone());
                cx.notify();
            }));
        Some((button, panel))
    }

    /// One stage on the track: its disc, with its runner's glyph, and beside
    /// it its name over who works it. A press anywhere on the row picks it,
    /// but not while a stage is being added, whose form has the panel's
    /// place. At its right, under the pointer and while it is picked, is the
    /// × that takes the stage off the line.
    fn build_stage_row(
        &self,
        (depot, flow): (&str, &LineFlow),
        stage: &LineStage,
        editable: bool,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pick = BuildPick {
            depot: depot.to_string(),
            flow: flow.name.clone(),
            flow_type: flow.flow_type.clone(),
            stage: stage.stage.clone(),
        };
        let inserting = self.build_plus.as_ref().is_some_and(|plus| {
            plus.depot == depot && plus.flow == flow.name && plus.flow_type == flow.flow_type
        });
        let picked =
            !inserting && self.build_delete.as_ref().or(self.build_pick.as_ref()) == Some(&pick);
        let (who, code) = model::build_who(stage);
        let hover = SharedString::from(format!("build hover {}", stage.stage));
        let (delete, panel) = (!inserting)
            .then(|| self.build_delete_button(pick.clone(), palette, cx))
            .flatten()
            .map_or((None, None), |(button, panel)| (Some(button), panel));
        let name = stage.stage.clone();
        let mark = (self.model.as_ref())
            .and_then(|model| model.draft(depot, &flow.flow_type))
            .and_then(|draft| draft.marks().get(&name).copied());
        let tint = match picked {
            true => palette.text_accent,
            false => palette.faint,
        };
        let glyph: AnyElement = match model::line_who(stage) {
            "agents" => bot_glyph(GLYPH, tint).into_any_element(),
            "script" => terminal_glyph_at(GLYPH, tint).into_any_element(),
            "people" => person_glyph(GLYPH, tint).into_any_element(),
            unworked => Icon::new(unworked_icon(unworked, &stage.stage))
                .size(px(GLYPH))
                .text_color(tint)
                .into_any_element(),
        };
        let runs = (editable && model::line_who(stage) == "agents")
            .then(|| self.track_runs(&who))
            .flatten()
            .map(|summary| {
                let at = format!("build runs {name} {summary}");
                div()
                    .debug_selector(move || at.clone())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .truncate()
                    .child(summary)
            });
        let who_selector = format!("build who {name}");
        let mut who_words = div()
            .debug_selector({
                let who_selector = who_selector.clone();
                move || who_selector.clone()
            })
            .max_w_full()
            .min_w_0()
            .truncate()
            .overflow_hidden()
            .text_size(rems(match code {
                true => TYPE_CODE,
                false => TYPE_BODY,
            }))
            .text_color(palette.faint)
            .child(text_measured(&who_selector, who));
        if let (true, Some(mono)) = (code, mono) {
            who_words = who_words.font_family(mono);
        }
        let ground = match picked {
            true => palette.picked(),
            false => palette.raised,
        };
        let disc = div()
            .debug_selector({
                let name = name.clone();
                move || format!("build stage {name}")
            })
            .size(px(BUILD_DISC))
            .flex_none()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(ground)
            .when(!picked, |el| el.border_1().border_color(palette.strong))
            .when(picked, |el| el.border_2().border_color(palette.accent))
            // An empty seat, until someone is picked for it.
            .when(seat_free(stage), |el| el.border_dashed())
            // One that waits for the save of the line.
            .when(mark == Some("New"), |el| el.border_dashed())
            // The picked one keeps its fill under the pointer.
            .when(!inserting && !picked, |el| {
                el.group_hover(hover.clone(), |style| {
                    style.bg(veiled(palette.hover, ground))
                })
            })
            .child(glyph);
        let name_selector = format!("build name {name}");
        // The × beside the name, no taller than its line. Its question hangs
        // from it and to its right, so that both the stage and the ones its
        // beads go to stay in view.
        let delete = delete.map(|button| {
            let control = div()
                .flex_none()
                .my(px(-BUILD_PLUS / 4.))
                // A press on the × is not the row's.
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .when(!picked, |el| {
                    el.invisible()
                        .group_hover(hover.clone(), |style| style.visible())
                })
                .child(button);
            super::agents::kit_hang_aligned(
                control,
                format!("build delete {name}"),
                &self.panel_spots,
                panel,
                gpui_kit::base::Align::Start,
            )
        });
        let words = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .debug_selector({
                                let id = name_selector.clone();
                                move || id.clone()
                            })
                            .min_w_0()
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(match picked {
                                true => palette.text_accent,
                                false => palette.text,
                            })
                            .child(text_measured(&name_selector, name.clone())),
                    )
                    .children(mark.map(|mark| {
                        let at = format!("build mark {name} {mark}");
                        kind_chip(mark, None, palette).debug_selector(move || at.clone())
                    }))
                    .children(delete),
            )
            .child(who_words)
            .children(runs);
        div()
            .id(SharedString::from(format!("build stage {name}")))
            .debug_selector({
                let name = name.clone();
                move || format!("build stage row {name}")
            })
            .group(hover)
            .flex()
            .items_start()
            .gap(px(BUILD_WORDS_GAP))
            .min_w_0()
            .when(!inserting, |el| {
                el.on_click(
                    cx.listener(move |this, _, _, cx| this.build_pick_stage(pick.clone(), cx)),
                )
            })
            .child(disc)
            .child(words)
            .into_any_element()
    }
}

/// What the panel says of a person's stage's members, and of one that names
/// none.
const MEMBERS_NOTE: &str = "Who may move a bead out of this stage. To change it, ask the yardmaster, who puts the change on a card for the operator to approve.";
const MEMBERS_NONE: &str = "Anyone may move a bead on.";

/// The three runners the yard has, as the panel's Type row names them: the
/// flow map's word for who works the stage (`model::line_who`), the label and
/// the runner. There is no fourth.
const TYPES: [(&str, &str, &str); 3] = [
    ("agents", "Agents", "herdr"),
    ("script", "Command", "exec"),
    ("people", "A Person", "manual"),
];

/// One fact of the panel: its quiet label in a column of its own, and what
/// it says.
fn fact(label: &'static str, value: impl IntoElement, palette: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .debug_selector(move || format!("build caption {label}"))
                .w(rems(FACT_LABEL))
                .flex_none()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(rems(TYPE_TITLE))
                .child(value),
        )
}

/// What a fact says, found by `at`.
fn fact_words(at: impl Into<String>, words: impl Into<SharedString>) -> Div {
    let at = at.into();
    div().debug_selector(move || at.clone()).child(words.into())
}

impl Footplate {
    /// The picked stage's panel, beside the track or as a page: its name and
    /// where it stands on the line, the facts of who works it, and then each
    /// text it reads in a section of its own, folded at eight lines. An
    /// agents' stage reads its instructions and its group's prompt, a
    /// script's stage is its command, a person's its members and the
    /// instructions that hold its `## Ask`. Where this window may change who
    /// works the stage, Type and Group are how. Nothing here files a card:
    /// each edit writes to the yard, or puts what is asked of a yard at an
    /// address in its yardmaster's line.
    fn build_panel(
        &self,
        depot: &str,
        flow: &LineFlow,
        place: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let stage = &flow.stages[place];
        let who = model::line_who(stage);
        let group = stage.route.as_ref().and_then(|route| route.chain.first());
        let count = format!("Stage {} of {}", place + 1, flow.stages.len());
        let title = self.build_heading(depot, flow, stage, count, palette, cx);
        let worker = self.build_worker.as_ref().filter(|edit| {
            edit.pick.depot == depot
                && edit.pick.flow == flow.name
                && edit.pick.flow_type == flow.flow_type
                && edit.pick.stage == stage.stage
        });
        let mut facts = (self.build_facts(stage, worker, palette, cx))
            .children(self.role_facts(depot, flow, stage, palette, cx));
        // Where this window can give it one, that stands as a section instead.
        let bare = who == "agents" && group.is_some_and(|group| group.prompt.is_none());
        if bare && !self.adds_prompts() {
            facts = facts.child(fact(
                "Group prompt",
                fact_words("build read prompt none", "None"),
                palette,
            ));
        }
        if !stage.terminal && !stage.next.is_empty() {
            facts = facts.child(fact(
                match stage.next.len() {
                    1 => "Next stage",
                    _ => "Next stages",
                },
                fact_words("build next", stage.next.join(", ")),
                palette,
            ));
        }
        let section = |content: Div| {
            div()
                .border_t_1()
                .border_color(palette.line)
                .pt_5()
                .child(content)
        };
        let mut column = div()
            .w_full()
            .max_w(rems(READING_WIDTH / 16.))
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(title)
                    .child(facts)
                    .children(worker.and_then(|edit| {
                        (self.worker_actions(edit, palette, cx))
                            .or_else(|| self.runs_actions(palette, cx))
                    })),
            );
        if who == "script" {
            column = column.child(section(self.build_command(
                depot,
                group,
                select::mono(cx),
                palette,
                cx,
            )));
        } else {
            if let ("people", Some(group)) = (who, group) {
                column = column.child(section(self.build_members(group, palette)));
            }
            column = column.child(section(
                self.build_stage_read(depot, flow, stage, palette, cx),
            ));
            if let ("agents", Some(group)) = (who, group)
                && (group.prompt.is_some() || self.adds_prompts())
            {
                column = column.child(section(
                    self.build_prompt_read(depot, flow, stage, group, palette, cx),
                ));
            }
        }
        let panel = div().debug_selector(|| "build panel".to_string()).p_6();
        // A file dropped beside the texts is for the instructions. A script
        // reads none.
        let to = FileFor {
            stage: StageAt::of(depot, flow, &stage.stage),
            group: None,
        };
        panel
            .when(who != "script", |el| {
                el.on_drop(cx.listener(move |this, files: &ExternalPaths, window, cx| {
                    this.take_files(to.clone(), files.paths().to_vec(), window, cx)
                }))
            })
            .child(column)
            .into_any_element()
    }

    /// Who works the stage, as facts: its type, its group and what runs it.
    /// With `worker`, the change of it that this window may make, Type is the
    /// choice of a kind, a press on which lists that kind's groups, and Group
    /// the groups themselves; both are off while another form of the panel
    /// holds them, which the last row says then. What runs an agents' group
    /// is set in rows of its own under it (`build/runs.rs`).
    fn build_facts(
        &self,
        stage: &LineStage,
        worker: Option<&WorkerEdit>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let who = model::line_who(stage);
        let (kind, served, meta) = model::build_works(stage);
        let facts = div().flex().flex_col().gap_2();
        let Some(edit) = worker else {
            let runner = (stage.route.as_ref().and_then(|route| route.chain.first()))
                .filter(|_| !matches!(who, "end" | "nobody"))
                .map(|group| group.runner.clone());
            return match runner {
                Some(runner) => facts
                    .child(fact(
                        "Type",
                        fact_words(format!("build type {runner}"), kind),
                        palette,
                    ))
                    .child(fact(
                        "Group",
                        fact_words("build works name", served),
                        palette,
                    ))
                    .child(fact(
                        "Runner",
                        fact_words("build works meta", meta),
                        palette,
                    )),
                None => facts.child(
                    div()
                        .debug_selector(|| "build works meta".to_string())
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(meta),
                ),
            };
        };
        let typed = self.build_form_typed(cx).map(|(_, what)| what);
        let elsewhere = self.line_filing || typed.is_some();
        // The settings picked are of the group that stands.
        let typed = typed.or_else(|| self.runs_changed().then_some("settings"));
        let held = self.line_filing || typed.is_some();
        let choosing = edit.fields.kind;
        let kinds = TYPES.map(|(key, words, runner)| {
            let on = if who == key { "on" } else { "off" };
            (format!("build type {runner} {on}"), words)
        });
        let kinds: Vec<_> = (kinds.iter())
            .map(|(at, words)| (at.as_str(), *words, None))
            .collect();
        // The kind the list is of stands chosen until its group is saved, and
        // none where nobody works the stage.
        let chosen = (TYPES.iter())
            .position(|(key, _, runner)| match choosing {
                Some(kind) => kind == *runner,
                None => who == *key,
            })
            .unwrap_or(TYPES.len());
        let own = (TYPES.iter()).position(|(key, _, _)| who == *key);
        let types = ui::segmented(
            "build type",
            &kinds,
            chosen,
            cx.listener(move |this, at: &usize, window, cx| {
                if let Some((_, _, runner)) = TYPES.get(*at) {
                    this.build_pick_kind(runner, own == Some(*at), window, cx)
                }
            }),
        );
        let runs = match who {
            "agents" | "script" | "people" => "Runner",
            _ => "Now",
        };
        // What the group waits for, where another form of the panel holds it.
        let waits = typed.map(|what| {
            let words = format!("Save or cancel the {what} first.");
            div()
                .debug_selector({
                    let at = format!("build works held {words}");
                    move || at.clone()
                })
                .ml(rems(FACT_LABEL + 0.75))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        });
        // What runs it is of the group that was read, not of one chosen.
        let runs_as = match self.runs_facts(elsewhere, palette, cx) {
            Some(rows) => rows,
            None => (!self.worker_chosen())
                .then(|| fact(runs, fact_words("build works meta", meta), palette))
                .into_iter()
                .collect(),
        };
        facts
            .child(fact("Type", div().flex().child(types), palette))
            .child(fact("Group", edit.picker(held, cx), palette))
            .children(waits)
            .children((self.model.as_ref()).and_then(|m| edit.fields.new_group(m, palette, cx)))
            .children(runs_as)
    }

    /// Where the pane has no room for the track beside it, the picked stage
    /// is a page in the track's place: the way back to the line, and where
    /// the line is read from beside it, over the panel.
    fn build_page(
        &self,
        depot: &str,
        flow: &LineFlow,
        place: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // No key is named: Esc has no step for the picked stage.
        let parent = model::line_flow_heading(flow);
        let back = Button::new("build back")
            .ghost()
            .debug_selector(|| "build back".to_string())
            .h(rems(CONTROL_H / 16.))
            .px_2()
            .max_w_full()
            .min_w_0()
            .text_size(rems(TYPE_LABEL))
            .icon(IconName::ArrowLeft)
            .on_click(cx.listener(|this, _, _, cx| {
                this.build_pick = None;
                this.decision.set_offset(gpui::point(px(0.), px(0.)));
                cx.notify();
            }))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .child(parent.clone()),
            );
        let back = ui::tipped(
            back,
            "build back",
            ui::tip_words(format!("Back to {parent}")),
        );
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .min_h(rems(PAGE_HEAD))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .pl_3()
                    .pr_6()
                    .pt_2()
                    .child(back)
                    .child(
                        div()
                            .debug_selector(|| "build page source".into())
                            .flex_none()
                            .child(self.source_trigger(depot, flow, palette, cx)),
                    ),
            )
            .child(self.build_panel(depot, flow, place, palette, cx))
            .into_any_element()
    }

    /// The stage file read in place: its name, its first eight lines and
    /// the fold, with Edit… (Add Instructions… where the stage has none),
    /// which opens the sheet, on every flow whose source the window knows: a
    /// repository's too, whose file is read first. From File… beside it, or a
    /// file dropped here, opens the sheet at the review of a Markdown file's
    /// text (`build/fromfile.rs`). What a save of the file
    /// left stands under the read, with its way back. On a directory depot's
    /// flow, and one of a source it does not know, the stage file's section
    /// (`stage_file_source`) stands under it instead.
    fn build_stage_read(
        &self,
        depot: &str,
        flow: &LineFlow,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let at = StageAt::of(depot, flow, &stage.stage);
        let source = model::line_stage_source(flow);
        let edits = line_draft::texts_change(flow);
        let file = stage.stage_file.as_ref();
        let talks = |model: &Model| model.can_write(model::YARDMASTER);
        let discuss = self.model.as_ref().is_some_and(talks).then(|| {
            let pick = BuildPick {
                depot: depot.to_string(),
                flow: flow.name.clone(),
                flow_type: flow.flow_type.clone(),
                stage: stage.stage.clone(),
            };
            ui::button_bezel("build read stagefile discuss", "Discuss").on_click(
                cx.listener(move |this, _, window, cx| this.build_discuss_stage(&pick, window, cx)),
            )
        });
        let edit = edits.then(|| {
            let (opens, shown) = (at.clone(), file.cloned());
            let reading = self.repo_reading(&at);
            let words = match file {
                _ if reading => READING,
                Some(_) => "Edit…",
                None => "Add Instructions…",
            };
            ui::button_bezel("build read stagefile edit", words)
                .disabled(self.line_stale() || reading)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.edit_stage_file(opens.clone(), shown.as_ref(), false, window, cx);
                    // The sheet opens at its top, however far down the page
                    // its button was.
                    if this
                        .stage_edit
                        .as_ref()
                        .is_some_and(|edit| edit.at.stage() == Some(&opens))
                    {
                        this.decision.set_offset(gpui::point(px(0.), px(0.)));
                    }
                }))
        });
        let to = FileFor {
            stage: at.clone(),
            group: None,
        };
        let from =
            (edit.is_some()).then(|| self.file_button("build read stagefile", to.clone(), cx));
        let control = (discuss.is_some() || edit.is_some()).then(|| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .children(discuss)
                .children(from)
                .children(edit)
                .into_any_element()
        });
        let mut read = self.build_read(
            "stagefile",
            text_key(depot, flow, &stage.stage, "stagefile"),
            select::key((
                "build stagefile",
                depot,
                &flow.name,
                &flow.flow_type,
                &stage.stage,
            )),
            "Stage instructions",
            file.map(|file| model::build_path_words(&file.path, 1)),
            file.map(|file| file.text.as_str()),
            "No instructions for this stage.".to_string(),
            control,
            palette,
            cx,
        );
        let selector = format!("build stagefile {}", stage.stage);
        match edits {
            true => {
                if let Some(saved) = self.stage_file_saved(&at, stage, &selector, palette, cx) {
                    let back = match source {
                        model::StageSource::Repo(_) if !line_draft::saves_whole(flow) => {
                            self.repo_restore(&at, &selector, cx)
                        }
                        _ => self.build_restore(at, file, &selector, cx),
                    };
                    read = read.child(saved).children(back);
                }
            }
            false => {
                let section = self.stage_file_source(&at, flow, stage, &selector, palette, cx);
                read = read.children(section);
            }
        }
        self.takes_file(read, "build read stagefile", to, palette, cx)
    }

    /// The way back that the line of a save names, under that line: the
    /// review of the text the file stood as before, in the sheet.
    fn build_restore(
        &self,
        at: StageAt,
        file: Option<&LineStageFile>,
        selector: &str,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let file = file
            .filter(|file| !file.prior_text.is_empty() && file.prior_text != file.text)?
            .clone();
        let restore = ui::button_plain(format!("{selector} restore"), RESTORE)
            .ml(px(-12.))
            .disabled(self.line_stale())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.edit_stage_file(at.clone(), Some(&file), true, window, cx);
                if this
                    .stage_edit
                    .as_ref()
                    .is_some_and(|edit| edit.at.stage() == Some(&at))
                {
                    this.decision.set_offset(gpui::point(px(0.), px(0.)));
                }
            }));
        Some(div().flex().child(restore))
    }

    /// The group's prompt read in place, as the stage file is, with an Edit
    /// where the read says a card can carry it: a prompt that no card can
    /// carry has its reason where an Edit would stand. Edit opens the editor in
    /// a sheet over the pane, and From File… or a file dropped here opens it at
    /// the review of that file's text; what a save of the prompt left stands
    /// under the read. A group that names no prompt has Add Prompt… in Edit's
    /// place, over the same sheet (`build/prompt.rs`).
    #[allow(clippy::too_many_arguments)]
    fn build_prompt_read(
        &self,
        depot: &str,
        flow: &LineFlow,
        stage: &LineStage,
        group: &LineGroup,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let owner = PromptOwner::Group(group.name.clone());
        let to = FileFor {
            stage: StageAt::of(depot, flow, &stage.stage),
            group: Some(group.name.clone()),
        };
        let from = |this: &Self, edit: Button, cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(this.file_button("build read prompt", to.clone(), cx))
                .child(edit)
                .into_any_element()
        };
        let read_key = select::key((
            "build prompt",
            depot,
            &flow.name,
            &flow.flow_type,
            &stage.stage,
            &group.name,
        ));
        let key = text_key(depot, flow, &stage.stage, &format!("prompt {}", group.name));
        let Some(prompt) = &group.prompt else {
            let (of, name) = (depot.to_string(), group.name.clone());
            let add = ui::button_bezel("build read prompt add", "Add Prompt…")
                .disabled(self.line_stale())
                .on_click(
                    cx.listener(move |this, _, window, cx| this.add_prompt(&of, &name, window, cx)),
                );
            let read = self.build_read(
                "prompt",
                key,
                read_key,
                "Group prompt",
                None,
                None,
                format!("No prompt for {}.", group.name),
                Some(from(self, add, cx)),
                palette,
                cx,
            );
            return self.takes_file(read, "build read prompt", to, palette, cx);
        };
        let control = match (model::prompt_editable(prompt), prompt.why.is_empty()) {
            (true, _) => {
                let (depot, owner, prompt) = (depot.to_string(), owner.clone(), prompt.clone());
                let edit = ui::button_bezel("build read prompt edit", "Edit…")
                    .disabled(self.line_stale())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_prompt(&depot, &owner, &prompt, window, cx);
                        // The sheet opens at its top, however far down
                        // the page its button was.
                        if this.prompt_edit_at(&depot, &owner).is_some() {
                            this.decision.set_offset(gpui::point(px(0.), px(0.)));
                        }
                    }));
                Some(from(self, edit, cx))
            }
            (false, false) => Some(
                div()
                    .debug_selector(|| "build read prompt why".to_string())
                    .max_w(px(320.))
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(prompt.why.clone())
                    .into_any_element(),
            ),
            (false, true) => None,
        };
        let mut read = self.build_read(
            "prompt",
            key,
            read_key,
            "Group prompt",
            Some(model::build_path_words(&prompt.path, 2)),
            (!prompt.text.is_empty()).then_some(prompt.text.as_str()),
            prompt_empty(prompt),
            control,
            palette,
            cx,
        );
        if let Some(saved) = self.prompt_saved(depot, &owner, prompt, "build prompt", palette, cx) {
            read = read.child(saved);
        }
        self.takes_file(read, "build read prompt", to, palette, cx)
    }

    /// One text read in place: its head with its title and path and, at the
    /// head's right, `control` (an Edit, or the read's reason where a card
    /// cannot carry the text), then its first eight lines as the window's
    /// Markdown, and where more stand how many, with Show the Whole File,
    /// which opens this text whole until Build is left. `empty` says what
    /// stands where there is no text.
    #[allow(clippy::too_many_arguments)]
    fn build_read(
        &self,
        which: &'static str,
        key: String,
        select_key: u64,
        title: &str,
        path: Option<String>,
        text: Option<&str>,
        empty: String,
        control: Option<AnyElement>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let selector = format!("build read {which}");
        let mut path_words = div()
            .debug_selector({
                let at = format!("{selector} path");
                move || at.clone()
            })
            .flex_1()
            .min_w_0()
            .truncate()
            .overflow_hidden()
            .text_size(rems(TYPE_CODE))
            .text_color(palette.faint);
        if let Some(mono) = select::mono(cx) {
            path_words = path_words.font_family(mono);
        }
        let head = div()
            .flex()
            .flex_row()
            .items_center()
            // Where the buttons leave the title no room they go under it.
            .flex_wrap()
            .gap_2()
            .min_h(px(32.))
            .child(read_title(title))
            .child(path_words.children(path))
            .children(control);
        let body = match text.filter(|text| !text.trim().is_empty()) {
            Some(text) => {
                let whole = self.build_whole.contains(&key);
                let (shown, hidden) = match whole {
                    true => (text, 0),
                    false => super::context::folded(text, BUILD_FOLD_LINES).unwrap_or((text, 0)),
                };
                let mut body = div().flex().flex_col().gap_1().child(
                    div()
                        .debug_selector({
                            let at = format!("{selector} text");
                            move || at.clone()
                        })
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.text)
                        .child(select::text(
                            expanded_text_key(select_key, &selector, 0, shown),
                            shown.to_string(),
                            &self.selection,
                        )),
                );
                if hidden > 0 {
                    let words = match hidden {
                        1 => "1 more line".to_string(),
                        hidden => format!("{hidden} more lines"),
                    };
                    let (opens, id) = (key.clone(), format!("{selector} whole"));
                    let all = kit_link(id, "Show the Whole File").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.build_whole.insert(opens.clone());
                            cx.notify();
                        },
                    ));
                    body = body.child(
                        div()
                            .debug_selector({
                                let at = format!("{selector} more");
                                move || at.clone()
                            })
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(words)
                            .child("·")
                            .child(all),
                    );
                }
                body
            }
            None => div()
                .debug_selector({
                    let at = format!("{selector} empty");
                    move || at.clone()
                })
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(empty),
        };
        div()
            .debug_selector(move || selector.clone())
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(head)
            .child(body)
    }

    /// A person's stage's members, one to a line, with what the list is:
    /// who may move a bead out of the stage, which Build does not change.
    fn build_members(&self, group: &LineGroup, palette: Palette) -> Div {
        let mut members = div()
            .debug_selector(|| "build members".to_string())
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .min_h(px(32.))
                    .flex()
                    .items_center()
                    .child(read_title("Members")),
            );
        for member in &group.members {
            members = members.child(
                div()
                    .debug_selector({
                        let at = format!("build member {member}");
                        move || at.clone()
                    })
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .text_size(rems(TYPE_BODY))
                    .child(member.clone()),
            );
        }
        if group.members.is_empty() {
            members = members.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(MEMBERS_NONE),
            );
        }
        members.child(
            div()
                .debug_selector(|| "build members note".to_string())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(MEMBERS_NOTE),
        )
    }

    /// The sheet the editor of a stage's file, or of the flow's own, stands in
    /// over this flow: 756 wide at the most and 584 high, in from the pane's
    /// sides and under the line's name, or the whole pane at the floor.
    /// Its head names the file and the stage or the flow, under it stand where the text
    /// comes from, and the editor of `src/window/stagefile.rs` is drawn
    /// whole under that over a field that takes what the sheet leaves. Its
    /// Cancel, Review…, review and Save are that editor's.
    fn build_sheet(
        &self,
        edit: &StageEdit,
        flow: &LineFlow,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(at) = edit.at.file() else {
            return div().into_any_element();
        };
        // Over another flow, its own being gone, the sheet says which flow of
        // which depot the file is of, and nothing of the one that is drawn.
        let gone = LineFlow {
            name: at.flow.clone(),
            flow_type: at.flow_type.clone(),
            source: "store".to_string(),
            ..LineFlow::default()
        };
        let own =
            flow.name == at.flow && flow.flow_type == at.flow_type && !self.depot_gone(&at.depot);
        let (flow, of) = match own {
            true => (flow, model::line_flow_heading(flow)),
            false => (
                &gone,
                format!("{} in {}", model::line_flow_heading(&gone), at.depot),
            ),
        };
        let stage = flow.stages.iter().find(|stage| stage.stage == at.stage);
        let mono = select::mono(cx);
        let (head, selector) = match &edit.at {
            EditAt::FlowFile { .. } => {
                let of = format!("in {}", at.depot);
                let head = sheet_head("Flow File", &at.flow, of, mono.clone(), palette);
                (head, "build flowfile".to_string())
            }
            _ => {
                let head = sheet_head("Stage File", &at.stage, of, mono.clone(), palette);
                let asks = own
                    && stage.is_some()
                    && (self.model.as_ref()).is_some_and(|m| m.can_write(model::YARDMASTER));
                let ask = asks.then(|| {
                    ui::button_bezel("build sheet ask", ASK_YARDMASTER)
                        .disabled(edit.sending || self.line_stale())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.ask_stage_draft(window, cx)),
                        )
                });
                let head = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(head.flex_1().min_w_0())
                    .children(ask);
                (head, format!("build stagefile {}", at.stage))
            }
        };
        // A repository's file is named as it stands there.
        let path = match &edit.repo {
            Some(repo) => Some(repo.path.clone()),
            None => (stage.and_then(|stage| stage.stage_file.as_ref()))
                .map(|file| model::build_path_words(&file.path, 4)),
        };
        let from = sheet_from(path, Some(self.editor_source(flow)), mono.clone(), palette);
        let editor = self.file_sheet(&edit.at, &selector, palette, cx);
        let mut parts = vec![head.into_any_element(), from.into_any_element()];
        parts.extend(editor.map(IntoElement::into_any_element));
        self.build_layer("build sheet", parts, floor, pane, palette, cx)
    }

    /// A layer over Build's pane under the line's name, named `name` in the
    /// selectors a test finds it by: a card of `parts`, 756 wide at the most,
    /// in from the pane's sides, with the pane under it taking no press; at
    /// the floor it covers the pane. It is 584 high at the most, and its field
    /// takes what its words and buttons leave.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_layer(
        &self,
        name: &'static str,
        parts: Vec<AnyElement>,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &App,
    ) -> AnyElement {
        let card = div()
            .id(name)
            .debug_selector(move || name.to_string())
            // It is its usual height in a pane with the room, and never less
            // than its parts at their least: what a save reaches, weighs and
            // was refused for is not cut to that height.
            .when(floor, |el| el.flex_1())
            .when(!floor, |el| {
                el.flex_grow(0.)
                    .flex_shrink(1.)
                    .flex_basis(px(BUILD_SHEET_HIGH))
            })
            .flex()
            .flex_col()
            // Closer at the floor, where the pane is no higher than the
            // sheet's head and buttons and what stands between them.
            .when(floor, |el| el.gap_2().p_3())
            .when(!floor, |el| el.gap_3().p_4())
            .bg(palette.raised)
            .children(parts);
        let overlay = div()
            .id(SharedString::from(format!("{name} overlay")))
            .debug_selector(move || format!("{name} overlay"))
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .block_mouse_except_scroll()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .flex()
            .flex_col();
        // At the floor it is the pane's own page and no float: nothing is
        // seen behind it, and it has no edge to lift.
        match floor {
            true => overlay.child(card.w_full()).into_any_element(),
            false => {
                let margin = build_margin(pane);
                let card =
                    ui::floating(card, ui::Level::Sheet, palette).w(px(build_sheet_wide(pane)));
                let layer = overlay
                    .px(px(margin))
                    .pt_4()
                    .pb(px(8.))
                    .items_center()
                    .child(motion::enter(
                        card,
                        name,
                        motion::Kind::Drop,
                        motion::Side::Below,
                        cx,
                    ));
                layer.into_any_element()
            }
        }
    }

    /// The sheet a group's prompt is edited in, over the flow whose stage
    /// the group serves: 756 wide at the most and 584 high, as the stage
    /// file's is. A crew member's is edited here only once they are gone. Its
    /// head names the prompt and whose it is, `of` where, under it stand
    /// the prompt's file and what it is, and the editor of
    /// `src/window/stagefile.rs` is drawn whole under that over a field that
    /// takes what the sheet leaves. Its Cancel, Review…, review and Save
    /// are that editor's.
    #[allow(clippy::too_many_arguments)]
    fn build_prompt_sheet(
        &self,
        depot: &str,
        owner: &PromptOwner,
        of: String,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mono = select::mono(cx);
        let head = sheet_head("Prompt", owner.name(), of, mono.clone(), palette);
        let path = self
            .model
            .as_ref()
            .and_then(|m| m.line_read_for(depot))
            .and_then(|line| model::line_prompt_of(line, owner))
            .map(|prompt| model::build_path_words(&prompt.path, 4));
        let from = sheet_from(
            path,
            Some("read when each of its sessions starts".to_string()),
            mono,
            palette,
        );
        let editor = self.prompt_sheet(depot, owner, "build prompt", palette, cx);
        let mut parts = vec![head.into_any_element(), from.into_any_element()];
        parts.extend(editor.map(IntoElement::into_any_element));
        self.build_layer("build sheet", parts, floor, pane, palette, cx)
    }

    /// A "+" of the track, `at` counting from the first, with its centre at
    /// `x` and `y` of the gap it stands in: 22 across and round, with a halo of the
    /// pane's ground that cuts the line under it. Under the pointer it fills
    /// at once with the button's fill, and nothing moves. A press asks for
    /// the name of a stage to stand after `after` in `flow`.
    fn build_plus_control(
        &self,
        at: usize,
        (x, y): (f32, f32),
        flow: (&str, &str, &str),
        after: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = SharedString::from(format!("build plus {at}"));
        // Held in its fill while its question stands under the track, as a
        // shot holds one for the pointer it has none of.
        let asking = self.build_plus.as_ref().is_some_and(|open| {
            open.depot == flow.0
                && open.flow == flow.1
                && open.flow_type == flow.2
                && open.after == after
        });
        let hot = asking || self.build_hot == Some(at);
        let (rest, lit) = (palette.faint, palette.on_button);
        let (depot, name_of, flow_type) =
            (flow.0.to_string(), flow.1.to_string(), flow.2.to_string());
        let glyph_at = (BUILD_PLUS - 2. - 14.) / 2.;
        let tip = ui::tip_words("Add Stage").help(format!("After {after}."));
        ui::tipped_row(div().id(name.clone()), &name, tip)
            .aria_label("Add Stage")
            .debug_selector({
                let name = name.to_string();
                move || name.clone()
            })
            .group(name.clone())
            .absolute()
            .left(px(x - BUILD_PLUS / 2.))
            .top(px(y - BUILD_PLUS / 2.))
            .size(px(BUILD_PLUS))
            .rounded_full()
            .border_1()
            .border_color(palette.strong)
            .bg(palette.ground)
            .shadow(vec![gpui::BoxShadow {
                color: palette.ground.into(),
                offset: gpui::point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(BUILD_PLUS_HALO),
                inset: false,
            }])
            .when(hot, |el| el.bg(palette.button).border_color(palette.button))
            .hover(|style| style.bg(palette.button).border_color(palette.button))
            .active(|style| style.bg(palette.button_pressed))
            // The "+" is stroked, so its colour is a layer's: the faint one
            // stands at rest and the filled button's text colour over it
            // while the pointer is on the control.
            .child(
                div()
                    .absolute()
                    .top(px(glyph_at))
                    .left(px(glyph_at))
                    .when(hot, |el| el.opacity(0.))
                    .group_hover(name.clone(), |style| style.opacity(0.))
                    .child(plus_glyph(14., rest)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(glyph_at))
                    .left(px(glyph_at))
                    .opacity(match hot {
                        true => 1.,
                        false => 0.,
                    })
                    .group_hover(name, |style| style.opacity(1.))
                    .child(plus_glyph(14., lit)),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.build_press_plus((&depot, &name_of, &flow_type), &after, window, cx)
            }))
            .into_any_element()
    }

    /// What brings the row of a form's buttons in view, with the form's edge
    /// under it, in the frame after the form opened or grew
    /// (`build_foot_to`): in a low window they would stand below its foot,
    /// and nothing would say what the form still asks for.
    fn build_foot_in_view(&self) -> Option<impl IntoElement + use<>> {
        self.build_foot_to.then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom(px(-FORM_EDGE))
                .child(super::agents::brings_in_view(&self.decision, false))
        })
    }

    /// The foot of a step of the "+": what Add does or why it is held, then
    /// Cancel and Add, dim where `add` is none.
    #[allow(clippy::too_many_arguments)]
    fn build_naming_foot(
        &self,
        says: String,
        sending: bool,
        label: &'static str,
        add: Option<impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        self.clear_of_toast(div())
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .children(self.build_foot_in_view())
            .child(
                div()
                    .debug_selector(|| "build naming says".to_string())
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(says),
            )
            .child(
                ui::button_bezel("build naming cancel", "Cancel").on_click(
                    cx.listener(|this, _, window, cx| this.build_cancel_plus(window, cx)),
                ),
            )
            .child(
                ui::button_filled(
                    "build naming add",
                    match sending {
                        true => "Adding…",
                        false => label,
                    },
                )
                .disabled(add.is_none())
                .when_some(add, |el, click| el.on_click(click)),
            )
    }

    fn build_ready_list(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let model = self.model.as_ref()?;
        if model.ready_unserved() {
            return None;
        }
        let quiet = |words: String| {
            div()
                .debug_selector(|| "build ready says".to_string())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        let mut list = div()
            .debug_selector(|| "build ready".to_string())
            .mt_1()
            .pt_3()
            .border_t_1()
            .border_color(palette.line)
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Ready stages"),
            );
        let rows = match (model.ready_stages(), model.ready_notice()) {
            (_, Some(notice)) => return Some(list.child(quiet(begun(notice)))),
            (None, None) => {
                return Some(list.child(quiet("Reading the yard's lines…".to_string())));
            }
            (Some(rows), None) => rows,
        };
        // Off with the form's other fields while it is with the yard.
        let sending = (self.build_plus.as_ref()).is_some_and(|open| open.fields.sending);
        let lines = model::ready_by_line(rows);
        if lines
            .iter()
            .all(|(_, rows)| rows.iter().all(|row| row.stage.is_empty()))
        {
            return None;
        }
        for (line, rows) in lines {
            list = list.child(
                div()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .pt_3()
                    .pb_1()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(line.to_string()),
            );
            for row in rows {
                if !row.error.is_empty() {
                    list = list.child(quiet(format!("Not read: {}", row.error)));
                    continue;
                }
                let at = format!("build ready {} {} {}", row.line, row.flow, row.stage);
                let first = model::ready_first_line(row);
                let picked = row.clone();
                list = list.child(
                    ListItem::new(SharedString::from(at.clone()))
                        .debug_selector(move || at.clone())
                        .accessibility_label(ready_accessibility_label(row, first.as_deref()))
                        .disabled(sending)
                        // Set back by its own padding, so that its words
                        // stand under the line's.
                        .mx(px(-8.))
                        .px_2()
                        .py_1()
                        .rounded(px(RADIUS_CONTROL))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .overflow_hidden()
                                .text_size(rems(TYPE_BODY))
                                .child(row.stage.clone()),
                        )
                        .children(first.map(|first| {
                            div()
                                .min_w_0()
                                .truncate()
                                .overflow_hidden()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(first)
                        }))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.build_pick_ready(picked.clone(), window, cx)
                        })),
                );
            }
        }
        Some(list)
    }
}

/// A ready row's visible words, with its line and flow so equal stage
/// names from different lines remain distinguishable to assistive tech.
pub(super) fn ready_accessibility_label(row: &ReadyStage, first: Option<&str>) -> String {
    match first {
        Some(first) => format!("{}, {}, {}: {first}", row.line, row.flow, row.stage),
        None => format!("{}, {}, {}", row.line, row.flow, row.stage),
    }
}

/// Whether `line` still stands as the write that `undo` takes back left it:
/// the flow's stages as they were written, or the stage worked by the group
/// it was given where the route the line shows is one that write made or
/// changed. A read that shows another route says nothing of it.
pub(crate) fn undo_holds(undo: &model::Undo, line: &crate::api::Line) -> bool {
    match undo {
        model::Undo::Flow(edit) if line.depot == edit.depot => line.flows.iter().any(|flow| {
            flow.in_store()
                && flow.name == edit.flow
                && model::line_flow_json(&flow.stages) == edit.after
        }),
        model::Undo::Worker(edit) if line.depot == edit.depot => {
            let mut stages = (line.flows.iter())
                .flat_map(|flow| &flow.stages)
                .filter(|stage| stage.stage == edit.stage)
                .peekable();
            stages.peek().is_some()
                && stages.all(|stage| {
                    stage.route.as_ref().is_none_or(|route| {
                        !edit.routes.iter().any(|kept| kept.id == route.id)
                            || (route.chain.first()).is_some_and(|to| to.name == edit.group)
                    })
                })
        }
        model::Undo::Command(edit) if line.depot == edit.depot => {
            model::line_group_cmd(line, &edit.group).is_some_and(|now| now == edit.is)
        }
        model::Undo::Runs(edit) if line.depot == edit.depot => edit.holds(line),
        model::Undo::Prompt(added) if line.depot == added.depot => added.stands(line),
        // The depot follows the line it was given, as it was given it.
        model::Undo::Line(made) if line.depot == made.depot => (line.flows.iter()).any(|flow| {
            flow.flow_type.is_empty()
                && flow.name == made.flow
                && model::line_flow_json(&flow.stages) == made.text
        }),
        model::Undo::LineNamed(named) if line.depot == named.depot => {
            (line.flows.iter()).any(|flow| {
                flow.in_store() && flow.name == named.to && flow.flow_type == named.flow_type
            })
        }
        // Nothing of the yard's took the place of the line that went.
        model::Undo::LineGone(gone) if line.depot == gone.depot => {
            !(line.flows.iter()).any(|flow| flow.flow_type == gone.flow_type && flow.in_store())
        }
        _ => true,
    }
}

/// The flow of `edit` as the yard has it now, read right before it is
/// written: `yardr flow set` puts a whole flow over whatever stands and is
/// told of nothing it was made from. It stands as it was read, or already as
/// the write leaves it; else someone changed it since, in the moment no event
/// had told of it, and nothing is written over their change.
fn flow_now(client: &Client, edit: &model::FlowRestore) -> Result<LineFlow, String> {
    let line =
        (client.line(&edit.depot)).map_err(|err| format!("The line could not be read: {err}"))?;
    (line.flows.into_iter())
        .find(|flow| {
            let text = model::line_flow_json(&flow.stages);
            flow.in_store() && flow.name == edit.flow && (text == edit.text || text == edit.after)
        })
        .ok_or_else(|| format!("{} changed since.", edit.flow))
}

/// What `notice` offers to undo, which ⌘Z keeps once the toast has gone.
fn undo_of(notice: &model::Notice) -> Option<model::Undo> {
    match &notice.act {
        Some(model::NoticeAct::Undo(undo)) => Some(undo.clone()),
        _ => None,
    }
}

/// What kind of thing a head names, as a small chip in the code face.
pub(crate) fn kind_chip(kind: &str, mono: Option<SharedString>, palette: Palette) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .border_color(palette.line)
        .text_size(rems(TYPE_CODE))
        .text_color(palette.faint)
        .when_some(mono, |el, mono| el.font_family(mono))
        .child(kind.to_string())
}

/// The head of a sheet over Build's pane: what it is (`kicker`, none where it
/// is empty) as a small chip in the code face, its name in the title role,
/// and what it is of, quiet.
pub(crate) fn sheet_head(
    kicker: &str,
    title: &str,
    meta: String,
    mono: Option<SharedString>,
    palette: Palette,
) -> Div {
    let chip = (!kicker.is_empty()).then(|| {
        kind_chip(kicker, mono, palette).debug_selector(|| "build sheet kicker".to_string())
    });
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(32.))
        .children(chip)
        .child(
            div()
                .debug_selector(|| "build sheet title".to_string())
                .min_w_0()
                .truncate()
                .overflow_hidden()
                .text_size(rems(TYPE_TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_string()),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .overflow_hidden()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(meta),
        )
}

/// Under a sheet's head, where its text comes from: its path as a chip on
/// the code ground, and the words that say what it is.
pub(crate) fn sheet_from(
    path: Option<String>,
    source: Option<String>,
    mono: Option<SharedString>,
    palette: Palette,
) -> Div {
    let mut from = div().flex().flex_row().flex_wrap().items_center().gap_2();
    if let Some(path) = path {
        let mut chip = div()
            .debug_selector(|| "build sheet path".to_string())
            .flex_none()
            .px(px(6.))
            .rounded(px(RADIUS_CONTROL))
            .bg(palette.code)
            .text_color(palette.text)
            .text_size(rems(TYPE_CODE))
            .child(path);
        if let Some(mono) = mono {
            chip = chip.font_family(mono);
        }
        from = from.child(chip);
    }
    if let Some(words) = source {
        from = from.child(
            div()
                .debug_selector(|| "build sheet source".to_string())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words),
        );
    }
    from
}

/// The key a text of the panel stands open under: its depot, its flow, its
/// stage and which of the stage's texts it is.
fn text_key(depot: &str, flow: &LineFlow, stage: &str, which: &str) -> String {
    format!("{depot}\0{}\0{stage}\0{which}", model::line_flow_key(flow))
}

/// A text's title in the panel.
fn read_title(title: &str) -> gpui::Div {
    div()
        .flex_none()
        .text_size(rems(TYPE_TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.to_string())
}

/// What stands where a prompt has no text: why it was not read, with the
/// paths tried.
fn prompt_empty(prompt: &LinePrompt) -> String {
    match (prompt.error.is_empty(), prompt.tried.is_empty()) {
        (true, _) => "The prompt is empty.".to_string(),
        (false, true) => prompt.error.clone(),
        (false, false) => format!("{} (tried {})", prompt.error, prompt.tried.join(", ")),
    }
}

/// A line of Build's pane that says where the line is not drawn: quiet, in
/// no red, and set in the pane's body padding.
fn body_quiet(el: gpui::Div, palette: Palette) -> gpui::Div {
    el.p_4().text_color(palette.faint)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No disc of the track is blank: where no group of the yard works a
    /// stage it says why, and one that misses somebody asks for them.
    #[test]
    fn a_stage_nobody_works_says_so_in_its_disc() {
        let stage = |name: &str, terminal| LineStage {
            stage: name.into(),
            terminal,
            ..Default::default()
        };
        for (of, icon, free) in [
            (stage("backlog", false), IconName::Inbox, false),
            (stage("review", false), IconName::UserPlus, true),
            (stage("merged", true), IconName::Flag, false),
        ] {
            let told = unworked_icon(model::line_who(&of), &of.stage);
            assert_eq!((told, seat_free(&of)), (icon, free), "{}", of.stage);
        }
        assert_eq!(unworked_icon("peer", "review"), IconName::Link);
    }
}
