//! The line editor. Each stage has a place on the vertical track.
//! A selection opens the stage beside the track or on its own page.
//! Stage files and group prompts use the same sheets as the drawer.
//! What is changed of a flow is kept on the line until Review changes, whose
//! Save puts it in force in the yard, one call a flow (`put_line_in` in
//! `stagefile.rs`). A command, a new group and a route are still filed by the
//! yardmaster, from the same review once no flow is left to save.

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
    build_rail, build_review_low, build_sheet_wide,
};
use super::repo::RepoAct;
use super::stagefile::{NOT_LANDED, SaveFrom, StageAt, change_box};
use super::ui::{
    Choice, Picker, SEARCH_AT, bot_glyph, input as kit_input, kit_link, person_glyph, plus_glyph,
    select as kit_select, set_input_value, terminal_glyph_at, text_measured, track_glyph_at,
};
use super::{Footplate, expanded_text_key};
use crate::api::{FlowSave, LineFlow, LineGroup, LinePrompt, LineStage, ReadyStage};
use crate::model::{
    self, BuildCard, Change, ChangeKey, ChangeNow, FlowReview, FlowView, Model, PromptOwner,
    ReadyPick, ReadyWorks, RoleSet, Selected, StageNameHeld, StageType, TextHeld,
};
use crate::select;
use crate::theme::{
    Palette, TYPE_BODY, TYPE_CODE, TYPE_META, TYPE_QUESTION, TYPE_SECTION, TYPE_TITLE,
};
use crate::unlock;

/// The stage Build has picked: its depot, flow (name and type) and stage.
/// A press on a stage picks it, and another press on it lets it go.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BuildPick {
    pub(crate) depot: String,
    pub(crate) flow: String,
    pub(crate) flow_type: String,
    pub(crate) stage: String,
}

/// Build's review of the changes of a depot, while it stands over the pane:
/// one flow at a time with its Save, then what the yardmaster files.
pub(crate) struct BuildSheet {
    pub(crate) depot: String,
    /// The flow's name typed back, where no unlock is offered.
    pub(crate) typeback: Entity<InputState>,
    /// The flow and the save that is on its way, or whose answer was lost.
    pub(crate) sent: Option<(String, FlowSave)>,
    pub(crate) sending: bool,
    /// Why the last save did not go.
    pub(crate) said: Option<String>,
    /// The yard has no call that saves a flow, so a bead is offered.
    pub(crate) too_old: bool,
    pub(crate) lost: bool,
    /// The window is too low for a flow's changes to scroll between the words
    /// over them and the buttons: they stand whole, and the sheet scrolls.
    low: bool,
}

impl BuildSheet {
    fn high(&self) -> LayerHigh {
        match self.low {
            true => LayerHigh::Content,
            false => LayerHigh::Pane,
        }
    }
}

/// How high a layer over Build's pane is.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum LayerHigh {
    /// An editor's: 584 at the most, its field taking what its words and
    /// buttons leave.
    Field,
    /// As high as what it holds, up to the pane's own height: a review's
    /// changes scroll between its words and its buttons.
    Pane,
    /// As high as what it holds, the layer scrolling.
    Content,
}

/// Whether `window` is too low for a review whose changes scroll inside it.
pub(super) fn build_low(window: &Window) -> bool {
    build_review_low(
        f32::from(window.viewport_size().height),
        f32::from(window.rem_size()),
    )
}

/// The fields of the stage picked, of who works it: its role's Select and
/// the number typed for its `max`, with what the line last said the number
/// is, and why what is typed or pressed does not stand.
pub(crate) struct BuildRole {
    pub(crate) pick: BuildPick,
    pub(crate) role: Picker,
    pub(crate) max: Entity<InputState>,
    given: Option<u64>,
    held: Option<&'static str>,
}

/// The question that gives a bead type its own flow in a depot: the field
/// the type is typed in.
pub(crate) struct BuildKind {
    pub(crate) depot: String,
    pub(crate) field: Entity<InputState>,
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
                && self
                    .model
                    .as_ref()
                    .and_then(Model::build_place)
                    .is_some_and(|(of, _, kind)| (of, kind) == (depot.as_str(), flow_type.as_str()))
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
            self.build_kind = None;
            self.build_whole.clear();
        }
        self.source_details = None;
        self.repo_sheet = None;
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
        self.build_kind = None;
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
        if let Some(sheet) = &mut self.build_cards {
            sheet.low = build_low(window);
        }
        self.sync_build_role(window, cx);
    }

    /// The flow a pick is of, as the yard read it.
    fn build_pick_flow(&self, pick: &BuildPick) -> Option<LineFlow> {
        let model = self.model.as_ref()?;
        let flow = model.line_flow(&pick.depot, &pick.flow, &pick.flow_type)?;
        Some(flow.into_owned())
    }

    /// The fields of who works the stage picked: made where another stage is
    /// picked, and given the roles and what the line says of the stage now.
    fn sync_build_role(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.build_pick.clone().and_then(|pick| {
            let flow = self.build_pick_flow(&pick)?;
            let model = self.model.as_ref()?;
            let shown = model.build_flow(&pick.depot, &flow);
            let stage = shown.stages.iter().find(|s| s.stage == pick.stage)?.clone();
            let editable = !stage.terminal && model::line_stage_source(&flow).editable();
            editable.then(|| (pick.clone(), stage, model.build_roles(&pick.depot)))
        });
        let Some((pick, stage, mut roles)) = shown else {
            self.build_role = None;
            return;
        };
        let role = (stage.role.as_ref()).map_or(String::new(), |record| record.role.clone());
        if !role.is_empty() && !roles.contains(&role) {
            roles.push(role.clone());
        }
        let mut items = vec![Choice::new(
            String::new(),
            "No role".to_string(),
            "build role none".to_string(),
        )];
        items.extend(roles.into_iter().map(|role| {
            let selector = format!("build role {role}");
            Choice::new(role.clone(), role, selector)
        }));
        let make = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            Picker::new(
                searchable,
                |this, value, window, cx| {
                    window.focus(&this.focus, cx);
                    this.build_set_role(RoleSet::Role(value), cx);
                },
                window,
                cx,
            )
        };
        let max = model::stage_max(&stage);
        let text = max.map_or(String::new(), |max| max.to_string());
        let mut fields = match self.build_role.take().filter(|fields| fields.pick == pick) {
            Some(fields) => fields,
            None => {
                let seed = text.clone();
                let field = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("No limit of its own")
                        .default_value(seed)
                });
                cx.subscribe_in(&field, window, |this, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.build_type_max(cx);
                    }
                })
                .detach();
                BuildRole {
                    pick,
                    role: make(items.len() > SEARCH_AT, window, cx),
                    max: field,
                    given: max,
                    held: None,
                }
            }
        };
        // The number moved other than by what is typed: an Undo, a save or
        // the line read again.
        if fields.given != max {
            fields.given = max;
            if typed_max(&fields.max.read(cx).value()) != Some(max) {
                (fields.max).update(cx, |field, cx| field.set_value(text, window, cx));
            }
            fields.held = None;
        }
        fields.role.sync(items, &role, make, window, cx);
        self.build_role = Some(fields);
    }

    /// A number typed for the picked stage's `max`: it stands on the line at
    /// once where it is one, or empty.
    fn build_type_max(&mut self, cx: &mut Context<Self>) {
        let Some(fields) = self.build_role.as_mut() else {
            return;
        };
        match typed_max(&fields.max.read(cx).value()) {
            Some(max) => self.build_set_role(RoleSet::Max(max), cx),
            None => {
                fields.held = Some(MAX_RULE);
                cx.notify();
            }
        }
    }

    /// Sets one field of who works the picked stage, on the flow's change.
    pub(crate) fn build_set_role(&mut self, set: RoleSet, cx: &mut Context<Self>) {
        let Some(pick) = self.build_role.as_ref().map(|fields| fields.pick.clone()) else {
            return;
        };
        let Some(flow) = self.build_pick_flow(&pick) else {
            return;
        };
        let mut stands = true;
        self.change(cx, |m| {
            stands = m.build_set_role(&pick.depot, &flow, &pick.stage, set);
            Vec::new()
        });
        if let Some(fields) = self.build_role.as_mut() {
            fields.held = (!stands).then_some(OWN_STANDS);
        }
        cx.notify();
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
        (self.build_cards.as_ref()).is_some_and(|sheet| focused(&sheet.typeback))
            || (self.repo_sheet.as_ref()).is_some_and(|sheet| focused(&sheet.typeback))
            || (self.build_role.as_ref()).is_some_and(|fields| focused(&fields.max))
            || (self.build_kind.as_ref()).is_some_and(|kind| focused(&kind.field))
            || self
                .build_cmd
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

    /// Review changes: lays out the first flow with changes, with its Save,
    /// or the cards of what the yardmaster files where no flow has any, in a
    /// view over the pane. Nothing is saved or mailed before its button.
    pub(crate) fn build_save(&mut self, depot: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.build_left(depot) {
            self.source_details = None;
            self.repo_sheet = None;
            self.build_kind = None;
            let typeback = cx.new(|cx| InputState::new(window, cx));
            // Enter saves, as it does in a stage file's review.
            cx.subscribe_in(
                &typeback,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter {
                        secondary: false,
                        shift: false,
                    } => this.build_save_flow(cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            )
            .detach();
            window.focus(&self.focus.clone(), cx);
            self.build_cards = Some(BuildSheet {
                depot: depot.to_string(),
                typeback,
                sent: None,
                sending: false,
                said: None,
                too_old: false,
                lost: false,
                low: build_low(window),
            });
            cx.notify();
        }
    }

    /// Whether anything of `depot` is left to save or to mail.
    fn build_left(&self, depot: &str) -> bool {
        self.model
            .as_ref()
            .is_some_and(|m| m.flow_review(depot).is_some() || !m.build_to_file(depot).is_empty())
    }

    /// Save, on the review of a flow: through the weighty gate (the system's
    /// unlock, or the flow's name typed back) and then in one call, the flow
    /// with every text that goes with it.
    pub(crate) fn build_save_flow(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting() {
            return;
        }
        let (Some(sheet), Some(model)) = (self.build_cards.as_ref(), self.model.as_ref()) else {
            return;
        };
        if sheet.sending || sheet.too_old || model.line_rereading() {
            return;
        }
        let Some(review) = model.flow_review(&sheet.depot) else {
            return;
        };
        let typeback = sheet.typeback.clone();
        let typed_back = !self.unlock_available();
        let named = typeback.read(cx).value().trim() == review.flow;
        let Some(sheet) = self.build_cards.as_mut() else {
            return;
        };
        if typed_back && !named {
            sheet.said = Some(format!("Not saved: type {} to save it.", review.flow));
            return cx.notify();
        }
        sheet.sending = true;
        sheet.said = None;
        sheet.sent = Some((review.flow.clone(), review.save.clone()));
        cx.notify();
        let reason = unlock::line_reason(&review.place, &self.yard);
        let go = move |this: &mut Self, session: u64, cx: &mut Context<Self>| {
            this.put_line_in(session, review.save, review.flow, SaveFrom::Build, cx)
        };
        let session = self.session;
        if typed_back {
            set_input_value(self.handle, &typeback, String::new(), cx);
            return go(self, session, cx);
        }
        self.unlock_then(session, reason, cx, go, move |this, session, cx| {
            if session == this.session
                && let Some(sheet) = this.build_cards.as_mut()
            {
                sheet.sending = false;
            }
            cx.notify();
        });
    }

    /// A flow of `depot` was saved or filed from its review, which goes on
    /// to what is left, or closes.
    pub(super) fn build_sheet_on(&mut self, depot: &str, cx: &mut Context<Self>) {
        let left = self.build_left(depot);
        if let Some(sheet) = self
            .build_cards
            .as_mut()
            .filter(|sheet| sheet.depot == depot)
        {
            (sheet.sending, sheet.lost, sheet.too_old) = (false, false, false);
            (sheet.sent, sheet.said) = (None, None);
            if !left {
                self.build_cards = None;
            }
        }
        cx.notify();
    }

    /// The line of `depot` was read while its review stood: a save whose
    /// answer was lost went where nothing of it is a change any more.
    pub(super) fn build_sheet_read(&mut self, depot: &str, cx: &mut Context<Self>) {
        let Some(sheet) = (self.build_cards.as_mut())
            .filter(|sheet| sheet.depot == depot && !sheet.sending && sheet.lost)
        else {
            return;
        };
        sheet.lost = false;
        let Some((flow, save)) = sheet.sent.take() else {
            return;
        };
        let model = self.model.as_ref();
        let waits = model.is_some_and(|m| {
            (m.build_saves(depot).iter()).any(|(_, kind)| *kind == save.bead_type)
        });
        if waits {
            sheet.said = Some(NOT_LANDED.to_string());
            return cx.notify();
        }
        let read = model.and_then(|m| m.line_flow(depot, &flow, &save.bead_type));
        let read = read.map(|flow| flow.into_owned());
        let name = read.as_ref().map_or(flow, |read| read.name.clone());
        self.line_saved(&save, read.as_ref(), name, &SaveFrom::Build, cx);
    }

    /// File a bead, on a review the yard has no call to save: the bead
    /// carries the flow and its texts whole, and the changes are let go once
    /// it is filed.
    fn build_file_flow(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting() {
            return;
        }
        let (Some(sheet), Some(model)) = (self.build_cards.as_mut(), self.model.as_ref()) else {
            return;
        };
        let review = model.flow_review(&sheet.depot);
        let Some(review) = review.filter(|_| sheet.too_old && !sheet.sending) else {
            return;
        };
        let (depot, save, flow) = (sheet.depot.clone(), review.save, review.flow);
        let Some(read) = model.line_flow(&depot, &flow, &save.bead_type) else {
            return;
        };
        let (title, body) = model::flow_save_bead(&save, &read);
        sheet.sending = true;
        sheet.said = None;
        cx.notify();
        let (session, project) = (self.session, depot.clone());
        self.ask_in(
            session,
            cx,
            move |client, me| client.file_bead(&title, &body, &project, me),
            move |this, filed, cx| {
                match filed {
                    Ok(bead) => {
                        this.change_in(session, cx, |m| {
                            m.flow_saved(&depot, &flow, &save, None);
                            Vec::new()
                        });
                        if this.session == session {
                            this.line_filed_as(&save, flow, bead.id);
                            this.build_sheet_on(&depot, cx);
                        }
                    }
                    Err(err) if this.session == session => {
                        if let Some(sheet) = this.build_cards.as_mut() {
                            sheet.sending = false;
                            sheet.said = Some(format!("Not filed: {err}"));
                        }
                    }
                    Err(_) => {}
                }
                cx.notify();
            },
        );
    }

    /// What Build shows, as the line its mails say they were written from,
    /// and the yardmaster's column beside it too: the flow it stands on in
    /// its depot, and the stage picked on that flow, if one is.
    pub(crate) fn build_on(&self) -> String {
        let Some((depot, flow, flow_type)) = self.model.as_ref().and_then(Model::build_place)
        else {
            return model::on_line(&["Build"]);
        };
        let stage = self
            .build_pick
            .as_ref()
            .filter(|pick| (pick.depot.as_str(), pick.flow_type.as_str()) == (depot, flow_type))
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
            || self.build_field_focused(window, cx)
        {
            return;
        }
        match e.keystroke.key.as_str() {
            "y" => self.toggle_build_chat(window, cx),
            "s" => self.toggle_line_source(cx),
            "a" => self.repo_key(RepoAct::Apply, window, cx),
            "t" => self.repo_key(RepoAct::Back(model::GoBack::Take), window, cx),
            "f" => self.repo_key(RepoAct::Back(model::GoBack::Follow), window, cx),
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
    /// every change of the depot that no save here takes and is not mailed
    /// yet, and asks for no
    /// more than that: each becomes its own card in Decide, which this window
    /// approves none of. The mail goes through `file_line_mail`, with its words and its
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
        if self
            .build_cards
            .as_ref()
            .is_none_or(|sheet| sheet.depot != depot)
        {
            return;
        }
        let review = model::build_review(depot, &changes, line);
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

    /// Close, on the review: the changes stand on the line as they did. Held
    /// while a save is on its way, whose answer is said there.
    pub(super) fn build_close_cards(&mut self, cx: &mut Context<Self>) {
        if self.build_cards.as_ref().is_none_or(|sheet| !sheet.sending) {
            self.build_cards = None;
        }
        cx.notify();
    }

    /// Asks which bead type to give a flow of its own in `depot`.
    pub(crate) fn build_ask_kind(
        &mut self,
        depot: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("A bead type"));
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => {
                    let typed = (this.build_kind.as_ref())
                        .map(|kind| kind.field.read(cx).value().to_string());
                    if let Some(typed) = typed {
                        this.build_start_kind(&typed, window, cx)
                    }
                }
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        window.focus(&field.focus_handle(cx), cx);
        self.build_plus = None;
        self.build_kind = Some(BuildKind {
            depot: depot.to_string(),
            field,
        });
        cx.notify();
    }

    /// Drafts the first flow of the bead type `kind`, over the depot's own,
    /// and shows it. Nothing is saved by it.
    pub(crate) fn build_start_kind(
        &mut self,
        kind: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(depot) = self.build_kind.as_ref().map(|kind| kind.depot.clone()) else {
            return;
        };
        let mut started = false;
        self.change(cx, |m| {
            started = m.build_first(&depot, kind);
            Vec::new()
        });
        if started {
            self.build_kind = None;
            self.build_pick = None;
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// Shows the flow of `kind` that is drafted in `depot`, or with an empty
    /// type the open row's again.
    fn build_show_kind(&mut self, depot: &str, kind: &str, cx: &mut Context<Self>) {
        self.build_pick = None;
        self.build_plus = None;
        self.build_kind = None;
        self.change(cx, |m| {
            m.build_show(depot, kind);
            Vec::new()
        });
    }

    /// What stands under the name of a depot's own flow, or of a type's
    /// flow that is not saved yet: the offer to give a bead type its own flow
    /// and the ones drafted, or the way back to the depot's own.
    fn build_kinds_row(
        &self,
        model: &Model,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let row = div().px_6().pt_3().flex().flex_col().gap_2();
        let line = || div().flex().flex_row().flex_wrap().items_center().gap_1();
        let words = |at: &'static str, words: String| {
            div()
                .debug_selector(move || at.to_string())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        if model::line_stage_source(flow) == model::StageSource::Draft {
            let of = depot.to_string();
            return Some(row.child(words(
                "build draft",
                format!(
                    "Nothing of this is in the yard yet. Until it is saved, {} follow the depot's own flow.",
                    model::place_words(depot, &flow.flow_type)
                ),
            )).child(line().child(
                kit_link("build own flow".to_string(), "Back to the depot's own flow").on_click(
                    cx.listener(move |this, _, _, cx| this.build_show_kind(&of, "", cx)),
                ),
            )));
        }
        if !flow.flow_type.is_empty() || !model::line_stage_source(flow).editable() {
            return None;
        }
        let mut drafts = line();
        for kind in model.build_drafts(depot) {
            let (of, to) = (depot.to_string(), kind.to_string());
            drafts = drafts.child(
                choice_chip(
                    format!("build draft {kind}"),
                    format!("{kind}, not saved"),
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.build_show_kind(&of, &to, cx))),
            );
        }
        let Some(asked) = self.build_kind.as_ref().filter(|kind| kind.depot == depot) else {
            let of = depot.to_string();
            return Some(
                row.child(
                    drafts.child(
                        Button::new("build kind")
                            .outline()
                            .small()
                            .label("Give a bead type its own flow")
                            .debug_selector(|| "build kind".to_string())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.build_ask_kind(&of, window, cx)
                            })),
                    ),
                ),
            );
        };
        let typed = asked.field.read(cx).value().trim().to_string();
        let held = model.build_kind_held(depot, &typed);
        let says = match held {
            Some(StageNameHeld::Malformed) => model::STAGE_NAME_RULE.to_string(),
            Some(StageNameHeld::Taken) => format!("{typed} has a flow of its own already."),
            Some(StageNameHeld::Blank) | None => KIND_SAYS.to_string(),
        };
        let mut chips = line();
        for kind in model.build_kinds(depot) {
            let to = kind.clone();
            chips = chips.child(
                choice_chip(format!("build kind {kind}"), kind, false).on_click(
                    cx.listener(move |this, _, window, cx| this.build_start_kind(&to, window, cx)),
                ),
            );
        }
        Some(
            row.child(drafts)
                .child(chips)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .debug_selector(|| "build kind field".to_string())
                                .flex_1()
                                .min_w_0()
                                .max_w(px(280.))
                                .child(kit_input(&asked.field)),
                        )
                        .child(
                            Button::new("build kind cancel")
                                .outline()
                                .label("Cancel")
                                .debug_selector(|| "build kind cancel".to_string())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.build_kind = None;
                                    window.focus(&this.focus.clone(), cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("build kind start")
                                .primary()
                                .label("Start")
                                .debug_selector(|| "build kind start".to_string())
                                .disabled(held.is_some())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.build_start_kind(&typed, window, cx)
                                })),
                        ),
                )
                .child(words("build kind says", says)),
        )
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
            .line_flow(&plus.depot, &plus.flow, &plus.flow_type)?
            .into_owned();
        let typed = plus.field.read(cx).value().to_string();
        let held = model::build_stage_held(&typed, &model.build_flow(&plus.depot, &read).stages);
        Some((read, typed, held))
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
    pub(super) fn build_read_again(&mut self, depot: &str, cx: &mut Context<Self>) {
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
    /// Save, Undo, which takes back the newest, and Review changes, where they
    /// are saved.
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
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.build_save(&save_at, window, cx)
                        })),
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
                &model::build_filed_words(&filed),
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
        self.repo_sheet = None;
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
        // The open row's flow, under the name the line has for it, or the
        // one Build draws in its place.
        let (name, flow_type) = match model.build_place() {
            Some((of, name, kind)) if of == depot => (name, kind),
            _ => (name, flow_type),
        };
        let Some(flow) = model.line_flow(depot, name, flow_type) else {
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
        let read: &LineFlow = &flow;
        let shown = model.build_flow(depot, read);
        let flow: &LineFlow = &shown;
        let changed = model.build_touched(depot, read);
        // A "+" stands where the flow can be saved.
        let adds = model::line_stage_source(flow).editable();
        let rail = build_rail(pane, rem);
        let detail = pane - rail.unwrap_or(0.);
        let source = self.flow_source_line(depot, flow, palette, cx);
        let name = build_name(flow, source, palette);
        let filed = self.build_filed(model, depot, palette, cx);
        let moved = self.build_flow_moved(model, depot, read, palette, cx);
        let kinds = self.build_kinds_row(model, depot, read, palette, cx);
        let naming = self.build_naming(depot, flow, palette, cx);
        let editing = self.stage_edit.as_ref().filter(|edit| {
            edit.at.file().is_some_and(|at| {
                at.depot == depot && at.flow == flow.name && at.flow_type == flow.flow_type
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
        // The layer over the pane, where one stands: the editor of a stage
        // file or of the flow's file, a group's prompt's (of a group a stage of this flow names),
        // or the review of the changes. One stands at a time, since each is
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
        let sheet: Option<AnyElement> = if let Some(edit) = editing {
            Some(self.build_sheet(edit, flow, floor, pane, palette, cx))
        } else if let Some(group) = prompting {
            Some(self.build_prompt_sheet(depot, group, flow, floor, pane, palette, cx))
        } else if let Some(sheet) = self.build_cards.as_ref().filter(|s| s.depot == depot) {
            match model.flow_review(depot) {
                Some(review) => {
                    Some(self.build_flow_sheet(model, sheet, &review, floor, pane, palette, cx))
                }
                None => self.build_cards_sheet(model, depot, line, floor, pane, palette, cx),
            }
        } else if let Some(sheet) = (self.repo_sheet.as_ref()).filter(|sheet| {
            (&sheet.at.depot, &sheet.at.flow_type) == (&line.depot, &flow.flow_type)
        }) {
            Some(self.repo_sheet_view(sheet, read, line, floor, pane, palette, cx))
        } else {
            self.source_panel(depot, flow, palette, cx).map(|panel| {
                let panel = panel.id("source content").on_mouse_down_out(cx.listener(
                    |this, _: &gpui::MouseDownEvent, _, cx| {
                        this.source_details = None;
                        cx.notify();
                    },
                ));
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
                        "build source panel",
                        vec![panel.into_any_element()],
                        LayerHigh::Pane,
                        floor,
                        pane,
                        palette,
                    ))
                    .into_any_element()
            })
        };
        let mut content = div().relative().flex().flex_1().min_h_0().overflow_hidden();
        if !single {
            let track = self.build_vertical(depot, flow, adds, &changed, palette, cx);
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
        let body = if single && (floor || sheet.is_none() || self.source_details.is_some()) {
            body
        } else {
            body.child(name)
                .children(kinds)
                .children(filed)
                .children(moved)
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
        changed: &[String],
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
                (mono.clone(), changed.contains(&stage.stage)),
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
        (mono, changed): (Option<SharedString>, bool),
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
        // stage added to the flow, or changed in it, is marked the same way:
        // what it says is on the line and not in the yard yet.
        let marked = self
            .model
            .as_ref()
            .and_then(|model| model.marked_change(depot, stage));
        let (mut who, mut code) = model::build_who(stage);
        if let Some(change) = marked.filter(|change| matches!(change.key, ChangeKey::Cmd(_))) {
            who = change.proposed.clone();
            code = true;
        }
        let proposed = marked.is_some() || changed;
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
            .when(!inserting, |el| el.cursor_pointer())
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
            // ground, is the one mark of what is not in force yet.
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
            .when(!inserting, |el| {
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
const CMD_SAYS: &str = "Propose keeps this command on the line, marked proposed. Nothing is filed until you review it.";
const CMD_GENERAL: &str = "No group set card carries a command of several words, so the yardmaster files a general card, which shows it whole and unchecked. Nothing is filed until you review it.";
const CMD_LINES: &str = "A command is one line, so Propose is held.";

/// What the question a "+" asks says of what Add does.
const NAMING_SAYS: &str = "Add puts the stage on the line, marked proposed, between this one and the next. Write its instructions and pick its role there. Nothing is in force until you save it.";

/// What a ready stage's Add says where nothing holds it.
const READY_SAYS: &str = "Add puts the stage on the line, marked proposed, with its moves and its instructions. Nothing is in force until you save it, and who works it goes to the yardmaster.";

/// What the question for a type's own flow says of what Start does.
const KIND_SAYS: &str = "It starts as the depot's own flow is now, with its instructions. Until you save it, beads of the type follow the depot's own flow.";

/// What a review says of what its Save does.
const SAVE_NOW: &str = "Save puts this in force in the yard at once.";

/// What the view of the cards says of them.
const CARDS_SAY: &str = "The yardmaster files a card for each of these. This window approves nothing: the cards will stand in Decide.";

/// What a number typed for `max` has to be.
const MAX_RULE: &str = "A whole number from 1, or nothing for no limit of its own.";

/// Why a value the flow already has cannot take the place of the depot's own.
const OWN_STANDS: &str = "The flow says this already and the depot's own setting is in front of it. The yard takes that one away only when the flow's own changes, so this cannot be set here.";

/// The number typed for a `max`: none where nothing is typed, and no answer
/// where it is no whole number from 1.
fn typed_max(typed: &str) -> Option<Option<u64>> {
    match typed.trim() {
        "" => Some(None),
        typed => typed.parse().ok().filter(|max| *max > 0).map(Some),
    }
}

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
const MEMBERS_NOTE: &str = "Who may move a bead out of this stage. To change it, ask the yardmaster, who puts the change on a card for the operator to approve.";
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
        if let Some(fields) = self.build_role_fields(depot, flow, stage, palette, cx) {
            facts = facts.child(fields);
        }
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

    /// Who works the stage by its record in the flow: the role that takes it,
    /// how many of its beads run at once and whether its seats' conditions
    /// hold. Each stands on the line as it is set and is saved with the flow.
    /// Where the depot has a number or a pace of its own, that is the one in
    /// force and the one shown. None on a stage that ends the flow, or on a
    /// flow this window cannot save.
    fn build_role_fields(
        &self,
        depot: &str,
        flow: &LineFlow,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let fields = self.build_role.as_ref().filter(|fields| {
            let pick = &fields.pick;
            (pick.depot.as_str(), &pick.flow_type, &pick.stage)
                == (depot, &flow.flow_type, &stage.stage)
        })?;
        let row = |label: &'static str, at: &'static str, control: Div| {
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
                    control
                        .debug_selector(move || at.to_string())
                        .flex_1()
                        .min_w_0()
                        .max_w(px(280.)),
                )
        };
        let quiet = |at: &'static str, words: String| {
            div()
                .debug_selector(move || at.to_string())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        let off = model::stage_pace_off(stage);
        let pace = [("on", "Hold to pace", false), ("off", "Off", true)];
        let pace = pace.map(|(at, word, set)| {
            choice_chip(format!("build pace {at}"), word.to_string(), off == set).on_click(
                cx.listener(move |this, _, _, cx| this.build_set_role(RoleSet::PaceOff(set), cx)),
            )
        });
        let own = match (stage.depot_max.is_some(), !stage.depot_pace.is_empty()) {
            (true, true) => Some("max and pace are"),
            (true, false) => Some("max is"),
            (false, true) => Some("pace is"),
            (false, false) => None,
        };
        let entries = stage.role.as_ref().map_or(0, |record| record.entries.len());
        Some(
            div()
                .debug_selector(|| "build role fields".to_string())
                .flex()
                .flex_col()
                .gap_2()
                .child(row(
                    "Role",
                    "build role",
                    div().child(kit_select(&fields.role).placeholder("No role")),
                ))
                .child(row("Max", "build max", div().child(kit_input(&fields.max))))
                .child(row(
                    "Pace",
                    "build pace",
                    div().flex().flex_row().gap_1().children(pace),
                ))
                .children(own.map(|own| {
                    quiet(
                        "build role own",
                        format!("The {own} {depot}'s own, in front of the flow's."),
                    )
                }))
                .when(entries > 0, |el| {
                    el.child(quiet(
                        "build role entries",
                        format!(
                            "{} for some of its beads, which a save keeps as they are.",
                            model::count_phrase(entries, "rule", "rules")
                        ),
                    ))
                })
                .children(
                    fields
                        .held
                        .map(|held| quiet("build role held", held.to_string())),
                ),
        )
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
    /// which opens the sheet, on every flow whose file the window can save,
    /// and under it what its last save left. On one of a source it does not
    /// know the stage file's section (`stage_file_source`) stands under it
    /// instead.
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
                .label(words)
                .debug_selector(|| "build read stagefile edit".to_string())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.edit_stage_file(opens.clone(), shown.as_ref(), false, window, cx);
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
            source
                .editable()
                .then(|| self.line_said(&at, "build read stagefile", palette))
                .flatten(),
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
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(MEMBERS_NOTE),
        )
    }

    /// The sheet the editor of a stage file of this flow, or of the flow's
    /// own file, stands in: 756 wide at the most and 584 high, in from the
    /// pane's sides and under the line's name, or the whole pane at the
    /// floor. Its head names the file and the stage or the flow, under it
    /// stand where the text comes from, and the editor of
    /// `src/window/stagefile.rs` is drawn whole under that over a field that
    /// takes what the sheet leaves. Its Cancel, review and Save are that
    /// editor's.
    fn build_sheet(
        &self,
        edit: &super::stagefile::StageEdit,
        flow: &LineFlow,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mono = select::mono(cx);
        let (kind, name, of, selector) = match edit.at.stage() {
            Some(at) => (
                "stage file",
                at.stage.as_str(),
                model::line_flow_heading(flow),
                format!("build stagefile {}", at.stage),
            ),
            None => (
                "flow file",
                flow.name.as_str(),
                edit.at.depot().to_string(),
                "build flowfile".into(),
            ),
        };
        let head = sheet_head(kind, name, of, mono.clone(), palette);
        let path = match &edit.repo {
            Some(repo) => Some(repo.path.as_str()),
            None => flow
                .stages
                .iter()
                .find(|stage| stage.stage == name)
                .and_then(|stage| stage.stage_file.as_ref())
                .map(|file| file.path.as_str()),
        };
        let from = sheet_from(
            path.map(|path| model::build_path_words(path, 4)),
            Some(self.editor_source(flow)),
            mono,
            palette,
        );
        let editor = self.file_sheet(&edit.at, &selector, palette, cx);
        let mut parts = vec![head.into_any_element(), from.into_any_element()];
        parts.extend(editor.map(IntoElement::into_any_element));
        let editing = edit.step == super::stagefile::StageStep::Edit;
        let high = match editing {
            true => LayerHigh::Field,
            false => LayerHigh::Pane,
        };
        self.build_layer("build sheet", parts, high, floor, pane, palette)
    }

    /// A layer over Build's pane under the line's name, named `name` in the
    /// selectors a test finds it by: a card of `parts`, 756 wide at the most,
    /// in from the pane's sides, with the pane under it taking no press; at
    /// the floor it covers the pane. How high it is is `high`'s to say.
    pub(super) fn build_layer(
        &self,
        name: &'static str,
        parts: Vec<AnyElement>,
        high: LayerHigh,
        floor: bool,
        pane: f32,
        palette: Palette,
    ) -> AnyElement {
        let card = div()
            .id(name)
            .debug_selector(move || name.to_string())
            .map(|el| match high {
                LayerHigh::Content if floor => el.flex_none().min_h_full(),
                LayerHigh::Pane if floor => el.flex_1(),
                LayerHigh::Field => el.flex_1(),
                LayerHigh::Pane | LayerHigh::Content => el.flex_none(),
            })
            // The cards' view is no higher than its pane, however many cards
            // there are: they scroll inside it. An editor's sheet is as high
            // as its field, words and buttons need, and its layer scrolls.
            .when(high == LayerHigh::Pane, |el| el.min_h_0())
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
            .when(name != "build source panel", |el| {
                el.track_scroll(&self.decision)
            })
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
                            .when(high == LayerHigh::Field, |el| {
                                el.max_h(px(BUILD_SHEET_HIGH))
                            })
                            .when(
                                high == LayerHigh::Pane && name != "build sheet" && !source,
                                |el| el.max_h_full(),
                            )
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
        self.build_layer("build sheet", parts, LayerHigh::Field, floor, pane, palette)
    }

    /// The review of one flow's changes, in the sheet's place: the flow's
    /// stages and each text that changes, line by line, whom else it changes,
    /// the gate and Save. A save that did not go is said over the buttons,
    /// with nothing of the changes gone.
    #[allow(clippy::too_many_arguments)]
    fn build_flow_sheet(
        &self,
        model: &Model,
        sheet: &BuildSheet,
        review: &FlowReview,
        floor: bool,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mono = select::mono(cx);
        let head = sheet_head(
            "save",
            &review.flow,
            review.place.clone(),
            mono.clone(),
            palette,
        );
        let words = |at: &'static str, words: String, color: gpui::Rgba| {
            div()
                .debug_selector(move || at.to_string())
                .flex_none()
                .text_size(rems(TYPE_META))
                .text_color(color)
                .child(words)
        };
        let mut list = div()
            .id("build cards list")
            .debug_selector(|| "build cards list".to_string())
            .map(|el| match sheet.high() {
                LayerHigh::Pane => el.flex_auto().min_h_0().overflow_y_scroll(),
                LayerHigh::Field | LayerHigh::Content => el.flex_none(),
            })
            .flex()
            .flex_col()
            .gap_3();
        for (n, part) in review.parts.iter().enumerate() {
            let at = format!("build review {n}");
            list = list.child(review_part(part, &at, mono.clone(), palette));
        }
        let mut parts = vec![head.into_any_element(), list.into_any_element()];
        let rest = model.build_saves(&sheet.depot).len().saturating_sub(1)
            + model.build_to_file(&sheet.depot).len();
        if rest > 0 {
            parts.push(
                words(
                    "build review rest",
                    format!(
                        "{} after this one.",
                        model::count_phrase(rest, "more change", "more changes")
                    ),
                    palette.faint,
                )
                .into_any_element(),
            );
        }
        if let Some(others) = &review.others {
            parts.push(
                words("build review others", others.clone(), palette.text).into_any_element(),
            );
        }
        parts.push(
            words(
                "build review weight",
                SAVE_NOW.to_string(),
                palette.text_accent,
            )
            .into_any_element(),
        );
        if !self.unlock_available() && !sheet.too_old {
            parts.push(
                self.stage_typeback(
                    &sheet.typeback,
                    format!("Type {} to save it.", review.flow),
                    "build review",
                    true,
                    palette,
                    cx,
                )
                .flex_none()
                .into_any_element(),
            );
        }
        if let Some(said) = &sheet.said {
            parts.push(words("build review said", said.clone(), palette.warn).into_any_element());
        }
        let ready = !sheet.sending && !model.line_rereading();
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
                    .disabled(sheet.sending)
                    .debug_selector(|| "build cards close".to_string())
                    .on_click(cx.listener(|this, _, _, cx| this.build_close_cards(cx))),
            )
            .child(match sheet.too_old {
                true => Button::new("build review bead")
                    .primary()
                    .label(match sheet.sending {
                        true => "Filing…",
                        false => "File a bead",
                    })
                    .debug_selector(|| "build review bead".to_string())
                    .disabled(sheet.sending)
                    .on_click(cx.listener(|this, _, _, cx| this.build_file_flow(cx))),
                false => Button::new("build review save")
                    .primary()
                    .label(match sheet.sending {
                        true => "Saving…",
                        false => "Save",
                    })
                    .debug_selector(|| "build review save".to_string())
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _, _, cx| this.build_save_flow(cx))),
            });
        parts.push(foot.into_any_element());
        let high = sheet.high();
        self.build_layer("build cards", parts, high, floor, pane, palette)
    }

    /// The view of what the yardmaster files, in the sheet's place once no
    /// flow is left to save: one card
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
        let cards = model::build_review(depot, &changes, line).cards;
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
        list = list.child(
            div()
                .debug_selector(|| "build cards words".into())
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(CARDS_SAY),
        );
        for (n, card) in cards.iter().enumerate() {
            list = list.child(self.build_card(n, card, mono.clone(), palette));
        }
        let (depot_at, mailing) = (depot.to_string(), self.line_filing);
        let mail =
            (!mailing).then(|| cx.listener(move |this, _, _, cx| this.build_mail(&depot_at, cx)));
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
        Some(self.build_layer("build cards", parts, LayerHigh::Pane, floor, pane, palette))
    }

    /// One card of the view: its weight line in the accent's text, its
    /// question, what it is, and its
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

/// One text of a review: what it is, the change counted, and its lines, where
/// it has them. A test finds it by `at`.
pub(super) fn review_part(
    part: &model::ReviewPart,
    at: &str,
    mono: Option<SharedString>,
    palette: Palette,
) -> Div {
    let name = at.to_string();
    div()
        .debug_selector(move || name.clone())
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_baseline()
                .gap_2()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(part.title.clone()),
                )
                .child(
                    div()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(part.words.clone()),
                ),
        )
        .when(!part.rows.is_empty(), |el| {
            el.child(change_box(&part.rows, at, mono, palette))
        })
}

/// The head of a sheet over Build's pane: the kicker chip of the context
/// drawer (what is edited), its name in the title role and what it is of in
/// the meta.
pub(super) fn sheet_head(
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
            "No group of this line works stages of this type. Ask the yardmaster to add one first."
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
