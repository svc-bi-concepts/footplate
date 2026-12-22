//! Renaming a station of a store flow in Build, and Discuss, which puts the
//! stage's file in the yardmaster's line. A rename writes at once, as Add
//! and Delete do, through the switch's yardr as the local operator: the flow
//! with the stage and every move to it renamed, the stage file under the new
//! name, then each depot's own route for the stage restated for it. The
//! toast's Undo puts the flow and the routes back; the stage file that was
//! copied stays, unused, as the old one does after the rename.
use super::*;
use crate::api::Route;
use crate::setup::Yardr;
use crate::window::metrics::{KIT_BUTTON_SMALL, on_line};

/// The name field of the picked stage, while it is being renamed.
pub(crate) struct BuildRename {
    pub(crate) pick: BuildPick,
    pub(crate) field: Entity<InputState>,
}

/// One rename, ready to be written: the flow before and after, the stage
/// file's text to copy where the stage has one, and the routes to move.
struct Renaming {
    edit: model::FlowRestore,
    file: Option<String>,
    routes: Vec<Route>,
}

impl Renaming {
    /// Writes the rename, and stops at the first refusal, saying what of it
    /// stands: nothing where the flow was refused, else the new name.
    fn apply(mut self, yardr: &Yardr) -> Result<model::Notice, String> {
        let renamed = self.edit.renamed.as_mut().unwrap();
        let (flow, from, to) = (&self.edit.flow, renamed.from.clone(), &self.edit.stage);
        yardr
            .set_flow(flow, &self.edit.after)
            .map_err(|why| format!("Not renamed: {}.", why.trim_end_matches('.')))?;
        let stands = |why: String, moved: usize| {
            let routes = match (moved, self.routes.len()) {
                (_, 0) => String::new(),
                (0, _) => " No route moved.".into(),
                (n, all) => format!(" {n} of {all} routes moved."),
            };
            format!(
                "{}. {from} is {to} now.{routes} Read the line again.",
                why.trim_end_matches('.')
            )
        };
        if let Some(text) = &self.file {
            yardr
                .set_stage(flow, to, text)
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
                InputEvent::Change => cx.notify(),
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
        self.build_rename = Some(BuildRename { pick, field });
        cx.notify();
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
            || self.line_filing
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
        let Some(stage) = flow.stages.iter().find(|s| s.stage == pick.stage) else {
            return;
        };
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
            file: stage.stage_file.as_ref().map(|file| file.text.clone()),
            routes,
        };
        cli.actor = Some(model.me().into());
        self.line_filing = true;
        self.build_rename = None;
        window.focus(&self.focus.clone(), cx);
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |_, _| renaming.apply(&cli),
            move |this, result, cx| {
                if this.session == session {
                    this.line_filing = false;
                    // The panel follows the stage under its new name, once
                    // the flow has it.
                    if result.is_ok()
                        && let Some(open) = this.build_pick.as_mut().filter(|now| **now == pick)
                    {
                        open.stage = typed.clone();
                    }
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
                let depot = pick.depot.clone();
                this.change_in(session, cx, |m| {
                    m.notice = result.unwrap_or_else(model::Notice::fault);
                    let mut effects = m.reread_line(&depot);
                    effects.extend(m.reread_groups());
                    effects
                });
            },
        );
        cx.notify();
    }

    /// The Name column of the picked stage's panel: its name, with Rename
    /// beside its label where the flow can be renamed here; while renaming,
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
        let column = div()
            .w(px(BUILD_NAME_WIDE))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.));
        let Some(open) = editing else {
            let rename = (self.renamable(&pick).is_some() && !self.line_filing).then(|| {
                Button::new("build rename")
                    .ghost()
                    .small()
                    .my(on_line(KIT_BUTTON_SMALL, TYPE_META))
                    .label("Rename")
                    .debug_selector(|| "build rename".to_string())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.build_start_rename(pick.clone(), window, cx)
                    }))
            });
            return column
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(label)
                        .children(rename),
                )
                .child(
                    div()
                        .debug_selector(|| "build panel name".to_string())
                        .min_w_0()
                        .truncate()
                        .overflow_hidden()
                        .pt(px(2.))
                        .pb(px(6.))
                        .border_b_1()
                        .border_color(palette.strong)
                        .text_size(rems(TYPE_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(stage.stage.clone()),
                );
        };
        let held = self.build_rename_held(cx);
        let blocked = held.is_some();
        let why = held.filter(|why| !why.is_empty());
        let save = (!blocked)
            .then(|| cx.listener(|this, _, window, cx| this.build_rename_stage(window, cx)));
        column
            .child(label)
            .child(
                div()
                    .debug_selector(|| "build rename field".to_string())
                    .text_size(rems(TYPE_BODY))
                    .child(kit_input(&open.field)),
            )
            .children(why.map(|why| {
                div()
                    .debug_selector(|| "build rename held".to_string())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.warn)
                    .child(why)
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("build rename cancel")
                            .outline()
                            .small()
                            .label("Cancel")
                            .debug_selector(|| "build rename cancel".to_string())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.build_cancel_rename(window, cx)
                            })),
                    )
                    .child(
                        Button::new("build rename save")
                            .primary()
                            .small()
                            .label("Rename")
                            .debug_selector(|| "build rename save".to_string())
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
