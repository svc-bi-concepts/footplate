//! The line editor. Each stage has a place on the vertical track.
//! A selection opens the stage beside the track or on its own page.
//! Stage files and group prompts use the same sheets as the drawer.

use gpui::{
    AnyElement, App, Context, Div, Entity, Focusable, FontWeight, SharedString, Window, div,
    prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState},
    list::ListItem,
    tag::Tag,
};

use super::line::filed_said;
use super::metrics::{
    BUILD_DISC, BUILD_FOLD_LINES, BUILD_PLUS, BUILD_PLUS_HALO, BUILD_SHEET_HIGH, BUILD_STAGE_GAP,
    BUILD_TILE_HIGH, BUILD_TILE_LEAST, BUILD_TILE_WIDE, READING_WIDTH, build_floor, build_margin,
    build_rail, build_sheet_wide,
};
use super::stagefile::{StageAt, change_box};
use super::ui::{
    Choice, Picker, SEARCH_AT, bot_glyph, input as kit_input, kit_link, person_glyph, plus_glyph,
    select as kit_select, terminal_glyph_at, text_measured, track_glyph_at,
};
use super::{Footplate, expanded_text_key};
use crate::api::{LineFlow, LineGroup, LinePrompt, LineStage, ReadyStage};
use crate::model::{
    self, BuildCard, Change, ChangeKey, ChangeNow, FlowDoor, FlowView, Model, PromptOwner,
    ReadyPick, ReadyWorks, Selected, StageNameHeld, StageType, TextHeld,
};
use crate::select;
use crate::theme::{
    Palette, TYPE_BODY, TYPE_CODE, TYPE_META, TYPE_QUESTION, TYPE_SECTION, TYPE_TITLE,
};

/// The stage Build has picked: its depot, flow (name and type) and stage.
/// A press on a stage picks it, and another press on it lets it go.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BuildPick {
    pub(crate) depot: String,
    pub(crate) flow: String,
    pub(crate) flow_type: String,
    pub(crate) stage: String,
}

/// Build's command editor: the group whose `cmd` a change is proposed to,
/// in its depot, and the field the command is typed in.
pub(crate) struct BuildCmd {
    pub(crate) depot: String,
    pub(crate) group: String,
    pub(crate) field: Entity<InputState>,
}

/// The question a "+" was pressed for: the depot and flow, the stage the
/// new one will stand after, and the field its name is typed in; then who
/// works it (`kind`, the type tiles' pick, `None` while they stand) and,
/// once a ready stage of that type is picked, what was picked of it.
pub(crate) struct BuildPlus {
    pub(crate) depot: String,
    pub(crate) flow: String,
    pub(crate) flow_type: String,
    pub(crate) after: String,
    pub(crate) field: Entity<InputState>,
    pub(crate) kind: Option<StageType>,
    pub(crate) ready: Option<BuildReady>,
}

/// A ready stage picked on a "+": the row as the yard sent it, where each
/// of its outcomes leads (a stage of the flow, or none), who works it
/// (`None` until it is chosen) and the field a new group's name is typed
/// in, which holds the line's group's name at first.
pub(crate) struct BuildReady {
    pub(crate) row: ReadyStage,
    pub(crate) outcomes: Vec<(String, Option<String>)>,
    pub(crate) works: Option<BuildWorks>,
    pub(crate) group: Entity<InputState>,
}

/// Who works a ready stage, as picked: a group the line has, by name, or
/// the line's group added new.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum BuildWorks {
    Group(String),
    New,
}

/// A glyph's size in a disc, as the kit draws it.
const GLYPH: f32 = 18.;

/// How high the proposed mark's pill is at the least, in pixels: the kit's
/// 16 of line and a pixel of padding and of border over and under it. It
/// grows with the window's text size.
const PILL_HIGH: f32 = 20.;

impl Footplate {
    /// Editing replaces the list in place. Keep drafts and proposals on
    /// exit. Only the explicit Save action opens the proposal review.
    pub(crate) fn set_flow_view(&mut self, view: FlowView, cx: &mut Context<Self>) {
        if let Some(open) = &self.context {
            // Keep the stage the operator was already inspecting.
            if view == FlowView::Build
                && self.build_cmd.is_none()
                && self.stage_edit.is_none()
                && let model::ContextSubject::Stage {
                    depot,
                    flow,
                    flow_type,
                    stage,
                } = &open.subject
                && matches!(self.model.as_ref().and_then(Model::selected),
                    Some(Selected::Flow(d,f,t)) if (d,f,t) == (depot,flow,flow_type))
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
        let selected = self.model.as_ref().and_then(Model::selected);
        let mut offset = self.decision.offset();
        if view == FlowView::Build {
            self.build_return = selected.cloned().map(|row| (row, offset.y));
            offset.y = px(0.);
        } else {
            offset.y = self
                .build_return
                .take()
                .filter(|(row, _)| Some(row) == selected)
                .map_or(px(0.), |(_, y)| y);
            self.build_cards = None;
            self.build_whole.clear();
        }
        self.source_details = None;
        self.decision.set_offset(offset);
        self.build_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.change(cx, |m| m.set_flow_view(view));
    }

    /// A press on a stage picks it, and a press on the one picked lets it
    /// go.
    fn build_pick_stage(&mut self, pick: BuildPick, cx: &mut Context<Self>) {
        self.decision.set_offset(gpui::point(px(0.), px(0.)));
        self.build_pick = match self.build_pick.as_ref() == Some(&pick) {
            true => None,
            false => Some(pick),
        };
        // The command editor is of the stage that was picked: what is typed
        // in it goes with the pick, as Cancel drops it.
        self.build_cmd = None;
        cx.notify();
    }

    /// At the start of each frame where Build stands: the depot picker's
    /// kit Select made where missing, given the depots with flows and the
    /// shown depot, and opened where the `build-depots` shot asked it open.
    pub(crate) fn sync_build_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet_open() {
            return;
        }
        let Some((depots, chosen)) = self.model.as_ref().and_then(|model| {
            model.building().then(|| {
                let depot = match model.selected() {
                    Some(Selected::Flow(depot, _, _)) => depot.clone(),
                    _ => String::new(),
                };
                (Self::build_depot_choices(model), depot)
            })
        }) else {
            return;
        };
        let items: Vec<Choice> = depots
            .into_iter()
            .map(|name| {
                let selector = format!("build depot {name}");
                Choice::new(name.clone(), name, selector)
            })
            .collect();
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

    /// Whether Build's depot picker list stands open and in view.
    pub(crate) fn build_depot_open(&self, cx: &App) -> bool {
        !self.sheet_open()
            && self.model.as_ref().is_some_and(Model::building)
            && (self.build_depot_picker.as_ref()).is_some_and(|picker| picker.is_open(cx))
    }

    /// Whether the focus is in one of Build's fields (the command's or a new
    /// stage's name): its keys are text, as the editor's are. The prompt's
    /// and the stage file's fields are the editor's (`stage_field_focused`).
    pub(crate) fn build_field_focused(&self, window: &Window, cx: &App) -> bool {
        if !self.model.as_ref().is_some_and(Model::building) {
            return false;
        }
        let focused = |field: &Entity<InputState>| field.focus_handle(cx).is_focused(window);
        self.build_cmd
            .as_ref()
            .is_some_and(|edit| focused(&edit.field))
            || self.build_plus.as_ref().is_some_and(|edit| {
                focused(&edit.field)
                    || edit
                        .ready
                        .as_ref()
                        .is_some_and(|ready| focused(&ready.group))
            })
    }

    /// The command the line was read with for `group` and the one the line
    /// holds now, where a change stands on it: what the editor holds
    /// Propose against. `None` where the line reads no such group.
    fn build_cmd_texts(&self, depot: &str, group: &str) -> Option<(String, String)> {
        let model = self.model.as_ref()?;
        let read = model::line_group_cmd(model.line_read_for(depot)?, group)?.to_string();
        let held = model
            .change_of(depot, &ChangeKey::Cmd(group.to_string()))
            .filter(|change| change.marked())
            .map_or_else(|| read.clone(), |change| change.proposed.clone());
        Some((read, held))
    }

    /// Edit on a command stage's read: opens the field over `text`, the
    /// command the line holds for `group`, with the focus in it. One stands
    /// at a time: Edit again on the open one only takes the focus back.
    pub(crate) fn build_edit_cmd(
        &mut self,
        depot: &str,
        group: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self
            .build_cmd
            .as_ref()
            .filter(|open| open.depot == depot && open.group == group)
        {
            window.focus(&open.field.focus_handle(cx), cx);
            return;
        }
        let initial = text.to_string();
        let field = cx.new(|cx| {
            let input = InputState::new(window, cx);
            match initial.is_empty() {
                true => input,
                false => input.default_value(initial),
            }
        });
        // Propose is held or not by what is typed: drawn again with it;
        // Enter proposes, where Propose is not held.
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.build_propose_cmd(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        window.focus(&field.focus_handle(cx), cx);
        self.build_cmd = Some(BuildCmd {
            depot: depot.to_string(),
            group: group.to_string(),
            field,
        });
        cx.notify();
    }

    /// Propose: puts the command typed on the line as a change, marked
    /// proposed, and shuts the editor. Held while the text is blank, is what
    /// stands, or has more than one word, and then nothing changes.
    pub(crate) fn build_propose_cmd(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.build_cmd.as_ref() else {
            return;
        };
        let typed = edit.field.read(cx).value().to_string();
        let (depot, group) = (edit.depot.clone(), edit.group.clone());
        let Some((read, held)) = self.build_cmd_texts(&depot, &group) else {
            return;
        };
        if model::build_cmd_held(&typed, &[&read, &held]).is_some() {
            return;
        }
        self.build_cmd = None;
        // The field held the focus and is not drawn any more: esc is the
        // window's.
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
        self.change(cx, |m| {
            m.propose(&depot, ChangeKey::Cmd(group), &read, &typed);
            Vec::new()
        });
    }

    /// Cancel: shuts the editor, and what was typed in it goes with it.
    fn build_cancel_cmd(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.build_cmd.take().is_some() {
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// Undo: takes back the newest change of the depot that is not mailed.
    /// The view of the cards a Save laid out is of what stood, so it goes.
    fn build_undo(&mut self, depot: &str, cx: &mut Context<Self>) {
        self.build_cards = None;
        let depot = depot.to_string();
        self.change(cx, move |m| {
            m.undo(&depot);
            Vec::new()
        });
    }

    /// Save: lays out the cards the changes of the depot that are not
    /// mailed will ask the yardmaster for, in a view over the pane, and
    /// mails nothing: the mail goes from there (`build_mail`).
    fn build_save(&mut self, depot: &str, cx: &mut Context<Self>) {
        let any = self
            .model
            .as_ref()
            .is_some_and(|m| !m.build_to_file(depot).is_empty());
        if any {
            self.source_details = None;
            self.build_destination = None;
            self.build_cards = Some(depot.to_string());
            cx.notify();
        }
    }

    /// What Build shows, as the line its mails say they were written from,
    /// and the yardmaster's column beside it too: the flow it stands on in
    /// its depot, and the stage picked on that flow, if one is.
    pub(crate) fn build_on(&self) -> String {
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

    pub(super) fn build_keys(
        &mut self,
        e: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !e.keystroke.modifiers.alt
            || self.show_keys
            || self.sheet_open()
            || self.home_open
            || self.drawer.is_some()
            || self.context.is_some()
            || self.panel.plugin.is_some()
            || self.switch_question.is_some()
            || self.image_open.is_some()
            || self.screen_open.is_some()
            || !self.model.as_ref().is_some_and(Model::building)
            || self.stage_edit.is_some()
            || self.build_cards.is_some()
            || self.stage_copy.is_some()
        {
            return;
        }
        match e.keystroke.key.as_str() {
            "y" => self.toggle_build_chat(window, cx),
            "s" => self.toggle_line_source(cx),
            _ => return,
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    pub(super) fn toggle_build_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self
            .model
            .as_ref()
            .filter(|m| m.building() && m.can_write(model::YARDMASTER))
        else {
            return;
        };
        if model.beside() {
            self.change_in_window(Some(window), cx, |m| m.set_build_chat(false));
            window.focus(&self.focus, cx);
        } else {
            // Crew has no line context of its own at the narrowest sizes.
            let context = if model.room() {
                String::new()
            } else {
                format!("{} — ", self.build_on())
            };
            self.open_line_chat(context, window, cx);
        }
    }

    /// Mail the yardmaster, from the view of the cards: mails once with
    /// every change of the depot that is not mailed yet, and asks for no
    /// more than that: each becomes its own card in Decide (or, for a
    /// repository flow, a bead in the depot), which this window approves none
    /// of. The mail goes through `file_line_mail`, with its words and its
    /// guards, and the view closes once it has gone.
    fn build_mail(&mut self, depot: &str, cx: &mut Context<Self>) {
        let changes: Vec<Change> = self
            .model
            .as_ref()
            .map_or(Vec::new(), |m| m.build_to_file(depot));
        let Some(line) = self.model.as_ref().and_then(|m| m.line_read_for(depot)) else {
            return;
        };
        if changes.is_empty() {
            return;
        }
        let targets = model::build_targets(&changes, line);
        let destination = self
            .build_destination
            .as_ref()
            .filter(|(_, bound)| bound == &targets)
            .map(|(d, _)| *d);
        if self.build_cards.as_deref() != Some(depot)
            || (!targets.is_empty() && destination.is_none())
        {
            return;
        }
        let review = model::build_review(depot, &changes, line, destination);
        let mail = review.mail;
        let words = review.receipt;
        let on = self.build_on();
        self.file_line_mail(
            depot.to_string(),
            String::new(),
            mail,
            words,
            None,
            changes,
            on,
            cx,
        );
    }

    /// Close, on the view of the cards: nothing was mailed, and the changes
    /// stand on the line as they did.
    fn build_close_cards(&mut self, cx: &mut Context<Self>) {
        self.build_cards = None;
        cx.notify();
    }

    /// A press on a "+": asks for the name of a stage to stand after `after`
    /// in `flow` (depot, name and type), in the stage panel, with the
    /// focus in its field. A press on the one that asks only takes the focus
    /// back, and one on another moves the question there.
    fn build_press_plus(
        &mut self,
        flow: (&str, &str, &str),
        after: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (depot, flow, flow_type) = flow;
        if let Some(open) = self.build_plus.as_ref().filter(|open| {
            open.depot == depot
                && open.flow == flow
                && open.flow_type == flow_type
                && open.after == after
        }) {
            window.focus(&open.field.focus_handle(cx), cx);
            return;
        }
        let field = cx.new(|cx| InputState::new(window, cx));
        // Add is dim while the name is held: drawn again with what is typed;
        // Enter adds, where Add is not held.
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.build_add_plus(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        // The type tiles stand first, with no field: the window keeps the
        // focus, so that esc shuts the question.
        window.focus(&self.focus.clone(), cx);
        self.decision.set_offset(gpui::point(px(0.), px(0.)));
        self.build_plus = Some(BuildPlus {
            depot: depot.to_string(),
            flow: flow.to_string(),
            flow_type: flow_type.to_string(),
            after: after.to_string(),
            field,
            kind: None,
            ready: None,
        });
        cx.notify();
    }

    /// A type tile, on a "+": who works the stage. "Write a new one" stands
    /// with the focus in its field, and the yard is asked for the ready
    /// stages of the type, which stand under it.
    fn build_pick_type(&mut self, kind: StageType, window: &mut Window, cx: &mut Context<Self>) {
        let Some(plus) = self.build_plus.as_mut() else {
            return;
        };
        plus.kind = Some(kind);
        plus.ready = None;
        window.focus(&plus.field.focus_handle(cx), cx);
        self.change(cx, move |m| m.ask_ready(kind));
    }

    /// Back, from a type's choices or a ready stage's questions: one step.
    fn build_plus_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(plus) = self.build_plus.as_mut() else {
            return;
        };
        match plus.ready.take() {
            Some(_) => {
                plus.field
                    .update(cx, |field, cx| field.set_value("", window, cx));
                window.focus(&plus.field.focus_handle(cx), cx);
            }
            None => {
                plus.kind = None;
                window.focus(&self.focus.clone(), cx);
            }
        }
        cx.notify();
    }

    /// A ready stage's row, on a "+": its name stands in the field, and its
    /// outcomes and who works it are asked under it. Who works it is the
    /// first group of the line of its type where there is one, else the
    /// line's group as new where that is offered, else unchosen.
    fn build_pick_ready(&mut self, row: ReadyStage, window: &mut Window, cx: &mut Context<Self>) {
        let groups = self.build_groups_of();
        let Some(plus) = self.build_plus.as_mut() else {
            return;
        };
        let works = match (groups.first(), model::ready_new_group(&row)) {
            (Some(group), _) => Some(BuildWorks::Group(group.clone())),
            (None, Some(_)) => Some(BuildWorks::New),
            (None, None) => None,
        };
        let name = row.group.as_ref().map_or(String::new(), |g| g.name.clone());
        let group = cx.new(|cx| {
            let input = InputState::new(window, cx);
            match name.is_empty() {
                true => input,
                false => input.default_value(name),
            }
        });
        cx.subscribe_in(&group, window, |_, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        plus.field
            .update(cx, |field, cx| field.set_value(&row.stage, window, cx));
        window.focus(&plus.field.focus_handle(cx), cx);
        plus.ready = Some(BuildReady {
            outcomes: row.outcomes.iter().map(|o| (o.clone(), None)).collect(),
            row,
            works,
            group,
        });
        cx.notify();
    }

    /// The groups of the line a ready stage of the type picked may be
    /// worked by: those of its runner.
    fn build_groups_of(&self) -> Vec<String> {
        let Some(plus) = self.build_plus.as_ref() else {
            return Vec::new();
        };
        let runner = plus.kind.map_or("", StageType::runner);
        self.model
            .as_ref()
            .and_then(|m| m.line_read_for(&plus.depot))
            .map_or(Vec::new(), |line| model::line_groups_of(line, runner))
    }

    /// Where the ready stage's outcome `at` leads: a stage of the flow, or
    /// none.
    fn build_lead(&mut self, at: usize, to: Option<String>, cx: &mut Context<Self>) {
        if let Some(outcome) = self
            .build_plus
            .as_mut()
            .and_then(|plus| plus.ready.as_mut())
            .and_then(|ready| ready.outcomes.get_mut(at))
        {
            outcome.1 = to;
        }
        cx.notify();
    }

    /// Who works the ready stage, as chosen.
    fn build_works(&mut self, works: BuildWorks, cx: &mut Context<Self>) {
        if let Some(ready) = self
            .build_plus
            .as_mut()
            .and_then(|plus| plus.ready.as_mut())
        {
            ready.works = Some(works);
        }
        cx.notify();
    }

    /// The ready stage as the "+" would add it, with why Add is held where
    /// it is: the name is held, who works it is unchosen, or a new group's
    /// name is held.
    fn build_ready_pick(
        &self,
        plus: &BuildPlus,
        ready: &BuildReady,
        cx: &App,
    ) -> (Option<ReadyPick>, Option<String>) {
        let Some(model) = self.model.as_ref() else {
            return (None, None);
        };
        let Some((_, typed, held)) = self.build_plus_state(plus, cx) else {
            return (None, None);
        };
        if let Some(held) = held {
            return (None, Some(stage_held_words(held, &typed)));
        }
        let works = match &ready.works {
            None => return (None, Some(WORKS_UNCHOSEN.to_string())),
            Some(BuildWorks::Group(group)) => ReadyWorks::Group(group.clone()),
            Some(BuildWorks::New) => {
                let Some(mut group) = model::ready_new_group(&ready.row) else {
                    return (None, Some(WORKS_UNCHOSEN.to_string()));
                };
                group.name = ready.group.read(cx).value().trim().to_string();
                let line = model.line_read_for(&plus.depot);
                if let Some(held) =
                    line.and_then(|line| model.build_group_held(&plus.depot, line, &group.name))
                {
                    return (None, Some(group_held_words(held, &group.name)));
                }
                ReadyWorks::New(group)
            }
        };
        (
            Some(ReadyPick {
                name: typed.trim().to_string(),
                outcomes: ready.outcomes.clone(),
                stage_file: ready.row.stage_file.clone(),
                works,
            }),
            None,
        )
    }

    /// The flow `plus` asks a name for, as the yard read it, and what the
    /// name typed is held for against the line as it shows now.
    fn build_plus_state(
        &self,
        plus: &BuildPlus,
        cx: &App,
    ) -> Option<(LineFlow, String, Option<StageNameHeld>)> {
        let model = self.model.as_ref()?;
        let read = model
            .line_read_for(&plus.depot)?
            .flows
            .iter()
            .find(|flow| flow.name == plus.flow && flow.flow_type == plus.flow_type)?;
        let typed = plus.field.read(cx).value().to_string();
        let held = model::build_stage_held(&typed, &model.build_flow(&plus.depot, read).stages);
        Some((read.clone(), typed, held))
    }

    /// Add, on the naming of a stage: puts the stage on the line where the
    /// "+" was, as a change to the flow, marked proposed, and shuts the
    /// question. Held while the name is blank, breaks the yard's rule for
    /// a stage's name or is a stage's of the flow, and then nothing changes.
    ///
    /// A ready stage's Add puts it with what came with it
    /// (`Model::build_add_ready`), held as `build_ready_pick` says.
    fn build_add_plus(&mut self, cx: &mut Context<Self>) {
        let Some(plus) = self.build_plus.as_ref() else {
            return;
        };
        if plus.kind.is_none() {
            return;
        }
        let Some((read, typed, held)) = self.build_plus_state(plus, cx) else {
            return;
        };
        let ready = match &plus.ready {
            Some(ready) => match self.build_ready_pick(plus, ready, cx) {
                (Some(pick), _) => Some(pick),
                (None, _) => return,
            },
            None if held.is_none() => None,
            None => return,
        };
        let (depot, after) = (plus.depot.clone(), plus.after.clone());
        self.build_plus = None;
        // The field held the focus and is not drawn any more: esc is the
        // window's.
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
        });
        self.change(cx, move |m| {
            match &ready {
                Some(pick) => m.build_add_ready(&depot, &read, &after, pick),
                None => m.build_add_stage(&depot, &read, &after, &typed),
            };
            Vec::new()
        });
    }

    /// Cancel, on the naming of a stage: shuts the question, and what was
    /// typed goes with it.
    fn build_cancel_plus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.build_plus.take().is_some() {
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// Read again: reads the depot's line again, which says what became of
    /// what was mailed.
    fn build_read_again(&mut self, depot: &str, cx: &mut Context<Self>) {
        let depot = depot.to_string();
        self.change(cx, move |m| m.reread_line(&depot));
    }

    /// Clear: lets go of what was mailed or moved, all of it or the change to
    /// `key`, with the words of the filing where it is all of it. A change on
    /// the line, not mailed, stays.
    fn build_forget(&mut self, depot: &str, key: Option<ChangeKey>, cx: &mut Context<Self>) {
        if key.is_none() && self.line_filed.as_ref().is_some_and(|f| f.depot == depot) {
            self.line_filed = None;
        }
        let depot = depot.to_string();
        self.change(cx, move |m| {
            m.forget(&depot, key.as_ref());
            Vec::new()
        });
    }

    /// Build's changes in its head: how many wait for Save (else how many
    /// were mailed and wait in Decide, else none), and where any wait for
    /// Save, Undo, which takes back the newest, and Save, which lays out the
    /// cards the yardmaster will be asked for before one mail files them.
    pub(crate) fn build_changes(
        &self,
        model: &Model,
        depot: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (proposed, filed) = model.changes_count(depot);
        let words = model::build_changes_words(proposed, filed);
        let (undo_at, save_at) = (depot.to_string(), depot.to_string());
        div()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "build changes".to_string())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .whitespace_nowrap()
                    .child(words),
            )
            .when(proposed > 0, |el| {
                el.child(
                    Button::new("build undo")
                        .outline()
                        .label("Undo")
                        .debug_selector(|| "build undo".to_string())
                        .on_click(cx.listener(move |this, _, _, cx| this.build_undo(&undo_at, cx))),
                )
                .child(
                    Button::new("build save")
                        .primary()
                        .label("Review changes")
                        .debug_selector(|| "build save".to_string())
                        .on_click(cx.listener(move |this, _, _, cx| this.build_save(&save_at, cx))),
                )
            })
    }

    /// What stands under the line's name while mailed changes wait for their
    /// cards: the words of the filing (`filed_said`), the yardmaster's
    /// answer where one has come, Read again and Clear.
    fn build_filed(
        &self,
        model: &Model,
        depot: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let filed: Vec<Change> = model
            .changes(depot)
            .filter(|change| change.now == ChangeNow::Filed)
            .cloned()
            .collect();
        if filed.is_empty() {
            return None;
        }
        let answer = self
            .line_filed
            .as_ref()
            .filter(|f| f.depot == depot)
            .and_then(|f| f.answer.as_deref());
        let (read_at, clear_at) = (depot.to_string(), depot.to_string());
        Some(
            filed_said(
                "build filed",
                &model::build_filed_words(depot, &filed),
                answer,
                palette,
            )
            .px_4()
            .pt_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("build filed read")
                            .outline()
                            .label("Read again")
                            .debug_selector(|| "build filed read".to_string())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.build_read_again(&read_at, cx)
                            })),
                    )
                    .child(
                        Button::new("build filed clear")
                            .outline()
                            .label("Clear")
                            .debug_selector(|| "build filed clear".to_string())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.build_forget(&clear_at, None, cx)
                            })),
                    ),
            ),
        )
    }

    /// A pick in the depot picker opens that depot's own flow in Build,
    /// where it has one: the flow with no type, else its first.
    pub(crate) fn build_pick_depot(
        &mut self,
        depot: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
        self.build_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.decision.set_offset(gpui::point(px(0.), px(0.)));
        self.source_details = None;
        self.select(to, window, cx);
    }

    /// The depots Build's depot picker offers, in its list's order: those
    /// with a flow to draw.
    pub(crate) fn build_depot_choices(model: &Model) -> Vec<String> {
        (model.depots().iter())
            .filter(|depot| !depot.flows.is_empty())
            .map(|depot| depot.name.clone())
            .collect()
    }

    /// The depot picker in Build's head, in the crumbs' place: the kit's
    /// Select over the depots that have a flow to draw.
    pub(crate) fn build_depot_picker(&self, depot: &str) -> impl IntoElement + use<> {
        div()
            .w(rems(7.5))
            .flex_none()
            .debug_selector(|| "build depot".to_string())
            .when_some(self.build_depot_picker.as_ref(), |el, picker| {
                el.child(kit_select(picker).placeholder(depot.to_string()))
            })
    }

    /// The flow's pane in Build: the line's name and its track. It says where the line is not read:
    /// on its way, refused, from a yard too old for it, or for a window that
    /// is not the operator's.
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
                .child(quiet(
                    "build operator",
                    "Only the yard operator can edit this line.".into(),
                ))
                .into_any_element();
        }
        let Some(line) = model.line_read_for(depot) else {
            let words = match model.line_notice() {
                Some(notice) => notice.to_string(),
                None => "Reading the line…".to_string(),
            };
            return body
                .overflow_y_scroll()
                .track_scroll(&self.decision)
                .child(quiet("build reading", words))
                .into_any_element();
        };
        let Some(flow) = line
            .flows
            .iter()
            .find(|flow| flow.name == name && flow.flow_type == flow_type)
        else {
            let words = format!("The line has no flow {name}.");
            return body
                .overflow_y_scroll()
                .track_scroll(&self.decision)
                .child(quiet("build gone", words))
                .into_any_element();
        };

        let floor = build_floor(pane, rem);
        // The flow as the line shows it: as the yard read it, with the
        // stages added to it that are on the line or mailed and waiting for
        // their card, each where it was put.
        let read = flow;
        let shown = model.build_flow(depot, read);
        let flow: &LineFlow = &shown;
        let added: Vec<String> = model
            .flow_change(depot, read)
            .map(|change| {
                model::build_flow_new(change)
                    .into_iter()
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        // A "+" stands where a card or a bead can be filed for the flow.
        let adds = model::line_flow_door(flow) != FlowDoor::Closed;
        let rail = build_rail(pane, rem);
        let detail = pane - rail.unwrap_or(0.);
        let source = self.flow_source_line(depot, flow, palette, cx);
        let name = build_name(flow, source, palette);
        let filed = self.build_filed(model, depot, palette, cx);
        let moved = self.build_flow_moved(model, depot, read, palette, cx);
        let naming = self.build_naming(depot, flow, palette, cx);
        let editing = self
            .stage_edit
            .as_ref()
            .and_then(|edit| edit.at.stage())
            .filter(|at| {
                at.depot == depot && at.flow == flow.name && at.flow_type == flow.flow_type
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
        // editor, a group's prompt's (of a group a stage of this flow names),
        // or the cards a Save laid out. One stands at a time, since each is
        // a layer that takes the presses.
        let prompting =
            self.stage_edit
                .as_ref()
                .and_then(|edit| match edit.at.prompt_of() {
                    Some((at, PromptOwner::Group(group))) if at == depot => Some(group.as_str()),
                    _ => None,
                })
                .filter(|group| {
                    flow.stages.iter().any(|stage| {
                        stage.route.as_ref().is_some_and(|route| {
                            route.chain.iter().any(|served| served.name == *group)
                        })
                    })
                });
        let single = rail.is_none() && (picked.is_some() || naming.is_some());
        let sheet: Option<AnyElement> = if let Some(at) = editing {
            Some(self.build_sheet(at, flow, floor, pane, palette, cx))
        } else if let Some(group) = prompting {
            Some(self.build_prompt_sheet(depot, group, flow, floor, pane, palette, cx))
        } else if self.build_cards.as_deref() == Some(depot) {
            self.build_cards_sheet(model, depot, line, floor, pane, palette, cx)
        } else {
            self.source_panel(depot, flow, palette, cx).map(|panel| {
                let name = if flow.shadows.is_some() {
                    "build comparison"
                } else {
                    "build source panel"
                };
                let panel = panel
                    .id("source content")
                    .when(self.stage_copy.is_none(), |el| {
                        el.on_mouse_down_out(cx.listener(
                            |this, _: &gpui::MouseDownEvent, _, cx| {
                                this.source_details = None;
                                cx.notify();
                            },
                        ))
                    });
                // The narrow page has its own source trigger beside Back.
                // Leave both controls visible above the floating panel.
                div()
                    .absolute()
                    .inset_0()
                    .when(single && picked.is_some(), |el| el.top(rems(2.5)))
                    .bg(gpui::Rgba {
                        a: 0.62,
                        ..palette.ground
                    })
                    .child(self.build_layer(
                        name,
                        vec![panel.into_any_element()],
                        false,
                        floor,
                        pane,
                        palette,
                    ))
                    .into_any_element()
            })
        };
        let mut content = div().relative().flex().flex_1().min_h_0().overflow_hidden();
        if !single {
            let track = self.build_vertical(depot, flow, adds, &added, palette, cx);
            content = content.child(track);
        }
        let panel = if let Some(naming) = naming {
            Some(naming.into_any_element())
        } else {
            picked.map(|place| {
                if single {
                    self.build_page(depot, flow, place, palette, cx)
                } else {
                    self.build_panel(depot, flow, place, palette, cx)
                }
            })
        };
        if let Some(panel) = panel {
            content = content.child(
                div()
                    .id("stage details")
                    .w(px(detail))
                    .flex_none()
                    .min_h_0()
                    .when(!single, |el| el.border_l_1().border_color(palette.line))
                    .when(sheet.is_none(), |el| {
                        el.overflow_y_scroll().track_scroll(&self.decision)
                    })
                    .when(sheet.is_some(), |el| el.overflow_hidden())
                    .child(panel),
            );
        }
        let body = if single
            && (floor
                || sheet.is_none()
                || self.source_details.is_some()
                || self.stage_copy.is_some())
        {
            body
        } else {
            body.child(name).children(filed).children(moved)
        };
        body.child(content.children(sheet)).into_any_element()
    }

    /// Each gap carries the insertion control and the named routes out
    /// of the stage above it. Return routes stay next to their source.
    fn build_vertical(
        &self,
        depot: &str,
        flow: &LineFlow,
        adds: bool,
        added: &[String],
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
            let last = at + 1 == flow.stages.len();
            let mut item = div().relative().flex_none().flex().flex_col();
            if !last || adds {
                item = item.child(
                    div()
                        .absolute()
                        .left(px(BUILD_DISC / 2.))
                        .top(px(BUILD_DISC / 2.))
                        .bottom(px(if last {
                            BUILD_STAGE_GAP / 2.
                        } else {
                            -BUILD_DISC / 2.
                        }))
                        .w_px()
                        .bg(palette.strong),
                );
            }
            item = item.child(self.build_stage_row(
                depot,
                flow,
                stage,
                (mono.clone(), added.contains(&stage.stage)),
                palette,
                cx,
            ));
            let branching = ways.iter().any(|way| way.from == at);
            let mut gap = div()
                .relative()
                .flex_none()
                .min_h(px(BUILD_STAGE_GAP))
                .when(branching, |el| el.pt_1().pb_3().gap_1())
                .flex()
                .flex_col()
                .justify_center()
                .pl(px(BUILD_DISC + 12.))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint);
            if adds {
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
                gap = gap.child(format!("{} → {}", exit.word, flow.stages[at + 1].stage));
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
                        .child(div().text_color(palette.curve()).child(if way.to < at {
                            "↰"
                        } else {
                            "↳"
                        }))
                        .child(div().flex_1().min_w_0().child(way.words.clone())),
                );
            }
            track = track.child(item.child(gap));
        }
        track
    }

    fn build_stage_row(
        &self,
        depot: &str,
        flow: &LineFlow,
        stage: &LineStage,
        (mono, added): (Option<SharedString>, bool),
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
        let picked = !inserting && self.build_pick.as_ref() == Some(&pick);
        // A change on the line, or mailed and waiting, marks every stage the
        // group serves, and where it is a command the words under the disc
        // are the command it proposes, in the code face as a command is. A
        // stage added to the flow is marked the same way: it is on the line
        // and not in the yard's flow yet.
        let marked = self
            .model
            .as_ref()
            .and_then(|model| model.marked_change(depot, stage));
        let (mut who, mut code) = model::build_who(stage);
        if let Some(change) = marked.filter(|change| matches!(change.key, ChangeKey::Cmd(_))) {
            who = change.proposed.clone();
            code = true;
        }
        let proposed = marked.is_some() || added;
        let name = stage.stage.clone();
        let lit = picked || proposed;
        let tint = match lit {
            true => palette.text_accent,
            false => palette.faint,
        };
        let glyph: Option<AnyElement> = match model::line_who(stage) {
            "agents" => Some(bot_glyph(GLYPH, tint).into_any_element()),
            "script" => Some(terminal_glyph_at(GLYPH, tint).into_any_element()),
            "people" => Some(person_glyph(GLYPH, tint).into_any_element()),
            _ => Some(
                div()
                    .size(px(if stage.terminal { 9. } else { 7. }))
                    .when(!stage.terminal, |el| el.rounded_full())
                    .when(stage.terminal, |el| el.rounded_sm())
                    .bg(tint)
                    .into_any_element(),
            ),
        };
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
        let disc = div()
            .id(SharedString::from(format!("build stage {name}")))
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
            // A stage that is only proposed has nothing to read yet: no
            // panel opens for it, and it takes no press.
            .when(!added && !inserting, |el| el.cursor_pointer())
            .when(!picked && !proposed, |el| {
                el.border_1()
                    .border_color(palette.strong)
                    .bg(palette.raised)
                    .hover(|style| style.bg(palette.hover))
            })
            .when(picked && !proposed, |el| {
                el.border_2()
                    .border_color(palette.accent)
                    .bg(palette.picked())
            })
            // Proposed, picked or not: the dashed ring, on the window's own
            // ground, is the one mark of what is not approved yet.
            .when(proposed, |el| {
                el.border_2()
                    .border_dashed()
                    .border_color(palette.accent)
                    .bg(palette.ground)
            })
            .children(glyph);
        let name_selector = format!("build name {name}");
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_0p5()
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
                    .when(lit, |el| el.text_color(palette.text_accent))
                    .child(text_measured(&name_selector, name.clone())),
            )
            .child(who_words)
            .when(proposed, |el| {
                el.child(div().flex().child(proposed_tag(
                    format!("build stage proposed {name}"),
                    palette,
                )))
            });
        div()
            .id(SharedString::from(format!("stage row {name}")))
            .debug_selector(move || format!("build stage row {name}"))
            .flex()
            .items_start()
            .gap(px(12.))
            .min_w_0()
            .when(!added && !inserting, |el| {
                el.cursor_pointer()
                    .hover(|style| style.text_color(palette.text_accent))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.build_pick_stage(pick.clone(), cx)),
                    )
            })
            .child(disc)
            .child(words)
            .into_any_element()
    }
}

/// What the panel says under a command: the yard holds the command and not
/// the files it names, so a script file is changed where it lives.
const COMMAND_NOTE: &str = "The yard has the command and not the file it names, so a script file is changed where it lives, in the depot's repository.";

/// What the command editor says under its field: what Propose does, and,
/// where several words are typed, why it is held, in the kit's words.
const CMD_SAYS: &str =
    "Propose keeps this command on the line, marked proposed. Nothing is filed until you Save.";
const CMD_GENERAL: &str = "No group set card carries a command of several words, so the yardmaster files a general card, which shows it whole and unchecked. Nothing is filed until you Save.";
const CMD_LINES: &str = "A command is one line, so Propose is held.";

/// What the question a "+" asks says of what Add does.
const NAMING_SAYS: &str = "Add puts the stage on the line, marked proposed, with no moves, no stage file and no group yet. Nothing is filed until you Save.";

/// What a ready stage's Add says where nothing holds it.
const READY_SAYS: &str = "Add puts the stage on the line, marked proposed, with its moves, its stage file and who works it. Nothing is filed until you Save.";

/// Why a ready stage's Add is held while who works it is unchosen.
const WORKS_UNCHOSEN: &str = "Choose who works it.";

/// What a type's choices say where the yard has no ready stage of it.
const READY_NONE: &str = "No line of the yard has a ready stage of this type.";

/// What the window says of a name held for a stage.
fn stage_held_words(held: StageNameHeld, typed: &str) -> String {
    match held {
        StageNameHeld::Malformed => model::STAGE_NAME_RULE.to_string(),
        StageNameHeld::Taken => format!("A stage of this flow is called {} already.", typed.trim()),
        StageNameHeld::Blank => "Name the stage.".to_string(),
    }
}

/// What the window says of a name held for a new group.
fn group_held_words(held: StageNameHeld, typed: &str) -> String {
    match held {
        StageNameHeld::Malformed => {
            "A group's name is letters, digits and . _ -, and starts with a letter or a digit."
                .to_string()
        }
        StageNameHeld::Taken => format!("A group is called {} already.", typed.trim()),
        StageNameHeld::Blank => "Name the new group.".to_string(),
    }
}

/// What the panel says of a person's stage's members, and of one that names
/// none.
const MEMBERS_NOTE: &str = "Who may move a bead out of this stage. A card carries no member list, so it is changed in a terminal.";
const MEMBERS_NONE: &str = "Anyone may move a bead on.";

impl Footplate {
    /// Stage details share one layout in the side panel and narrow page.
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
        let (kind, served, meta) = model::build_works(stage);
        let title = div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .debug_selector(|| "build panel name".to_string())
                    .min_w_0()
                    .text_size(rems(TYPE_QUESTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(stage.stage.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(format!("Stage {} of {}", place + 1, flow.stages.len())),
            );
        // Existing stage types are read-only. The type picker belongs to
        // insertion, where choosing a type actually changes the new stage.
        let fact = |id: String, label: &'static str, value: String| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(rems(7.))
                        .flex_none()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(label),
                )
                .child(
                    div()
                        .debug_selector(move || id.clone())
                        .flex_1()
                        .min_w_0()
                        .text_size(rems(TYPE_TITLE))
                        .child(value),
                )
        };
        let mut facts = div().flex().flex_col().gap_2();
        if let Some(group) = group.filter(|_| !matches!(who, "end" | "nobody")) {
            facts = facts
                .child(fact(
                    format!("build type {}", group.runner),
                    "Type",
                    kind.into(),
                ))
                .child(fact("build works name".into(), "Group", served))
                .child(fact("build works meta".into(), "Runner", meta));
            if who == "agents" && group.prompt.is_none() {
                facts = facts.child(fact(
                    "build read prompt none".into(),
                    "Group prompt",
                    "None".into(),
                ));
            }
        } else {
            facts = facts.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(meta),
            );
        }
        if !stage.terminal && !stage.next.is_empty() {
            facts = facts.child(fact(
                "build next".into(),
                if stage.next.len() == 1 {
                    "Next stage"
                } else {
                    "Next stages"
                },
                stage.next.join(", "),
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
            .max_w(px(READING_WIDTH))
            .flex()
            .flex_col()
            .gap_6()
            .child(div().flex().flex_col().gap_4().child(title).child(facts));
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
                && let Some(prompt) = &group.prompt
            {
                column = column.child(section(
                    self.build_prompt_read(depot, flow, stage, group, prompt, palette, cx),
                ));
            }
        }
        div()
            .debug_selector(|| "build panel".to_string())
            .p_6()
            .child(column)
            .into_any_element()
    }

    /// At the floor a picked stage's panel is a page under the head, in
    /// the place of the track, with a way back to the line.
    fn build_page(
        &self,
        depot: &str,
        flow: &LineFlow,
        place: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let back = Button::new("build back")
            .ghost()
            .debug_selector(|| "build back".to_string())
            .max_w_full()
            .min_w_0()
            .justify_start()
            .text_size(rems(TYPE_BODY))
            .text_color(palette.faint)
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
                    .child(format!("← {}", model::line_flow_heading(flow))),
            );
        div()
            .flex()
            .flex_col()
            .child(
                div()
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
                            .child(self.source_trigger(depot, flow, palette, cx)),
                    ),
            )
            .child(self.build_panel(depot, flow, place, palette, cx))
            .into_any_element()
    }

    /// The stage file read in place: its name, its first eight lines and
    /// the fold, with an Edit (an Add stage file where the stage has none),
    /// which opens the sheet, on every flow whose source the window knows: a
    /// repository's too, with the destination chosen in review. On a flow of a source it does not know the stage file's
    /// section (`stage_file_source`) stands under it instead.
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
        let file = stage.stage_file.as_ref();
        let control = source.editable().then(|| {
            let (opens, shown) = (at.clone(), file.cloned());
            let words = match file {
                Some(_) => "Edit",
                None => "Add instructions",
            };
            Button::new("build read stagefile edit")
                .outline()
                .small()
                .label(words.to_string())
                .debug_selector(|| "build read stagefile edit".to_string())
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
            self.stage_saved
                .as_ref()
                .filter(|saved| saved.at.stage() == Some(&at) && saved.bead.is_some())
                .map(|saved| {
                    div()
                        .debug_selector(|| "build stage proposal".into())
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(saved.words.clone())
                }),
            palette,
            cx,
        );
        if !source.editable()
            && let Some(section) = self.stage_file_source(
                &at,
                flow,
                stage,
                &format!("build stagefile {}", stage.stage),
                true,
                palette,
                cx,
            )
        {
            read = read.child(section);
        }
        read
    }

    /// The group's prompt read in place, as the stage file is, with an Edit
    /// where the read says a card can carry it: a prompt that no card can
    /// carry has its reason where an Edit would stand, and a group with no
    /// prompt says why. Edit opens the editor in a sheet over the pane; what
    /// a save of the prompt left stands under the read.
    #[allow(clippy::too_many_arguments)]
    fn build_prompt_read(
        &self,
        depot: &str,
        flow: &LineFlow,
        stage: &LineStage,
        group: &LineGroup,
        prompt: &LinePrompt,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let owner = PromptOwner::Group(group.name.clone());
        let control = match (model::prompt_editable(prompt), prompt.why.is_empty()) {
            (true, _) => {
                let (depot, owner, prompt) = (depot.to_string(), owner.clone(), prompt.clone());
                Some(
                    Button::new("build read prompt edit")
                        .outline()
                        .small()
                        .label("Edit")
                        .debug_selector(|| "build read prompt edit".to_string())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.edit_prompt(&depot, &owner, &prompt, window, cx);
                            // The sheet opens at its top, however far down
                            // the page its button was.
                            if this.prompt_edit_at(&depot, &owner).is_some() {
                                this.decision.set_offset(gpui::point(px(0.), px(0.)));
                            }
                        }))
                        .into_any_element(),
                )
            }
            (false, false) => Some(
                div()
                    .debug_selector(|| "build read prompt why".to_string())
                    .max_w(px(320.))
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(prompt.why.clone())
                    .into_any_element(),
            ),
            (false, true) => None,
        };
        let mut read = self.build_read(
            "prompt",
            text_key(depot, flow, &stage.stage, &format!("prompt {}", group.name)),
            select::key((
                "build prompt",
                depot,
                &flow.name,
                &flow.flow_type,
                &stage.stage,
                &group.name,
            )),
            "Group prompt",
            Some(model::build_path_words(&prompt.path, 2)),
            (!prompt.text.is_empty()).then_some(prompt.text.as_str()),
            prompt_empty(prompt),
            control,
            None,
            palette,
            cx,
        );
        if let Some(saved) =
            self.prompt_saved(depot, &owner, prompt, "build prompt", true, palette, cx)
        {
            read = read.child(saved);
        }
        read
    }

    /// One text read in place: its head with its title and path and, at the
    /// head's right, `control` (an Edit, or the read's reason where a card
    /// cannot carry the text), then its first eight lines as the window's
    /// Markdown, and where more stand "N more lines · Show the whole file",
    /// which opens this text whole until Build is left. `empty` says what
    /// stands where there is no text. A depot-wide copy notice belongs
    /// immediately below the action, before even a long file preview.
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
        notice: Option<Div>,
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
                    let opens = key.clone();
                    body = body.child(
                        div()
                            .debug_selector({
                                let at = format!("{selector} more");
                                move || at.clone()
                            })
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_baseline()
                            .gap_1()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(words)
                            .child("·")
                            .child(
                                kit_link(format!("{selector} whole"), "Show the whole file")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.build_whole.insert(opens.clone());
                                        cx.notify();
                                    })),
                            ),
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
            .gap_2()
            .child(head)
            .children(notice)
            .child(body)
    }

    /// A script's command, whole and in the code face, with an Edit that
    /// opens its editor in the panel, and a quiet line that a script file
    /// it names is changed where it lives. A change on the line, or mailed
    /// and waiting, is what stands here instead of the yard's command, in a
    /// dashed frame with "proposed" after the title; one that moved says so
    /// under it, with Clear. Nothing of the file stands here: the yard has
    /// the command and not the file.
    fn build_command(
        &self,
        depot: &str,
        group: Option<&LineGroup>,
        mono: Option<SharedString>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let read = group.map(|group| group.cmd.as_str()).unwrap_or("");
        let change = group.and_then(|group| {
            self.model
                .as_ref()?
                .change_of(depot, &ChangeKey::Cmd(group.name.clone()))
        });
        let marked = change.filter(|change| change.marked());
        let shown = marked.map_or(read, |change| change.proposed.as_str());
        let editing = group.and_then(|group| {
            self.build_cmd
                .as_ref()
                .filter(|edit| edit.depot == depot && edit.group == group.name)
        });
        let title = div()
            .min_h(px(32.))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(read_title("Command"));
        let mut parts = div().flex().flex_col().gap(px(6.));
        match (editing, group) {
            (Some(edit), _) => {
                // The window's field, in the code face, over the command the
                // line holds; what Propose does is said under it, and why it
                // is held where several words are typed.
                let typed = edit.field.read(cx).value().to_string();
                let held = model::build_cmd_held(&typed, &[read, shown]);
                let (says, at) = match (held, model::build_cmd_general(&typed)) {
                    (Some(TextHeld::Lines), _) => (CMD_LINES, "build cmd editor lines"),
                    (_, true) => (CMD_GENERAL, "build cmd editor general"),
                    _ => (CMD_SAYS, "build cmd editor words"),
                };
                let mut input = div()
                    .debug_selector(|| "build cmd editor".to_string())
                    .text_size(rems(TYPE_CODE))
                    .child(kit_input(&edit.field));
                if let Some(mono) = mono {
                    input = input.font_family(mono);
                }
                let propose = held
                    .is_none()
                    .then(|| cx.listener(|this, _, _, cx| this.build_propose_cmd(cx)));
                parts = parts.child(title).child(input).child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .debug_selector(move || at.to_string())
                                .flex_1()
                                .min_w_0()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(says),
                        )
                        .child(
                            Button::new("build cmd editor cancel")
                                .outline()
                                .label("Cancel")
                                .debug_selector(|| "build cmd editor cancel".to_string())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.build_cancel_cmd(window, cx)
                                })),
                        )
                        .child(
                            Button::new("build cmd editor propose")
                                .primary()
                                .label("Propose")
                                .debug_selector(|| "build cmd editor propose".to_string())
                                .disabled(propose.is_none())
                                .when_some(propose, |el, click| el.on_click(click)),
                        ),
                );
            }
            (None, group) => {
                // Named by the command it holds, so that what stands is what
                // the line holds, whole.
                let mut code = div()
                    .debug_selector({
                        let at = format!("build cmd {shown}");
                        move || at.clone()
                    })
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(palette.line)
                    .bg(palette.side)
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.text);
                if let Some(mono) = mono {
                    code = code.font_family(mono);
                }
                let code = match shown.is_empty() {
                    true => code.text_color(palette.faint).child("No command is set."),
                    false => code.child(shown.to_string()),
                };
                let edit = group.map(|group| {
                    let (depot, name, text) =
                        (depot.to_string(), group.name.clone(), shown.to_string());
                    Button::new("build cmd edit")
                        .outline()
                        .label("Edit")
                        .debug_selector(|| "build cmd edit".to_string())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.build_edit_cmd(&depot, &name, &text, window, cx)
                        }))
                });
                // The frame is there at rest too, with no colour, so that
                // the mark moves nothing: the padding is the margin taken
                // back, as the kit has it.
                let edge: gpui::Hsla = match marked {
                    Some(_) => palette.accent.into(),
                    None => gpui::transparent_black(),
                };
                parts =
                    parts.child(
                        div()
                            .debug_selector(|| "build cmd read".to_string())
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .p(px(8.))
                            .m(px(-8.))
                            .rounded_md()
                            .border_1()
                            .border_color(edge)
                            .when(marked.is_some(), |el| el.border_dashed())
                            .child(
                                title
                                    .children(marked.map(|_| {
                                        proposed_tag("build cmd proposed".into(), palette)
                                    }))
                                    .child(div().flex_1())
                                    .children(edit),
                            )
                            .child(code),
                    );
                if let (Some(change), Some(words)) =
                    (change, change.and_then(model::build_moved_words))
                {
                    let key = change.key.clone();
                    parts = parts
                        .child(
                            div()
                                .debug_selector(|| "build cmd moved".to_string())
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(words),
                        )
                        .child(div().flex().flex_row().child({
                            let depot = depot.to_string();
                            kit_link("build cmd moved clear".to_string(), "Clear").on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.build_forget(&depot, Some(key.clone()), cx)
                                }),
                            )
                        }));
                }
            }
        }
        div().flex().flex_col().gap(px(10.)).child(parts).child(
            div()
                .debug_selector(|| "build cmd note".to_string())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(COMMAND_NOTE),
        )
    }

    /// A person's stage's members, one to a line, with what the list is:
    /// who may move a bead out of the stage, which no card carries.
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
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(MEMBERS_NOTE),
        )
    }

    /// The sheet the stage file's editor stands in, over the stage `at` of
    /// this flow: 756 wide at the most and 584 high, in from the pane's
    /// sides and under the line's name, or the whole pane at the floor.
    /// Its head names the file and the stage, under it stand where the text
    /// comes from, and the editor of `src/window/stagefile.rs` is drawn
    /// whole under that over a field that takes what the sheet leaves. Its
    /// Cancel, Save…, review and Confirm save are that editor's.
    fn build_sheet(
        &self,
        at: &StageAt,
        flow: &LineFlow,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let stage = flow.stages.iter().find(|stage| stage.stage == at.stage);
        let mono = select::mono(cx);
        let head = sheet_head(
            "stage file",
            &at.stage,
            model::line_flow_heading(flow),
            mono.clone(),
            palette,
        );
        let path = stage
            .and_then(|stage| stage.stage_file.as_ref())
            .map(|file| model::build_path_words(&file.path, 4));
        let from = sheet_from(
            path,
            Some(self.editor_source(&at.depot, flow).words),
            mono,
            palette,
        );
        let editor =
            self.stage_file_sheet(at, &format!("build stagefile {}", at.stage), palette, cx);
        let mut parts = vec![head.into_any_element(), from.into_any_element()];
        parts.extend(editor.map(IntoElement::into_any_element));
        let editing = self
            .stage_edit
            .as_ref()
            .is_some_and(|e| e.step == super::stagefile::StageStep::Edit);
        self.build_layer("build sheet", parts, editing, floor, pane, palette)
    }

    /// A layer over Build's pane under the line's name, named `name` in the
    /// selectors a test finds it by: a card of `parts`, 756 wide at the most,
    /// in from the pane's sides, with the pane under it taking no press; at
    /// the floor it covers the pane. An editor's sheet `fills` it, 584 high at
    /// the most, and its field takes what its words and buttons leave; the
    /// view of the cards a Save lays out is as high as its cards are, up to
    /// the pane's own height as the kit's card is, and scrolls them between
    /// its words and its buttons.
    fn build_layer(
        &self,
        name: &'static str,
        parts: Vec<AnyElement>,
        fills: bool,
        floor: bool,
        pane: f32,
        palette: Palette,
    ) -> AnyElement {
        let card = div()
            .id(name)
            .debug_selector(move || name.to_string())
            .when(fills || floor, |el| el.flex_1())
            .when(!fills && !floor, |el| el.flex_none())
            // The cards' view is no higher than its pane, however many cards
            // there are: they scroll inside it. An editor's sheet is as high
            // as its field, words and buttons need, and its layer scrolls.
            .when(!fills, |el| el.min_h_0())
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
            .when(
                !matches!(name, "build source panel" | "build comparison"),
                |el| el.track_scroll(&self.decision),
            )
            .flex()
            .flex_col();
        match floor {
            true => overlay.child(card.w_full()).into_any_element(),
            false => {
                let source = name == "build source panel";
                let margin = if source { 24. } else { build_margin(pane) };
                let width = if source {
                    (pane - 2. * margin).min(440.)
                } else {
                    build_sheet_wide(pane)
                };
                overlay
                    .px(px(margin))
                    .pt_4()
                    .pb(px(8.))
                    .when(!source, |el| el.items_center())
                    .child(
                        card.w(px(width))
                            .when(fills, |el| el.max_h(px(BUILD_SHEET_HIGH)))
                            .when(!fills && name != "build sheet" && !source, |el| {
                                el.max_h_full()
                            })
                            .rounded_lg()
                            .border_1()
                            .border_color(palette.line)
                            .shadow(vec![gpui::BoxShadow {
                                color: palette.shadow.into(),
                                offset: gpui::point(px(0.), px(6.)),
                                blur_radius: px(20.),
                                spread_radius: px(0.),
                                inset: false,
                            }]),
                    )
                    .into_any_element()
            }
        }
    }

    /// The sheet a group's prompt is edited in, over the flow whose stage
    /// the group serves: 756 wide at the most and 584 high, as the stage
    /// file's is. Its head names the prompt and its group, under it stand
    /// the prompt's file and what it is, and the editor of
    /// `src/window/stagefile.rs` is drawn whole under that over a field that
    /// takes what the sheet leaves. Its Cancel, Save…, review and Confirm
    /// save are that editor's.
    #[allow(clippy::too_many_arguments)]
    fn build_prompt_sheet(
        &self,
        depot: &str,
        group: &str,
        flow: &LineFlow,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let owner = PromptOwner::Group(group.to_string());
        let mono = select::mono(cx);
        let head = sheet_head(
            "prompt",
            group,
            model::line_flow_heading(flow),
            mono.clone(),
            palette,
        );
        let path = self
            .model
            .as_ref()
            .and_then(|m| m.line_read_for(depot))
            .and_then(|line| model::line_prompt_of(line, &owner))
            .map(|prompt| model::build_path_words(&prompt.path, 4));
        let from = sheet_from(
            path,
            Some(format!(
                "the prompt of the group {group} · read when each of its sessions starts"
            )),
            mono,
            palette,
        );
        let editor = self.prompt_sheet(depot, &owner, "build prompt", palette, cx);
        let mut parts = vec![head.into_any_element(), from.into_any_element()];
        parts.extend(editor.map(IntoElement::into_any_element));
        self.build_layer("build sheet", parts, true, floor, pane, palette)
    }

    /// The view of the cards a Save lays out, in the sheet's place: one card
    /// for each change that will be mailed, as the card the yardmaster is
    /// asked to file will read it (`model::build_card`), then Close and
    /// Mail the yardmaster. Nothing is filed until the mail goes, so the
    /// words under the head say these are what is asked for, and that this
    /// window approves nothing. `None` where no change is left to mail.
    #[allow(clippy::too_many_arguments)]
    fn build_cards_sheet(
        &self,
        model: &Model,
        depot: &str,
        line: &crate::api::Line,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let changes = model.build_to_file(depot);
        if changes.is_empty() {
            return None;
        }
        let targets = model::build_targets(&changes, line);
        let destination = self
            .build_destination
            .as_ref()
            .filter(|(_, bound)| bound == &targets)
            .map(|(d, _)| *d);
        let review = model::build_review(depot, &changes, line, destination);
        let cards = review.cards;
        let ready = targets.is_empty() || destination.is_some();
        let mono = select::mono(cx);
        let head = sheet_head(
            "save",
            "Review changes",
            model::count_phrase(changes.len(), "change", "changes"),
            mono.clone(),
            palette,
        );
        // The cards scroll between the words over them and the buttons under
        // them, which stand at the sheet's foot however many cards there are.
        let mut list = div()
            .id("build cards list")
            .debug_selector(|| "build cards list".to_string())
            .flex_auto()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3();
        if !targets.is_empty() {
            list = list.child(Self::destination_choices(
                "build cards",
                destination,
                self.line_filing,
                cx,
                move |this, d, _, cx| {
                    if !this.line_filing {
                        this.build_destination = Some((d, targets.clone()));
                        cx.notify();
                    }
                },
            ));
        }
        list = list.child(
            div()
                .debug_selector(|| "build cards words".into())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(review.scope),
        );
        for (n, card) in cards.iter().enumerate() {
            list = list.child(self.build_card(n, card, mono.clone(), palette));
        }
        let (depot_at, mailing) = (depot.to_string(), self.line_filing);
        let mail = (!mailing && ready)
            .then(|| cx.listener(move |this, _, _, cx| this.build_mail(&depot_at, cx)));
        let foot = div()
            .flex_none()
            .flex()
            .flex_row()
            .justify_end()
            .gap_2()
            .child(
                Button::new("build cards close")
                    .outline()
                    .label("Close")
                    .debug_selector(|| "build cards close".to_string())
                    .on_click(cx.listener(|this, _, _, cx| this.build_close_cards(cx))),
            )
            .child(
                Button::new("build cards mail")
                    .primary()
                    .label(match mailing {
                        true => "Mailing…".to_string(),
                        false => "Mail the yardmaster".to_string(),
                    })
                    .debug_selector(|| "build cards mail".to_string())
                    .disabled(mail.is_none())
                    .when_some(mail, |el, click| el.on_click(click)),
            );
        let parts = vec![
            head.into_any_element(),
            list.into_any_element(),
            foot.into_any_element(),
        ];
        Some(self.build_layer("build cards", parts, false, floor, pane, palette))
    }

    /// One card of the view: its weight line in the accent's text, its
    /// question, what it is, a flow's stages as a route strip, and its
    /// command block: what approving runs, whole, in the code face, what the
    /// change box says of itself and the box, and the yard's sentences for
    /// what approving does. `n` numbers it among the cards for the
    /// selectors a test finds it by.
    fn build_card(
        &self,
        n: usize,
        card: &BuildCard,
        mono: Option<SharedString>,
        palette: Palette,
    ) -> Div {
        let user = self.model.as_ref().map(|m| m.me()).unwrap_or_default();
        let lead = match card.weight {
            Some(_) => super::ask::run_runs(&self.yard, user),
            None => "The yardmaster files:".to_string(),
        };
        let mut command = div()
            .debug_selector(move || format!("build card command {n}"))
            .text_size(rems(TYPE_CODE))
            .child(card.command.clone());
        if let Some(mono) = &mono {
            command = command.font_family(mono.clone());
        }
        let mut block = div()
            .debug_selector(move || format!("build card block {n}"))
            .px_3()
            .py_2p5()
            .rounded_md()
            .border_1()
            .border_color(palette.line)
            .bg(palette.side)
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xs().text_color(palette.faint).child(lead))
            .child(command)
            .child(
                div()
                    .debug_selector(move || format!("build card words {n}"))
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(card.words.clone()),
            )
            .child(change_box(
                &card.rows,
                &format!("build card {n} change"),
                mono,
                palette,
            ));
        for (at, does) in card.does.iter().enumerate() {
            block = block.child(
                div()
                    .debug_selector(move || format!("build card does {n} {at}"))
                    .text_xs()
                    .child(does.clone()),
            );
        }
        let mut frame = div()
            .debug_selector(move || format!("build card {n}"))
            .flex()
            .flex_col()
            .gap_2p5()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(palette.line)
            .bg(palette.ground);
        if let Some(weight) = &card.weight {
            frame = frame.child(
                div()
                    .debug_selector(move || format!("build card weight {n}"))
                    .text_color(palette.text_accent)
                    .child(weight.clone()),
            );
        }
        frame = frame.child(
            div()
                .debug_selector(move || format!("build card question {n}"))
                .text_size(rems(TYPE_TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(card.question.clone()),
        );
        for (at, line) in card.context.iter().enumerate() {
            frame = frame.child(
                div()
                    .debug_selector(move || format!("build card context {n} {at}"))
                    .text_color(palette.faint)
                    .child(line.clone()),
            );
        }
        if let Some((names, added)) = &card.strip {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            frame = frame.child(Self::stage_strip(
                &names,
                added.first().copied(),
                &format!("{n}"),
                palette,
                "build card",
            ));
        }
        frame.child(block)
    }

    /// A "+" of the track, `at` counting from the first, at `x` over the
    /// track's centre line `y`: 28 across and round, with a halo of the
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
        // Held in its fill while the insertion form is open, as a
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
        div()
            .id(name.clone())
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
            .cursor_pointer()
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

    /// The insertion form in the stage panel asks who works the
    /// stage first, as four type tiles; then "Write a new one" (the field
    /// its name is typed in, what Add does or why it is held, Cancel and
    /// Add) with the ready stages of the type under it, by line; and for a
    /// ready stage picked, its name, where its outcomes lead and who works
    /// it. `None` where no "+" of this flow asks.
    fn build_naming(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let plus = self.build_plus.as_ref().filter(|plus| {
            plus.depot == depot && plus.flow == flow.name && plus.flow_type == flow.flow_type
        })?;
        let after = &plus.after;
        let head = match (plus.kind, &plus.ready) {
            (None, _) => format!("New stage after {after}"),
            (Some(kind), None) => format!("New {} stage after {after}", kind_words(kind)),
            (Some(_), Some(ready)) => format!(
                "Ready stage {} from {}, after {after}",
                ready.row.stage, ready.row.line
            ),
        };
        let mut block = div()
            .debug_selector(|| "build naming".to_string())
            .p_6()
            .max_w(px(READING_WIDTH))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .overflow_hidden()
                            .text_size(rems(TYPE_SECTION))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(head),
                    )
                    .when(plus.kind.is_some(), |row| {
                        row.child(kit_link("build naming back".to_string(), "Back").on_click(
                            cx.listener(|this, _, window, cx| this.build_plus_back(window, cx)),
                        ))
                    }),
            );
        block = match (plus.kind, &plus.ready) {
            (None, _) => block.child(self.build_type_tiles(palette, cx)).child(
                div().flex().flex_row().justify_end().child(
                    Button::new("build naming cancel")
                        .outline()
                        .label("Cancel")
                        .debug_selector(|| "build naming cancel".to_string())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.build_cancel_plus(window, cx)),
                        ),
                ),
            ),
            (Some(kind), None) => {
                let typed = plus.field.read(cx).value().to_string();
                let held = model::build_stage_held(&typed, &flow.stages);
                let says = match held {
                    Some(held @ (StageNameHeld::Malformed | StageNameHeld::Taken)) => {
                        stage_held_words(held, &typed)
                    }
                    _ => NAMING_SAYS.to_string(),
                };
                let add = held
                    .is_none()
                    .then(|| cx.listener(|this, _, _, cx| this.build_add_plus(cx)));
                block
                    .child(
                        div()
                            .debug_selector(|| "build write new".to_string())
                            .text_size(rems(TYPE_BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Write a new one"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "build naming field".to_string())
                            .child(kit_input(&plus.field)),
                    )
                    .child(self.build_naming_foot(says, add, palette, cx))
                    .children(self.build_ready_list(kind, palette, cx))
            }
            (Some(_), Some(ready)) => {
                self.build_ready_questions(plus, ready, flow, block, palette, cx)
            }
        };
        Some(block)
    }

    /// The foot of a step of the "+": what Add does or why it is held, then
    /// Cancel and Add, dim where `add` is none.
    fn build_naming_foot(
        &self,
        says: String,
        add: Option<impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "build naming says".to_string())
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(says),
            )
            .child(
                Button::new("build naming cancel")
                    .outline()
                    .label("Cancel")
                    .debug_selector(|| "build naming cancel".to_string())
                    .on_click(
                        cx.listener(|this, _, window, cx| this.build_cancel_plus(window, cx)),
                    ),
            )
            .child(
                Button::new("build naming add")
                    .primary()
                    .label("Add")
                    .debug_selector(|| "build naming add".to_string())
                    .disabled(add.is_none())
                    .when_some(add, |el, click| el.on_click(click)),
            )
    }

    /// The four type tiles a "+" asks first: who works the stage, each with
    /// its glyph and word. A press on one picks it.
    fn build_type_tiles(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let tiles = StageType::ALL.map(|kind| {
            let tint = palette.faint;
            let glyph: AnyElement = match kind {
                StageType::Ai => bot_glyph(GLYPH, tint).into_any_element(),
                StageType::Person => person_glyph(GLYPH, tint).into_any_element(),
                StageType::Script => terminal_glyph_at(GLYPH, tint).into_any_element(),
                StageType::Linked => track_glyph_at(GLYPH, tint).into_any_element(),
            };
            let at = format!("build plus type {}", kind.wire());
            Button::new(SharedString::from(at.clone()))
                .outline()
                .debug_selector(move || at.clone())
                .w(px(BUILD_TILE_WIDE))
                .min_w(px(BUILD_TILE_LEAST))
                .h_auto()
                .min_h(px(BUILD_TILE_HIGH))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(2.))
                        .child(glyph)
                        .child(
                            div()
                                .text_size(rems(TYPE_BODY))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(palette.text)
                                .child(kind.word()),
                        ),
                )
                .on_click(
                    cx.listener(move |this, _, window, cx| this.build_pick_type(kind, window, cx)),
                )
        });
        div()
            .debug_selector(|| "build plus types".to_string())
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(8.))
            .children(tiles)
    }

    /// "Ready stages" under "Write a new one": the ready stages of `kind`
    /// from the yard's lines, under each line's name, each row the stage's
    /// name and its stage file's first line, and a press on one picks it.
    /// None where the yard has no such call; while the read is on its way,
    /// where it failed, and where no line has one, a line says so.
    fn build_ready_list(
        &self,
        kind: StageType,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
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
            .pt_2()
            .border_t_1()
            .border_color(palette.line)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .child("Ready stages"),
            );
        let rows = match (model.ready_stages(kind), model.ready_notice()) {
            (_, Some(notice)) => return Some(list.child(quiet(notice.to_string()))),
            (None, None) => {
                return Some(list.child(quiet("Reading the yard's lines…".to_string())));
            }
            (Some(rows), None) => rows,
        };
        let lines = model::ready_by_line(rows);
        if lines
            .iter()
            .all(|(_, rows)| rows.iter().all(|row| row.stage.is_empty()))
        {
            return Some(list.child(quiet(READY_NONE.to_string())));
        }
        for (line, rows) in lines {
            list = list.child(
                div()
                    .min_w_0()
                    .truncate()
                    .overflow_hidden()
                    .pt_1()
                    .text_size(rems(TYPE_META))
                    .font_weight(FontWeight::SEMIBOLD)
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
                        .px_2()
                        .rounded_md()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .overflow_hidden()
                                .text_size(rems(TYPE_BODY))
                                .font_weight(FontWeight::MEDIUM)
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

    /// A ready stage's questions: its name, in the field and editable;
    /// where each of its outcomes leads, a stage of the flow or none; and
    /// who works it, a group of the line of its type or, where a card can
    /// carry it, the line's group as a new group under a name that can be
    /// changed. Then what Add does or why it is held, Cancel and Add.
    fn build_ready_questions(
        &self,
        plus: &BuildPlus,
        ready: &BuildReady,
        flow: &LineFlow,
        block: Div,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let label = |words: &str| {
            div()
                .text_size(rems(TYPE_BODY))
                .font_weight(FontWeight::MEDIUM)
                .child(words.to_string())
        };
        let typed = plus.field.read(cx).value().trim().to_string();
        let leads: Vec<String> = flow
            .stages
            .iter()
            .map(|stage| stage.stage.clone())
            .filter(|stage| *stage != typed)
            .collect();
        let mut outcomes = div()
            .debug_selector(|| "build ready outcomes".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .child(label("Where its outcomes lead"));
        if ready.outcomes.is_empty() {
            outcomes = outcomes.child(
                div()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child("It names no outcome."),
            );
        }
        for (at, (outcome, to)) in ready.outcomes.iter().enumerate() {
            let mut choices = div().flex().flex_row().flex_wrap().gap_1();
            for lead in std::iter::once(None).chain(leads.iter().map(Some)) {
                let chosen = to.as_ref() == lead;
                let word = lead.map_or("None".to_string(), Clone::clone);
                let id = format!(
                    "build lead {outcome} {}",
                    lead.map_or("none", String::as_str)
                );
                let lead = lead.cloned();
                choices = choices.child(choice_chip(id, word, chosen).on_click(
                    cx.listener(move |this, _, _, cx| this.build_lead(at, lead.clone(), cx)),
                ));
            }
            outcomes = outcomes.child(
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .w(px(96.))
                            .flex_none()
                            .min_w_0()
                            .truncate()
                            .overflow_hidden()
                            .pt_1()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(outcome.clone()),
                    )
                    .child(choices.flex_1().min_w_0()),
            );
        }
        let groups = self.build_groups_of();
        let offered = model::ready_new_group(&ready.row);
        let mut works = div()
            .debug_selector(|| "build ready works".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .child(label("Who works it"));
        let mut chips = div().flex().flex_row().flex_wrap().gap_1();
        for group in &groups {
            let chosen = ready.works.as_ref() == Some(&BuildWorks::Group(group.clone()));
            let picked = group.clone();
            chips = chips.child(
                choice_chip(format!("build works {group}"), group.clone(), chosen).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.build_works(BuildWorks::Group(picked.clone()), cx)
                    }),
                ),
            );
        }
        if offered.is_some() {
            let chosen = ready.works == Some(BuildWorks::New);
            chips = chips.child(
                choice_chip(
                    "build works new".to_string(),
                    "New group".to_string(),
                    chosen,
                )
                .on_click(cx.listener(|this, _, _, cx| this.build_works(BuildWorks::New, cx))),
            );
        }
        works = works.child(chips);
        if groups.is_empty() && offered.is_none() {
            works = works.child(
                div()
                    .debug_selector(|| "build works none".to_string())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(no_group_words(plus.kind)),
            );
        }
        if ready.works == Some(BuildWorks::New) {
            works = works
                .child(
                    div()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(
                            "The line's group, added under this name with its prompt and no env.",
                        ),
                )
                .child(
                    div()
                        .debug_selector(|| "build works name".to_string())
                        .child(kit_input(&ready.group)),
                );
        }
        let (pick, held) = self.build_ready_pick(plus, ready, cx);
        let says = held.unwrap_or_else(|| READY_SAYS.to_string());
        let add = pick
            .is_some()
            .then(|| cx.listener(|this, _, _, cx| this.build_add_plus(cx)));
        block
            .child(label("Name"))
            .child(
                div()
                    .debug_selector(|| "build naming field".to_string())
                    .child(kit_input(&plus.field)),
            )
            .child(outcomes)
            .child(works)
            .child(self.build_naming_foot(says, add, palette, cx))
    }
    /// What stands under the line's name where a change to the stages of
    /// `read` moved since it was proposed: its words, with Clear. `None`
    /// where none did.
    fn build_flow_moved(
        &self,
        model: &Model,
        depot: &str,
        read: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let change = model
            .changes(depot)
            .find(|change| change.key.is_flow(read) && build_moved(change).is_some())?;
        let words = model::build_moved_words(change)?;
        let key = change.key.clone();
        let depot = depot.to_string();
        Some(
            div()
                .px_4()
                .pt_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .debug_selector(|| "build flow moved".to_string())
                        .text_sm()
                        .text_color(palette.faint)
                        .child(words),
                )
                .child(div().flex().flex_row().child(
                    kit_link("build flow moved clear".to_string(), "Clear").on_click(cx.listener(
                        move |this, _, _, cx| this.build_forget(&depot, Some(key.clone()), cx),
                    )),
                )),
        )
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

/// Whether `change` moved since it was proposed.
fn build_moved(change: &Change) -> Option<()> {
    matches!(change.now, ChangeNow::Moved(_)).then_some(())
}

/// The head of a sheet over Build's pane: the kicker chip of the context
/// drawer (what is edited), its name in the title role and what it is of in
/// the meta.
fn sheet_head(
    kicker: &str,
    title: &str,
    meta: String,
    mono: Option<SharedString>,
    palette: Palette,
) -> Div {
    let mut chip = div()
        .debug_selector(|| "build sheet kicker".to_string())
        .flex_none()
        .px(px(6.))
        .rounded_sm()
        .border_1()
        .border_color(palette.line)
        .text_size(rems(TYPE_CODE))
        .text_color(palette.faint)
        .child(kicker.to_string());
    if let Some(mono) = mono {
        chip = chip.font_family(mono);
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .min_h(px(32.))
        .child(chip)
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
fn sheet_from(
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
            .rounded_sm()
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

/// The source control stays in place while its panel is open.
fn build_name(flow: &LineFlow, source: Div, palette: Palette) -> Div {
    div()
        .px_6()
        .py_4()
        .border_b_1()
        .border_color(palette.line)
        .flex_none()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .debug_selector(|| "build name".to_string())
                .min_w_0()
                .truncate()
                .overflow_hidden()
                .text_size(rems(TYPE_QUESTION))
                .font_weight(FontWeight::SEMIBOLD)
                .child(flow.name.clone()),
        )
        .child(source)
}

/// The key a text of the panel stands open under: its depot, its flow, its
/// stage and which of the stage's texts it is.
fn text_key(depot: &str, flow: &LineFlow, stage: &str, which: &str) -> String {
    format!("{depot}\0{}\0{stage}\0{which}", model::line_flow_key(flow))
}

/// The proposed mark's word: the kit's small outline `Tag`, round, with
/// the accent's edge and text. `at` names it, and a test finds it by that
/// name.
fn proposed_tag(at: String, palette: Palette) -> gpui::Div {
    div().debug_selector(move || at.clone()).flex_none().child(
        Tag::custom(
            palette.ground.into(),
            palette.text_accent.into(),
            palette.accent.into(),
        )
        .outline()
        .rounded_full()
        .small()
        .min_h(px(PILL_HIGH))
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child("proposed"),
    )
}

/// Section heading in the stage detail column.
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

/// Who works a stage of `kind`, as a head says it: `New AI stage`.
fn kind_words(kind: StageType) -> &'static str {
    match kind {
        StageType::Ai => "AI",
        StageType::Person => "person's",
        StageType::Script => "script",
        StageType::Linked => "linked yard",
    }
}

/// What stands where no group of the line can work a ready stage and the
/// line's own cannot be added: a person's or another yard's is never added
/// from here, since the card carries no members and no peer.
fn no_group_words(kind: Option<StageType>) -> &'static str {
    match kind {
        Some(StageType::Person | StageType::Linked) => {
            "No group of this line works stages of this type. Add one in a terminal first: a card carries no members and no linked yard."
        }
        _ => {
            "No group of this line works stages of this type, and the line's own cannot be carried on a card."
        }
    }
}

/// One choice of a row of choices, as the kit's small `Button`: outlined
/// and quiet, filled where it is chosen. `id` names it and a test finds it
/// by that name.
fn choice_chip(id: String, label: String, chosen: bool) -> Button {
    let at = format!("{id} {}", if chosen { "on" } else { "off" });
    Button::new(SharedString::from(id))
        .small()
        .map(|el| if chosen { el.primary() } else { el.outline() })
        .debug_selector(move || at.clone())
        .max_w_full()
        .min_w_0()
        .text_size(rems(TYPE_META))
        .child(div().min_w_0().truncate().overflow_hidden().child(label))
}

#[cfg(debug_assertions)]
impl Footplate {
    /// The shots of the "+" after review, on yardr's default flow once its
    /// line is read: `build-plus-types` is its first step, the four type
    /// tiles; `build-plus-ready` AI picked, "Write a new one" over the ready
    /// stages the yard read; `build-plus-pick` the first of those picked,
    /// its first outcome led to approved and the line's group chosen as new.
    pub(crate) fn shot_build_plus(
        &mut self,
        shot: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.build_press_plus(("yardr", "default", ""), "review", window, cx);
        if shot == "build-plus-types" {
            cx.notify();
            return;
        }
        self.build_pick_type(StageType::Ai, window, cx);
        #[cfg(unix)]
        if shot == "build-plus-pick" {
            let rows: Vec<ReadyStage> =
                serde_json::from_value(crate::shot::ready_stages()["result"].clone())
                    .unwrap_or_default();
            if let Some(row) = rows.into_iter().next() {
                self.build_pick_ready(row, window, cx);
                self.build_lead(0, Some("approved".into()), cx);
                self.build_works(BuildWorks::New, cx);
            }
        }
        cx.notify();
    }
}
