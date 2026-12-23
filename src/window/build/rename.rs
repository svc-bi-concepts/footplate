//! Renaming a stage of a store flow in Build, and Discuss, which puts the
//! stage's file in the yardmaster's line. A rename writes at once, as Add
//! and Delete do, through the switch's yardr as the local operator: the flow
//! with the stage and every move to it renamed, the stage file under the new
//! name, then each depot's own route for the stage restated for it. The
//! toast's Undo puts the flow and the routes back; the stage file that was
//! copied stays, unused, as the old one does after the rename.
use super::*;
use crate::api::{Client, Route};
use crate::setup::Yardr;

/// The name field of the picked stage, while it is being renamed.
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

impl Footplate {
    /// The store flow `pick` names, as the line read it, where this window
    /// may change it from Build: the local operator's, with the switch's
    /// yardr at hand.
    pub(super) fn renamable(&self, pick: &BuildPick) -> Option<&LineFlow> {
        let model = self.model.as_ref()?;
        if !model.is_operator() || self.switch_yardr().is_none() {
            return None;
        }
        model.line_read_for(&pick.depot)?.flows.iter().find(|flow| {
            flow.name == pick.flow && flow.flow_type == pick.flow_type && flow.source == "store"
        })
    }

    /// Rename on the picked stage's name: opens the field over the name,
    /// with the focus in it and the name selected. Enter renames, esc lets
    /// it go.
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
        let name = pick.stage.clone();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        cx.subscribe_in(
            &field,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.build_rename_stage(window, cx),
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
        let all = pick.stage.len();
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

    /// Whether the field is in view: the panel of its stage is open, in its
    /// flow, with no form of a new line over it.
    pub(crate) fn build_rename_shown(&self) -> bool {
        if self.new_line_form().is_some() {
            return false;
        }
        let selected = self.model.as_ref().and_then(Model::selected);
        let picked = (self.build_rename.as_ref())
            .filter(|open| self.build_pick.as_ref() == Some(&open.pick));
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
        let flow = self.renamable(&open.pick)?;
        let typed = open.field.read(cx).value().to_string();
        self.model
            .as_ref()?
            .build_rename_held(&open.pick.depot, flow, &open.pick.stage, &typed)
    }

    /// Enter: renames the stage to the name typed, where nothing holds it,
    /// at once; the toast says so and offers Undo. The same name lets the
    /// field go, as esc does.
    fn build_rename_stage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.build_rename.as_ref() else {
            return;
        };
        let typed = open.field.read(cx).value().trim().to_string();
        if typed == open.pick.stage {
            return self.build_cancel_rename(window, cx);
        }
        if self.build_rename_held(cx).is_some()
            || self.line_held()
            || self.reconnecting()
            || self.client.is_none()
        {
            return;
        }
        let pick = open.pick.clone();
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

    /// The Name column of the picked stage's panel, as wide as the panel sets
    /// it: its name, with Rename beside it where the flow can be renamed
    /// here, or under it where the name needs the width; while renaming,
    /// the field over the name, what holds it under the field, and Cancel
    /// and Rename.
    pub(super) fn build_name_column(
        &self,
        depot: &str,
        flow: &LineFlow,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let pick = BuildPick {
            depot: depot.to_string(),
            flow: flow.name.clone(),
            flow_type: flow.flow_type.clone(),
            stage: stage.stage.clone(),
        };
        let label = div()
            .debug_selector(|| "build caption Name".to_string())
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child("Name");
        let editing = self.build_rename.as_ref().filter(|open| open.pick == pick);
        let column = div().flex_none().flex().flex_col().gap(px(6.));
        let Some(open) = editing else {
            let rename = self.renamable(&pick).is_some().then(|| {
                ui::in_row(ui::button_plain("build rename", "Rename"))
                    .disabled(self.line_held())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.build_start_rename(pick.clone(), window, cx)
                    }))
            });
            let name = div()
                .id("build panel name")
                .debug_selector(|| "build panel name".to_string())
                .min_w_0()
                .truncate()
                .overflow_hidden()
                .text_size(rems(TYPE_TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text_measured("build panel name", stage.stage.clone()));
            let name = match build_name_cut(stage.stage.chars().count()) {
                true => {
                    ui::tipped_row(name, "build panel name", ui::tip_words(stage.stage.clone()))
                }
                false => name,
            };
            return column.child(label).child(
                div()
                    .min_h(rems(CONTROL_H / 16.))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(name)
                    .children(rename.map(|rename| rename.flex_none())),
            );
        };
        let held = self.build_rename_held(cx).filter(|_| !open.sending);
        let blocked = held.is_some() || self.line_held();
        let why = held.filter(|why| !why.is_empty());
        let save = (!blocked)
            .then(|| cx.listener(|this, _, window, cx| this.build_rename_stage(window, cx)));
        column
            .child(label)
            .child(
                div()
                    .debug_selector(|| "build rename field".to_string())
                    .text_size(rems(TYPE_BODY))
                    .child(kit_input(&open.field).disabled(open.sending)),
            )
            .children(
                (open.said.clone()).map(|why| fault_line("build rename refused", why, palette)),
            )
            .children(why.map(|why| {
                div()
                    .debug_selector(|| "build rename held".to_string())
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.warn)
                    .child(why)
            }))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .children(self.build_foot_in_view())
                    .child(
                        ui::in_row(ui::button_bezel("build rename cancel", "Cancel")).on_click(
                            cx.listener(|this, _, window, cx| this.build_cancel_rename(window, cx)),
                        ),
                    )
                    .child(
                        ui::in_row(ui::button_filled(
                            "build rename save",
                            match open.sending {
                                true => "Renaming…",
                                false => "Rename",
                            },
                        ))
                        .disabled(save.is_none())
                        .when_some(save, |el, click| el.on_click(click)),
                    ),
            )
    }

    /// Discuss on a stage's file: puts what the person will talk about in
    /// the yardmaster's line beside Build, with the lines they selected in
    /// the file quoted, and the focus with it. The mail says it was written
    /// from the stage (`build_on`).
    pub(super) fn build_discuss_stage(
        &mut self,
        pick: &BuildPick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self.model.as_ref().filter(|m| m.beside()) else {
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
        let typed = self.line.read(cx).value().to_string();
        self.set_line_in_window(model::build_discuss_line(&typed, &words), Some(window), cx);
        window.focus(&self.line.focus_handle(cx), cx);
    }
}
