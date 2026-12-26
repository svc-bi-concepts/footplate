//! Renaming a stage of a store flow in Build, and Discuss, which puts the
//! stage's file in the yardmaster's line. A rename writes at once, as Add
//! and Delete do, through the switch's yardr as the local operator: the flow
//! with the stage and every move to it renamed, the stage file under the new
//! name, then each depot's own route for the stage restated for it. The
//! toast's Undo puts the flow and the routes back; the stage file that was
//! copied stays, unused, as the old one does after the rename.
//!
//! A line is renamed in the same way from its name in Build's head, its ⋯ and
//! the File menu. yardr has no rename for a flow, so the flow is written anew
//! under the new name, with its stage files, every depot that follows it is
//! pointed there, and the old one is removed last (`rename_line`): a refusal
//! on the way puts back what was done, and Undo is the same rename back. A
//! yard at an address takes no flow from another machine, so there the name
//! goes to the yardmaster's line, as a request the person sends.
use super::*;
use crate::api::{Client, Route};
use crate::setup::Yardr;
use gpui_kit::component::input::Enter;

/// The name field of the picked stage, or of the line itself, while it is
/// being renamed.
pub(crate) struct BuildRename {
    pub(crate) pick: BuildPick,
    pub(crate) field: Entity<InputState>,
    /// The name typed is with the yard: the field and its button are off
    /// until the answer.
    pub(crate) sending: bool,
    /// What the yard said as it refused the name, until another is typed.
    pub(crate) said: Option<String>,
}

/// A rename that did not go, or not all of it: what was said, and whether the
/// stage has the new name all the same.
struct NotRenamed {
    why: String,
    stands: bool,
}

/// One rename, ready to be written: the flow before and after, the depots
/// that follow it and their own routes for the stage, which move.
struct Renaming {
    edit: model::FlowRestore,
    followers: Vec<String>,
    routes: Vec<Route>,
}

/// `route` as it is set, without what it would do now, which moves with the
/// limits.
fn as_set(route: &Route) -> Route {
    Route {
        now: Vec::new(),
        ..route.clone()
    }
}

impl Renaming {
    /// Writes the rename, and stops at the first refusal, saying what of it
    /// stands: nothing where the flow was refused, else the new name. The
    /// flow and the routes are read right before, and nothing is written
    /// where one of them changed since; the stage file copied is the one the
    /// yard has then.
    fn apply(mut self, yardr: &Yardr, client: &Client) -> Result<model::Notice, NotRenamed> {
        let refused = |why: String| NotRenamed {
            why: format!("Not renamed: {}.", why.trim_end_matches('.')),
            stands: false,
        };
        let now = flow_now(client, &self.edit).map_err(refused)?;
        let renamed = self.edit.renamed.as_mut().unwrap();
        let (flow, from, to) = (&self.edit.flow, renamed.from.clone(), &self.edit.stage);
        let routes = client.routes().map_err(|err| refused(err.to_string()))?;
        let followers: Vec<&str> = self.followers.iter().map(String::as_str).collect();
        let routes = model::build_rename_routes(&routes, &followers, &from);
        if !routes
            .into_iter()
            .map(as_set)
            .eq(self.routes.iter().map(as_set))
        {
            return Err(refused("The routes changed. Check them again".into()));
        }
        yardr.set_flow(flow, &self.edit.after).map_err(refused)?;
        let stands = |why: String, moved: usize| {
            let routes = match (moved, self.routes.len()) {
                (_, 0) => String::new(),
                (0, _) => " No route moved.".into(),
                (n, all) => format!(" {n} of {all} routes moved."),
            };
            NotRenamed {
                why: format!("{}. {from} is {to} now.{routes}", why.trim_end_matches('.')),
                stands: true,
            }
        };
        let file = (now.stages.iter())
            .find(|stage| stage.stage == from || stage.stage == *to)
            .and_then(|stage| stage.stage_file.as_ref());
        if let Some(file) = file {
            yardr
                .set_stage(flow, to, &file.text)
                .map_err(|why| stands(format!("{why} Its stage file was not copied"), 0))?;
        }
        for route in &self.routes {
            let id = yardr
                .restate_route(route, to)
                .map_err(|why| stands(why, renamed.moved.len()))?;
            renamed.moved.push((route.clone(), id));
            yardr
                .remove_route(&route.id)
                .map_err(|why| stands(why, renamed.moved.len()))?;
        }
        Ok(self.edit.applied())
    }
}

/// Whether a route a rename moved has other groups than the ones it moved
/// with, or is gone: its Undo would take back what someone did with it since.
pub(super) fn moved_since(client: &Client, renamed: &model::RenamedStation) -> Result<(), String> {
    if renamed.moved.is_empty() {
        return Ok(());
    }
    let routes = client.routes().map_err(|err| err.to_string())?;
    let changed = (renamed.moved.iter())
        .find(|(was, id)| !(routes.iter()).any(|now| now.id == *id && now.links().eq(was.links())));
    match changed {
        Some((was, _)) => Err(format!(
            "The route in {} changed.",
            was.depot.as_deref().unwrap_or_default()
        )),
        None => Ok(()),
    }
}

/// Puts the routes a rename moved back on the stage `from`: each restated
/// for it, and the one that took its place removed.
pub(super) fn unrename(yardr: &Yardr, renamed: &model::RenamedStation) -> Result<(), String> {
    for (was, id) in &renamed.moved {
        yardr.restate_route(was, &renamed.from).map_err(|why| {
            format!(
                "The flow is back, but a route could not be put back: {}",
                why.trim_end_matches('.')
            )
        })?;
        yardr.remove_route(id).map_err(|why| {
            format!(
                "The flow is back, but route {id} could not be removed: {}",
                why.trim_end_matches('.')
            )
        })?;
    }
    Ok(())
}

/// Gives a line its other name, and answers how many depots follow it. The
/// flow is written under the new name before a depot is pointed at it, and the
/// old one goes last, which yardr refuses while anything still follows it.
fn rename_line(client: &Client, yardr: &Yardr, named: &model::LineNamed) -> Result<usize, String> {
    let (from, to) = (&named.from, &named.to);
    // Read again: the name may have been taken since it was typed.
    let flows = yardr.flows()?;
    if !(flows.iter()).any(|flow| flow.name == *from && flow.source == "store") {
        return Err(format!("the yard has no line {from} now"));
    }
    if flows.iter().any(|flow| flow.name == *to) {
        return Err(format!("there is already a flow called {to}"));
    }
    let peers = (client.peers()).map_err(|err| format!("The links could not be read: {err}"))?;
    if let Some(peer) =
        (peers.iter()).find(|peer| peer.intakes.iter().any(|intake| intake.flow == *from))
    {
        return Err(format!(
            "beads from {} arrive on {from}. Change that link first",
            peer.name
        ));
    }
    let yard = (client.flows()).map_err(|err| format!("The flows could not be read: {err}"))?;
    let follows: Vec<(&str, &str)> = (yard.depots.iter())
        .flat_map(|depot| depot.flows.iter().map(move |flow| (depot, flow)))
        .filter(|(_, flow)| flow.name == *from && flow.source == "store")
        .map(|(depot, flow)| (depot.name.as_str(), flow.flow_type.as_str()))
        .collect();
    let (text, files) = newline::store_line(yardr, from)?;
    yardr.set_flow(to, &text)?;
    let mut moved = 0;
    let done = (files.iter())
        .try_for_each(|(stage, text)| yardr.set_stage(to, stage, text))
        .and_then(|()| {
            follows.iter().try_for_each(|(depot, kind)| {
                yardr.point_depot(depot, kind, Some(to))?;
                moved += 1;
                Ok(())
            })
        })
        .and_then(|()| yardr.remove_flow(from));
    if let Err(why) = done {
        let back = (follows[..moved].iter())
            .try_for_each(|(depot, kind)| yardr.point_depot(depot, kind, Some(from)))
            .and_then(|()| yardr.remove_flow(to));
        return Err(match back {
            Ok(()) => why,
            Err(_) => format!("{}. The flow {to} stays", why.trim_end_matches('.')),
        });
    }
    let depots: std::collections::BTreeSet<&str> = follows.iter().map(|at| at.0).collect();
    Ok(depots.len())
}

impl Footplate {
    /// How the line `pick` names is renamed from this window, if it can be: a
    /// store flow, by the operator.
    fn line_renames(&self, pick: &BuildPick) -> Option<LineChanges> {
        let flow = (self.model.as_ref()?).flow(&pick.depot, &pick.flow, &pick.flow_type)?;
        self.line_changes().filter(|_| flow.source == "store")
    }

    /// The line that the File menu's Rename Line… is of: the open flow's,
    /// where this window may rename it and nothing stands over it.
    pub(crate) fn line_to_rename(&self) -> Option<BuildPick> {
        let model = self.model.as_ref()?;
        let Some(Selected::Flow(depot, flow, flow_type)) = model.selected() else {
            return None;
        };
        let pick = BuildPick::line(depot, flow, flow_type);
        self.line_renames(&pick)?;
        (!self.line_filing
            && !self.reconnecting()
            && self.panel.plugin.is_none()
            && !self.sheet_open()
            && self.layer_over().is_none())
        .then_some(pick)
    }

    /// Rename Line… and Rename… in a line's menu: Build on that line, with the
    /// field in its name's place.
    pub(crate) fn build_rename_line_in(
        &mut self,
        pick: BuildPick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = Selected::Flow(
            pick.depot.clone(),
            pick.flow.clone(),
            pick.flow_type.clone(),
        );
        self.next_act();
        if self.model.as_ref().and_then(Model::selected) != Some(&at) {
            self.select(at, window, cx);
        }
        if !self.model.as_ref().is_some_and(Model::building) {
            self.set_flow_view(FlowView::Build, cx);
        }
        self.build_start_rename(pick, window, cx);
    }

    /// The flow `pick` names, as the line shows it, where this window may
    /// change its stages from Build (`flow_changes`).
    pub(super) fn renamable(&self, pick: &BuildPick) -> Option<&LineFlow> {
        let model = self.model.as_ref()?;
        (model.line_read_for(&pick.depot)?.flows.iter())
            .find(|flow| flow.name == pick.flow && flow.flow_type == pick.flow_type)
            .filter(|flow| self.flow_changes(flow).is_some())
    }

    /// Rename on the picked stage's name, or on the line's: opens the field
    /// over the name, with the focus in it and the name selected. Enter
    /// renames, esc lets it go.
    pub(super) fn build_start_rename(
        &mut self,
        pick: BuildPick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self.build_rename.as_ref().filter(|open| open.pick == pick) {
            window.focus(&open.field.focus_handle(cx), cx);
            return;
        }
        if self.build_form_waits(window, cx) {
            return;
        }
        let name = pick.name().to_string();
        let all = name.len();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.build_take_name(window, cx),
                InputEvent::Change => {
                    if let Some(open) = this.build_rename.as_mut() {
                        open.said = None;
                    }
                    cx.notify()
                }
                _ => {}
            },
        )
        .detach();
        field.update(cx, |input, cx| input.set_selected_range(0..all, cx));
        window.focus(&field.focus_handle(cx), cx);
        self.build_plus = None;
        self.build_cmd = None;
        self.build_delete = None;
        self.build_worker_let_go();
        self.build_rename = Some(BuildRename {
            pick,
            field,
            sending: false,
            said: None,
        });
        cx.notify();
    }

    /// Whether the field is in view: its flow is open in Build, with the panel
    /// of its stage where it is a stage's, and no form of a new line over it.
    pub(crate) fn build_rename_shown(&self) -> bool {
        if self.new_line_form().is_some() {
            return false;
        }
        let selected = self.model.as_ref().and_then(Model::selected);
        let picked = (self.build_rename.as_ref())
            .filter(|open| open.pick.is_line() || self.build_pick.as_ref() == Some(&open.pick));
        picked.is_some_and(|open| {
            matches!(selected, Some(Selected::Flow(depot, flow, kind))
                if *depot == open.pick.depot
                    && *flow == open.pick.flow
                    && *kind == open.pick.flow_type)
        })
    }

    /// Esc or Cancel: lets the field go, and the name stays.
    pub(crate) fn build_cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.build_rename.take().is_some() {
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// Why the name typed is held, where the field stands: `Some` of
    /// nothing for a name that is no rename (blank, or the same).
    fn build_rename_held(&self, cx: &App) -> Option<String> {
        let open = self.build_rename.as_ref()?;
        let typed = open.field.read(cx).value().to_string();
        if open.pick.is_line() {
            return (self.model.as_ref()?).line_name_held(&open.pick.flow, &typed);
        }
        let flow = self.renamable(&open.pick)?;
        self.model
            .as_ref()?
            .build_rename_held(&open.pick.depot, flow, &open.pick.stage, &typed)
    }

    /// Enter, and the field's button: takes the name typed. The same name lets
    /// the field go, as esc does.
    pub(crate) fn build_take_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.build_rename.as_ref().filter(|open| !open.sending) else {
            return;
        };
        let typed = open.field.read(cx).value().trim().to_string();
        if typed == open.pick.name() {
            return self.build_cancel_rename(window, cx);
        }
        match open.pick.is_line() {
            true => self.build_rename_line(typed, cx),
            false => self.build_rename_stage(typed, window, cx),
        }
    }

    /// Renames the line at once, where nothing holds the name, or puts the
    /// request in the yardmaster's line, unsent.
    fn build_rename_line(&mut self, to: String, cx: &mut Context<Self>) {
        let Some(open) = self.build_rename.as_ref() else {
            return;
        };
        let (pick, field) = (open.pick.clone(), open.field.clone());
        if self.build_rename_held(cx).is_some() {
            return;
        }
        match self.line_renames(&pick) {
            Some(LineChanges::Here) if self.station_cli().is_some() => {}
            Some(LineChanges::Asked) => {
                self.build_rename = None;
                let line = &pick.flow;
                return self.ask_for_line(model::LineAsked::Renamed { line, to: &to }, cx);
            }
            _ => return,
        }
        let named = model::LineNamed {
            depot: pick.depot,
            flow_type: pick.flow_type,
            from: pick.flow,
            to,
        };
        self.write_line_name(("Not renamed", Some(field)), named, true, cx);
    }

    /// Undo of a line's rename: the same rename back, with whatever was
    /// changed on the line since.
    pub(crate) fn undo_rename_line(&mut self, named: model::LineNamed, cx: &mut Context<Self>) {
        self.write_line_name(("Couldn’t undo", None), named.back(), false, cx);
    }

    fn write_line_name(
        &mut self,
        said: (&'static str, Option<Entity<InputState>>),
        named: model::LineNamed,
        undoes: bool,
        cx: &mut Context<Self>,
    ) {
        if self.station_cli().is_none() {
            return;
        }
        // The yard tells of it before the write has answered. What shows the
        // line goes on under its new name, and nothing else is opened.
        if let Some(model) = self.model.as_mut() {
            model.follow_rename(&named.from, &named.to);
        }
        self.write_line(
            said,
            move |client, yardr| {
                let depots = rename_line(client, yardr, &named)?;
                Ok(match undoes {
                    true => named.applied(depots),
                    false => named.undone(depots),
                })
            },
            None,
            cx,
        );
    }

    /// The pick follows its line to the name it has now, once the line of its
    /// depot is read with it: the panel stays on its stage.
    pub(crate) fn build_line_follows(&mut self, depot: &str) {
        let Some((model, pick)) = self.model.as_ref().zip(self.build_pick.as_mut()) else {
            return;
        };
        let Some(line) = model.line_now(depot).filter(|_| pick.depot == depot) else {
            return;
        };
        let stands = |name: &str| {
            (line.flows.iter()).any(|flow| flow.name == name && flow.flow_type == pick.flow_type)
        };
        if let Some(now) = model.line_renamed(&pick.flow)
            && !stands(&pick.flow)
            && stands(now)
        {
            pick.flow = now.to_string();
        }
    }

    /// Renames the stage to the name typed, where nothing holds it, at once;
    /// the toast says so and offers Undo. The yardmaster of a yard at an
    /// address is asked for it.
    fn build_rename_stage(&mut self, typed: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.build_rename.as_ref() else {
            return;
        };
        if self.build_rename_held(cx).is_some()
            || self.line_held()
            || self.reconnecting()
            || self.client.is_none()
        {
            return;
        }
        let pick = open.pick.clone();
        let changes = (self.renamable(&pick)).and_then(|flow| self.flow_changes(flow));
        if changes == Some(LineChanges::Draft) {
            self.build_rename = None;
            window.focus(&self.focus.clone(), cx);
            let step = line_draft::Step::Renamed {
                from: pick.stage.clone(),
                to: typed.clone(),
            };
            self.draft_take(&pick.depot, &pick.flow_type, step, cx);
            if let Some(open) = self.build_pick.as_mut().filter(|now| **now == pick) {
                open.stage = typed;
            }
            return;
        }
        if changes == Some(LineChanges::Asked) {
            self.build_rename = None;
            let asked = model::LineAsked::StageRenamed {
                line: &pick.flow,
                stage: &pick.stage,
                to: &typed,
            };
            return self.ask_for_line(asked, cx);
        }
        let (Some(model), Some(flow), Some(mut cli)) = (
            self.model.as_ref(),
            self.renamable(&pick),
            self.switch_yardr(),
        ) else {
            return;
        };
        if !flow.stages.iter().any(|s| s.stage == pick.stage) {
            return;
        }
        let followers = model::store_flow_depots(model.depots(), &flow.name);
        let routes =
            model::build_rename_routes(model.routes().unwrap_or_default(), &followers, &pick.stage)
                .into_iter()
                .cloned()
                .collect();
        let renaming = Renaming {
            edit: model::FlowRestore {
                depot: pick.depot.clone(),
                flow: flow.name.clone(),
                stage: typed.clone(),
                text: model::line_flow_json(&flow.stages),
                after: model::line_flow_json(&model::renamed_stage(
                    &flow.stages,
                    &pick.stage,
                    &typed,
                )),
                added: None,
                renamed: Some(model::RenamedStation {
                    from: pick.stage.clone(),
                    moved: Vec::new(),
                }),
            },
            followers: followers.into_iter().map(str::to_string).collect(),
            routes,
        };
        cli.actor = Some(model.me().into());
        self.line_filing = true;
        self.build_undo = None;
        if let Some(open) = self.build_rename.as_mut() {
            open.sending = true;
            open.said = None;
        }
        // The yard tells of the flow before the routes are moved, so the line
        // with the new name can be here before the answer is.
        self.build_pick_to = Some((pick.clone(), typed.clone()));
        window.focus(&self.focus.clone(), cx);
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |client, _| renaming.apply(&cli, client),
            move |this, result, cx| {
                let mut told = false;
                if this.session == session {
                    this.line_filing = false;
                    this.build_undo = result.as_ref().ok().and_then(undo_of);
                    let sent = this
                        .build_rename
                        .take_if(|open| open.sending && open.pick == pick);
                    match &result {
                        // The flow has the old name, so the field stands with
                        // the one typed, and says why.
                        Err(NotRenamed { why, stands: false }) => {
                            this.build_pick_to = None;
                            if let Some(mut open) = sent {
                                open.sending = false;
                                open.said = Some(why.clone());
                                told = this.build_pick.as_ref() == Some(&pick)
                                    && (this.model.as_ref()).is_some_and(Model::building);
                                if told {
                                    this.focus_back(open.field.focus_handle(cx), cx);
                                }
                                this.build_rename = Some(open);
                            }
                        }
                        // The panel follows the stage under its new name,
                        // once the line has it.
                        Ok(_) | Err(_) => this.build_pick_to = Some((pick.clone(), typed.clone())),
                    }
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
                let depot = pick.depot.clone();
                this.change_in(session, cx, |m| {
                    match result {
                        Ok(done) => m.notice = done,
                        Err(refused) if !told => m.notice = model::Notice::fault(refused.why),
                        Err(_) => {}
                    }
                    let mut effects = m.reread_line(&depot);
                    effects.extend(m.reread_groups());
                    effects
                });
            },
        );
        cx.notify();
    }

    /// The heading of the picked stage's panel: its name, where it stands on
    /// the line (`count`), and Rename where the flow can be renamed here;
    /// while renaming, the field in the name's place, what holds it under the
    /// field, and Cancel and Rename.
    pub(super) fn build_heading(
        &self,
        depot: &str,
        flow: &LineFlow,
        stage: &LineStage,
        count: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let pick = BuildPick {
            depot: depot.to_string(),
            flow: flow.name.clone(),
            flow_type: flow.flow_type.clone(),
            stage: stage.stage.clone(),
        };
        let count = div()
            .debug_selector(|| "build panel place".to_string())
            .flex_none()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(count);
        let editing = self.build_rename.as_ref().filter(|open| open.pick == pick);
        let Some(open) = editing else {
            let rename = self.renamable(&pick).is_some().then(|| {
                ui::in_row(ui::button_plain("build rename", "Rename"))
                    .flex_none()
                    .disabled(self.line_held() || self.runs_changed())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.build_start_rename(pick.clone(), window, cx)
                    }))
            });
            return div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .debug_selector(|| "build panel name".to_string())
                        .min_w_0()
                        .text_size(rems(TYPE_QUESTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(ui::text_measured("build panel name", stage.stage.clone())),
                )
                .child(count)
                .children(rename);
        };
        let held = self.build_rename_held(cx).filter(|_| !open.sending);
        let waits = held.is_some() || self.line_held();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(count)
            .child(rename_field(open))
            .children(rename_words(open, held, palette))
            .child(
                self.clear_of_toast(div())
                    .relative()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .children(self.build_foot_in_view())
                    .children(rename_buttons(
                        open,
                        self.flow_act(flow, "Rename"),
                        waits,
                        cx,
                    )),
            )
    }

    /// The flow's name over its line, with Rename beside it where this window
    /// may rename it, and under it `source`: where the line is read from and
    /// what it is made of. While it is renamed the field and its buttons stand
    /// in the name's place, and what holds the name under them. Under an
    /// editor's sheet (`covered`) the name is only read.
    pub(super) fn build_name(
        &self,
        pick: BuildPick,
        source: Option<Div>,
        covered: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let head = div()
            .px_6()
            .py_4()
            .border_b_1()
            .border_color(palette.line)
            .flex_none()
            .flex()
            .flex_col()
            .gap_1();
        let row = div().flex().flex_row().items_center();
        let renames = self.line_renames(&pick);
        let Some(open) = (self.build_rename.as_ref()).filter(|open| open.pick == pick) else {
            let name = div()
                .debug_selector(|| "build name".to_string())
                .min_w_0()
                .truncate()
                .overflow_hidden()
                .text_size(rems(TYPE_QUESTION))
                .font_weight(FontWeight::SEMIBOLD)
                .child(pick.flow.clone());
            let rename = renames.filter(|_| !covered).map(|_| {
                ui::in_row(ui::button_plain("build rename line", "Rename"))
                    .flex_none()
                    .disabled(self.line_filing || self.reconnecting() || self.runs_changed())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.build_start_rename(pick.clone(), window, cx)
                    }))
            });
            return head
                .child(row.gap_3().child(name).children(rename))
                .children(source);
        };
        let held = self.build_rename_held(cx).filter(|_| !open.sending);
        let waits = held.is_some() || self.line_filing || self.reconnecting() || renames.is_none();
        head.child(
            self.clear_of_toast(row)
                .flex_wrap()
                .gap_2()
                .child(rename_field(open).flex_1().min_w(px(160.)).max_w(px(360.)))
                .children(rename_buttons(open, self.line_act("Rename"), waits, cx)),
        )
        .children(rename_words(open, held, palette))
        .children(source)
    }

    /// Discuss on a stage's file: puts what the person will talk about in
    /// the yardmaster's line, beside Build or in Crew where there is no room
    /// for both, with the lines they selected in the file quoted, and the
    /// focus with it. A mail from beside Build says it was written from the
    /// stage (`build_on`).
    pub(super) fn build_discuss_stage(
        &mut self,
        pick: &BuildPick,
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
        let Some(stage) = model.line_read_for(&pick.depot).and_then(|line| {
            line.flows
                .iter()
                .find(|f| f.name == pick.flow && f.flow_type == pick.flow_type)?
                .stages
                .iter()
                .find(|s| s.stage == pick.stage)
        }) else {
            return;
        };
        let key = select::key((
            "build stagefile",
            &pick.depot,
            &pick.flow,
            &pick.flow_type,
            &pick.stage,
        ));
        let works = model::build_works(stage).1;
        let selection = self.selection.read(cx);
        let words = model::build_discuss_words(&model::Discussed {
            depot: &pick.depot,
            flow: &pick.flow,
            stage: &pick.stage,
            path: stage.stage_file.as_ref().map(|file| file.path.as_str()),
            works: &works,
            quote: selection.text_in(key),
        });
        if !self.show_line_chat(window, cx) {
            return;
        }
        let typed = self.line.read(cx).value().to_string();
        self.set_line_in_window(model::build_discuss_line(&typed, &words), Some(window), cx);
        window.focus(&self.line.focus_handle(cx), cx);
    }
}

/// The field of a name that is being changed.
fn rename_field(open: &BuildRename) -> Div {
    div()
        .debug_selector(|| "build rename field".to_string())
        .text_size(rems(TYPE_BODY))
        // The field lets Enter go on once it has told of it, and gpui would
        // type it over the name, which is selected as the field opens.
        .on_action(|_: &Enter, _, _| {})
        .child(kit_input(&open.field).disabled(open.sending))
}

/// What stands under the field: what the yard said as it refused the name, and
/// what holds the one that is typed.
fn rename_words(open: &BuildRename, held: Option<String>, palette: Palette) -> Vec<Div> {
    let refused = (open.said.clone())
        .map(|why| div().child(fault_line("build rename refused", why, palette)));
    let held = held.filter(|why| !why.is_empty()).map(|why| {
        div()
            .debug_selector(|| "build rename held".to_string())
            .text_size(rems(TYPE_BODY))
            .text_color(palette.warn)
            .child(why)
    });
    refused.into_iter().chain(held).collect()
}

/// Cancel, and the button that takes the name typed, which `takes` names.
fn rename_buttons(
    open: &BuildRename,
    takes: &'static str,
    waits: bool,
    cx: &mut Context<Footplate>,
) -> [Button; 2] {
    let cancel = ui::in_row(ui::button_bezel("build rename cancel", "Cancel"))
        .on_click(cx.listener(|this, _, window, cx| this.build_cancel_rename(window, cx)));
    let label = match open.sending {
        true => "Renaming…",
        false => takes,
    };
    let take = ui::in_row(ui::button_filled("build rename save", label))
        .disabled(waits)
        .when(!waits, |el| {
            el.on_click(cx.listener(|this, _, window, cx| this.build_take_name(window, cx)))
        });
    [cancel, take]
}
