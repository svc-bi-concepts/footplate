//! A stage belongs to one flow, but its routes belong to each depot.
use super::add::{Refused, StationForm};
use super::*;
use crate::api::{FlowDepot, Group, Route, WAIT};
use crate::model::{Notice, NoticeAct, PreviousWorker, Undo, WorkerRestore};
use crate::setup::Yardr;

fn link(group: &str, when: &str) -> String {
    if when.is_empty() {
        group.into()
    } else {
        format!("{group}@{when}")
    }
}

/// Whether two routes take the same beads of a stage: a depot's own then
/// stands in front of a yard default.
pub(super) fn same_filters(a: &Route, b: &Route, operator: &str) -> bool {
    fn labels(r: &Route) -> std::collections::BTreeSet<&String> {
        r.label.iter().chain(&r.and_labels).collect()
    }
    a.bead_type == b.bead_type
        && labels(a) == labels(b)
        && a.bead_priority == b.bead_priority
        && a.originator.as_deref().unwrap_or(operator)
            == b.originator.as_deref().unwrap_or(operator)
}

// An empty ID means add a depot route. Never carry a default's ID into a write.
fn plan(
    pick: &BuildPick,
    group: &str,
    depots: &[FlowDepot],
    routes: &[Route],
    groups: &[Group],
    operator: &str,
) -> Result<Vec<Route>, String> {
    let mut edits = Vec::new();
    let mut current = false;
    // A flow the yard keeps is every depot's that follows it, and one of a
    // repository or a folder that depot's alone, whatever its name.
    let kept = (depots.iter())
        .filter(|depot| depot.name == pick.depot)
        .flat_map(|depot| &depot.flows)
        .any(|f| f.source == "store" && f.name == pick.flow && f.flow_type == pick.flow_type);
    let ours = |depot: &FlowDepot, f: &crate::api::Flow| {
        f.name == pick.flow
            && match kept {
                true => f.source == "store",
                false => f.source != "store" && depot.name == pick.depot,
            }
    };
    for depot in depots {
        let bindings: Vec<_> = depot.flows.iter().filter(|f| ours(depot, f)).collect();
        if bindings.is_empty() {
            continue;
        }
        if bindings.iter().any(|f| {
            !f.stages
                .iter()
                .any(|s| s.stage == pick.stage && !s.terminal)
        }) {
            return Err(format!(
                "The flow in {} changed. Open it again.",
                depot.name
            ));
        }
        let mut kinds: Vec<_> = bindings.iter().map(|f| f.flow_type.as_str()).collect();
        // Cover the untyped binding first so it also covers any missing types.
        kinds.sort_unstable();
        current |= depot.name == pick.depot && kinds.contains(&pick.flow_type.as_str());
        if depot.name.is_empty() {
            return Err("Choose a depot.".into());
        }
        // The depot flow governs types without a binding of their own,
        // including task, which Line probes for the default track.
        let governs = |t: &str| {
            t.is_empty()
                || kinds.contains(&t)
                || (kinds.contains(&"") && !depot.flows.iter().any(|f| f.flow_type == t))
        };
        let matches: Vec<_> = routes
            .iter()
            .filter(|r| {
                r.stage == pick.stage
                    && (r.is_default() || r.depot.as_ref() == Some(&depot.name))
                    && r.bead_type.as_deref().is_none_or(governs)
            })
            .collect();
        let mut local = Vec::new();
        for r in &matches {
            if r.is_default()
                && matches
                    .iter()
                    .any(|own| !own.is_default() && same_filters(own, r, operator))
            {
                continue;
            }
            if !r.is_default() && r.id.is_empty() {
                return Err(format!("Missing route ID in {}.", depot.name));
            }
            let mut route = (*r).clone();
            // A quota refresh can change the verdict between picking and Save.
            // It does not change the routing rule.
            route.now.clear();
            if r.is_default() {
                route.id.clear();
                route.depot = Some(depot.name.clone());
                route.group = route.group.replace("{depot}", &depot.name);
                for fallback in &mut route.otherwise {
                    fallback.name = fallback.name.replace("{depot}", &depot.name);
                }
                // The yard skips the entire template when a resolved group
                // is missing. Such a default supplies no filters to copy.
                if r.links().any(|(name, _)| name.contains("{depot}"))
                    && route
                        .links()
                        .any(|(name, _)| name != WAIT && !groups.iter().any(|g| g.name == name))
                {
                    continue;
                }
            }
            local.push(route);
        }
        // Keep an untyped route intact if this station also serves a different
        // flow here. A typed override can take its place for this binding.
        let shared = depot
            .flows
            .iter()
            .any(|f| !ours(depot, f) && f.stages.iter().any(|s| s.stage == pick.stage));
        if shared && !kinds.contains(&"") {
            let broad: Vec<_> = local
                .extract_if(.., |r| r.bead_type.as_deref().is_none_or(str::is_empty))
                .collect();
            for r in broad {
                for kind in &kinds {
                    let mut copy = r.clone();
                    copy.bead_type = Some((*kind).into());
                    copy.id.clear();
                    if !local
                        .iter()
                        .any(|existing| same_filters(existing, &copy, operator))
                    {
                        local.push(copy);
                    }
                }
            }
        } else if shared
            && local
                .iter()
                .any(|r| r.bead_type.as_deref().is_none_or(str::is_empty) && r.group != group)
        {
            return Err(format!(
                "{} also serves another flow in {}.",
                pick.stage, depot.name
            ));
        }
        for kind in kinds {
            // A filtered route serves the binding. Filling its gaps would
            // let previously excluded beads reach the new worker. For the
            // depot flow even a typed route rules out adding a catch-all.
            if !local.iter().any(|r| {
                kind.is_empty()
                    || r.bead_type
                        .as_deref()
                        .is_none_or(|t| t.is_empty() || t == kind)
            }) {
                if shared && kind.is_empty() {
                    return Err(format!(
                        "{} also serves another flow in {}.",
                        pick.stage, depot.name
                    ));
                }
                local.push(Route {
                    stage: pick.stage.clone(),
                    depot: Some(depot.name.clone()),
                    bead_type: (!kind.is_empty()).then(|| kind.into()),
                    ..Route::default()
                });
            }
        }
        for mut route in local.into_iter().filter(|r| r.group != group) {
            // For people and scripts, route add interprets an omitted
            // originator as "any". Keep copies and new routes operator-only
            // unless the existing rule explicitly names another scope.
            if route.id.is_empty() && route.originator.as_deref().is_none_or(str::is_empty) {
                route.originator = Some(operator.into());
            }
            edits.push(route);
        }
    }
    if !current {
        return Err("The flow changed. Open it again.".into());
    }
    Ok(edits)
}

fn flags(r: &Route) -> Vec<String> {
    let mut args = vec![];
    let mut push = |flag: &str, value: &str| {
        if !value.is_empty() {
            args.extend([flag.to_owned(), value.to_owned()]);
        }
    };
    if let Some(t) = &r.bead_type {
        push("--type", t);
    }
    for label in r.label.iter().chain(&r.and_labels) {
        push("--label", label);
    }
    if let Some(n) = r.bead_priority {
        push("--bead-priority", &n.to_string());
    }
    if let Some(o) = &r.originator {
        push("--originator", o);
    }
    for other in &r.otherwise {
        push("--else", &link(&other.name, &other.when));
    }
    args
}

fn inverse(r: &Route, id: String, group: &str) -> PreviousWorker {
    let mut expected = r.chain_body();
    expected["group"] = group.into();
    if r.id.is_empty() {
        expected["note"] = crate::setup::BUILD_ROUTE_NOTE.into();
    }
    PreviousWorker {
        expected,
        depot: r.depot.clone().unwrap_or_default(),
        id,
        previous: (!r.id.is_empty()).then(|| link(&r.group, &r.when)),
    }
}

fn restore(cli: &Yardr, undo: &WorkerRestore) -> Result<(), String> {
    let mut failed = Vec::new();
    for r in undo.routes.iter().rev() {
        let result = match &r.previous {
            Some(old) => cli.set_worker(&r.id, old),
            None => cli.remove_route(&r.id),
        };
        if let Err(why) = result {
            failed.push(format!("Couldn’t restore {} in {}: {why}", r.id, r.depot));
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join(" "))
    }
}

struct ChangeWorker {
    pick: BuildPick,
    group: String,
    options: Option<Vec<String>>,
    edits: Vec<Route>,
}

impl ChangeWorker {
    fn apply(self, cli: &Yardr) -> Result<Notice, Refused> {
        let mut undo = WorkerRestore {
            depot: self.pick.depot,
            stage: self.pick.stage,
            group: self.group,
            routes: vec![],
        };
        if let Some(options) = &self.options {
            cli.add_group(&undo.group, options)?;
        }
        for r in self.edits {
            let depot = r.depot.as_deref().unwrap_or_default();
            let target = link(&undo.group, &r.when);
            let saved = if r.id.is_empty() {
                cli.add_worker_route(&r.stage, depot, &target, &flags(&r))
            } else {
                cli.set_worker(&r.id, &target).map(|()| r.id.clone())
            };
            match saved {
                Ok(id) => undo.routes.push(inverse(&r, id, &undo.group)),
                Err(why) => {
                    let mut message = format!("{depot}: {}.", why.trim_end_matches('.'));
                    let mut half = false;
                    if let Err(error) = restore(cli, &undo) {
                        half = true;
                        message.push_str(&format!(" {error}"));
                    } else if !undo.routes.is_empty() {
                        message.push_str(" Earlier routes restored.");
                    }
                    if self.options.is_some() {
                        message.push_str(&format!(" The group {} stays.", undo.group));
                    }
                    return Err(Refused {
                        why: message,
                        made: self.options.is_some().then(|| undo.group.clone()),
                        half,
                        lost: false,
                    });
                }
            }
        }
        Ok(
            Notice::done(format!("{} now works {}", undo.group, undo.stage))
                .with(NoticeAct::Undo(Undo::Worker(Box::new(undo)))),
        )
    }
}

pub(crate) struct WorkerEdit {
    pub(super) pick: BuildPick,
    pub(crate) fields: add::WorkerFields,
    pub(super) current: String,
    /// How the group that works the stage runs, set under the picker.
    pub(super) runs: runs::RunsEdit,
    /// The shot that opens the list asks for it here: a list opens in the
    /// frame after one that drew it.
    #[cfg(debug_assertions)]
    open_asked: bool,
}

impl WorkerEdit {
    /// What the picker says where its list has no row for who works the
    /// stage: their name, which the yard told with the line, or that nobody
    /// is chosen.
    fn placeholder(&self) -> SharedString {
        match self.current.is_empty() || self.fields.kind.is_some() {
            true => "Choose a group".into(),
            false => self.current.clone().into(),
        }
    }

    /// The groups that can work the stage, as the panel's Group row has
    /// them. The Select is off where it is `held`: while a write is with the
    /// yard, or by another form of the panel, which the line under it names.
    pub(super) fn picker(&self, held: bool, cx: &mut Context<Footplate>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "build worker".into())
                    .flex_1()
                    .min_w_0()
                    .child(self.fields.worker_select(self.placeholder(), held)),
            )
            .children(self.fields.new_button(held, cx))
    }

    fn prepare(&self, m: &Model, cx: &App) -> Result<ChangeWorker, String> {
        let group = if self.fields.worker == add::NEW {
            self.fields.group.read(cx).value().to_string()
        } else {
            self.fields.worker.clone()
        };
        self.fields.validate(m, &group, cx)?;
        let edits = plan(
            &self.pick,
            &group,
            m.depots(),
            m.routes().unwrap_or_default(),
            m.groups().unwrap_or_default(),
            m.me(),
        )?;
        if edits.is_empty() {
            return Err("This group already works the stage.".into());
        }
        Ok(ChangeWorker {
            pick: self.pick.clone(),
            group,
            edits,
            options: self.fields.options(m, cx)?,
        })
    }
}

impl Footplate {
    pub(super) fn worker_stage(&self) -> Option<(&BuildPick, String)> {
        let pick = self.build_pick.as_ref()?;
        let m = self.model.as_ref()?;
        if !m.building()
            || self.line_changes().is_none()
            || !matches!(m.selected(), Some(Selected::Flow(d, f, t)) if d == &pick.depot && f == &pick.flow && t == &pick.flow_type)
        {
            return None;
        }
        // One that waits for the save of the line has no route yet.
        let flow = (m.line_as_read(&pick.depot)?.flows.iter()).find(|f| {
            line_draft::stages_change(f) && f.name == pick.flow && f.flow_type == pick.flow_type
        })?;
        let stage = flow
            .stages
            .iter()
            .find(|s| s.stage == pick.stage && !s.terminal)?;
        let group = stage.route.as_ref().and_then(|r| r.chain.first());
        Some((pick, group.map(|g| g.name.clone()).unwrap_or_default()))
    }

    /// A press on a kind of the Type row: Group lists that kind's groups alone,
    /// opened, and New group… makes one of that kind. A press on the
    /// station's own type lists every kind again. Not while a write is with
    /// the yard, whose answer is said where it was made, and not over what is
    /// typed in another form of the panel, which has the keys then.
    pub(super) fn build_pick_kind(
        &mut self,
        runner: &'static str,
        own: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.line_filing || self.runs_changed() {
            return;
        }
        if let Some((field, _)) = self.build_form_typed(cx) {
            return self.build_keys_back(&field, window, cx);
        }
        let Some(edit) = self.build_worker.as_mut() else {
            return;
        };
        if edit.fields.worker == add::NEW {
            // The group that is being made is of that kind now.
            edit.fields.kind = Some(runner);
            edit.fields.said = None;
            self.build_foot_to = true;
            return cx.notify();
        }
        edit.fields.worker.clear();
        edit.fields.kind = (!own).then_some(runner);
        if !own {
            edit.fields.worker_list.open_later(window, cx);
        }
        cx.notify();
    }

    pub(super) fn sync_worker(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some((pick, current)) = self.worker_stage() else {
            // Out of view, in another flow or another mode, what was chosen
            // and typed waits for its stage; with another picked it goes.
            self.build_worker
                .take_if(|edit| self.build_pick.as_ref() != Some(&edit.pick));
            return;
        };
        let pick = pick.clone();
        // Someone else may change who works the stage while another worker is
        // chosen here and not saved: what was chosen and typed stays, over
        // who works it now.
        let chosen = (self.build_worker.as_mut()).filter(|edit| {
            edit.pick == pick && !edit.fields.worker.is_empty() && edit.fields.worker != current
        });
        if let Some(edit) = chosen {
            edit.current = current;
        } else if self
            .build_worker
            .as_ref()
            .is_none_or(|e| e.pick != pick || e.current != current)
        {
            let fields = add::WorkerFields::new(w, cx);
            // Return saves from each of the form's fields.
            for input in [&fields.group, &fields.cmd] {
                cx.subscribe_in(input, w, |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter {
                        secondary: false,
                        shift: false,
                    } => this.save_worker(cx),
                    InputEvent::Change => this.station_typed(cx),
                    _ => {}
                })
                .detach();
            }
            self.build_worker = Some(WorkerEdit {
                pick,
                fields,
                current,
                runs: runs::RunsEdit::new(w, cx),
                #[cfg(debug_assertions)]
                open_asked: false,
            });
        }
        if let (Some(edit), Some(m)) = (&mut self.build_worker, &self.model) {
            let chosen = if edit.fields.worker.is_empty() {
                &edit.current
            } else {
                &edit.fields.worker
            };
            let (chosen, stage) = (chosen.clone(), edit.pick.stage.clone());
            // The panel's Type row says what a new group is, so the group's
            // own rows ask for no type again.
            let own = (m.groups().unwrap_or_default().iter())
                .find(|g| g.name == edit.current)
                .and_then(|g| add::known_runner(&g.runner));
            match edit.fields.worker == add::NEW {
                true => edit.fields.kind = edit.fields.kind.or(own).or(Some("herdr")),
                false => drop(edit.fields.kind.take_if(|kind| own == Some(*kind))),
            }
            edit.fields.sync(m, chosen, (&stage, &edit.current), w, cx);
            let works = (m.groups().unwrap_or_default().iter()).find(|g| g.name == edit.current);
            if let Some(group) = works {
                edit.runs.sync(group, m.providers(), w, cx);
            }
            #[cfg(debug_assertions)]
            if std::mem::take(&mut edit.open_asked) {
                edit.fields.worker_list.open_later(w, cx);
            }
        }
        self.read_permissions(add::agents_at, cx);
    }

    pub(super) fn worker_actions(
        &self,
        edit: &WorkerEdit,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if edit.fields.worker.is_empty() || edit.fields.worker == edit.current {
            return None;
        }
        let m = self.model.as_ref()?;
        let mut block = div().flex().flex_col().gap_2();
        let result = edit.prepare(m, cx);
        let disabled = result.is_err() || self.line_held() || self.reconnecting();
        let sending = edit.fields.sending;
        block = block.children(edit.fields.refusal(palette));
        // What holds it is of what is typed, not of what is on its way.
        if let Err(why) = result
            && !why.is_empty()
            && !sending
        {
            block = block.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.warn)
                    .child(why),
            );
        }
        Some(
            block.child(
                self.clear_of_toast(div())
                    .relative()
                    .children(self.build_foot_in_view())
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(ui::button_bezel("build worker cancel", "Cancel").on_click(
                        cx.listener(|this, _, window, cx| this.build_cancel_worker(window, cx)),
                    ))
                    .child(
                        ui::button_filled(
                            "build worker save",
                            match sending {
                                true => "Saving…",
                                false => self.line_act("Save"),
                            },
                        )
                        .disabled(disabled)
                        .on_click(cx.listener(|this, _, _, cx| this.save_worker(cx))),
                    ),
            ),
        )
    }

    /// Whether another worker is chosen for the picked stage, or another
    /// setting of the group that works it, and not saved: its Cancel stands.
    pub(crate) fn worker_chosen(&self) -> bool {
        self.runs_changed()
            || self.build_worker.as_ref().is_some_and(|edit| {
                !edit.fields.worker.is_empty() && edit.fields.worker != edit.current
            })
    }

    /// Cancel, or Esc: the stage keeps who works it, and the form lets go of
    /// what was chosen and typed.
    pub(crate) fn build_cancel_worker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.build_worker.take().is_some() {
            window.focus(&self.focus.clone(), cx);
        }
        cx.notify();
    }

    /// The switch's yardr as the person, where a write of who works a stage,
    /// or of what it runs, may go: a save waits for the line to be read again
    /// besides, and an undo, which goes by what was changed, does not.
    pub(crate) fn station_cli(&self) -> Option<Yardr> {
        let m = self.model.as_ref()?;
        if self.line_filing || self.reconnecting() || !m.is_operator() || self.client.is_none() {
            return None;
        }
        let mut cli = self.switch_yardr()?;
        cli.actor = Some(m.me().into());
        Some(cli)
    }

    /// Save: the routes that give the stage the group chosen, or the
    /// yardmaster asked for them.
    fn save_worker(&mut self, cx: &mut Context<Self>) {
        if self.line_held() || self.reconnecting() {
            return;
        }
        let (Some(edit), Some(m), Some((pick, current))) =
            (&self.build_worker, &self.model, self.worker_stage())
        else {
            return;
        };
        if pick != &edit.pick
            || edit.current != current
            || edit.fields.worker.is_empty()
            || edit.fields.worker == current
        {
            return;
        }
        let Ok(change) = edit.prepare(m, cx) else {
            return;
        };
        // Its routes are no part of the flow, so they are written at once.
        if self.line_asked() {
            let Some(edit) = self.build_worker.take() else {
                return;
            };
            let asked = model::LineAsked::StageWorked {
                line: &change.pick.flow,
                stage: &change.pick.stage,
                worker: edit.fields.asked(m, &change.group, cx),
            };
            return self.ask_for_line(asked, cx);
        }
        let Some(cli) = self.station_cli() else {
            return;
        };
        let operator = m.me().to_owned();
        self.write_station(
            change.pick.depot.clone(),
            "Couldn’t change worker",
            StationForm::Worker,
            move |client| {
                let routes = client.routes().map_err(|e| e.to_string())?;
                let flows = client.flows().map_err(|e| e.to_string())?;
                let groups = client.groups().map_err(|e| e.to_string())?;
                let fresh = plan(
                    &change.pick,
                    &change.group,
                    &flows.depots,
                    &routes,
                    &groups,
                    &operator,
                )?;
                if fresh != change.edits {
                    return Err("The routes changed. Check them again.".into());
                }
                if change.options.is_some() && groups.iter().any(|g| g.name == change.group) {
                    let why = format!("There is already a group called {}.", change.group);
                    return Err(why.into());
                }
                change.apply(&cli)
            },
            cx,
        );
    }

    pub(crate) fn undo_worker(&mut self, undo: WorkerRestore, cx: &mut Context<Self>) {
        let Some(cli) = self.station_cli() else {
            return;
        };
        self.write_station(
            undo.depot.clone(),
            "Couldn’t undo",
            StationForm::None,
            move |client| {
                let routes = client.routes().map_err(|e| e.to_string())?;
                for old in &undo.routes {
                    if !routes.iter().any(|r| {
                        r.id == old.id
                            && r.stage == undo.stage
                            && r.chain_body() == old.expected
                            && r.depot.as_ref() == Some(&old.depot)
                    }) {
                        return Err(format!("The route in {} changed.", old.depot).into());
                    }
                }
                restore(&cli, &undo)?;
                Ok(Notice::done(format!("Restored who works {}", undo.stage)))
            },
            cx,
        );
    }
}

#[cfg(debug_assertions)]
impl Footplate {
    /// Poses `build-rename`, `build-rename-line`, `build-far`, `build-worker`,
    /// `build-worker-new` and `build-group`: the panel on yardr's review with
    /// its name being typed over, or its line's name over the track, on a yard
    /// at an address whose yardmaster is asked for another name, with the list
    /// of who can work it open, with New Group… pressed, or with its group's
    /// settings changed and not saved.
    pub(crate) fn shot_build_panel(
        &mut self,
        shot: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pick = BuildPick {
            depot: "yardr".into(),
            flow: "default".into(),
            flow_type: String::new(),
            stage: "review".into(),
        };
        let pick = BuildPick {
            // Review holds beads, which hold its name before it is sent.
            stage: match shot {
                "build-rename-refused" => "approved".into(),
                _ => pick.stage,
            },
            ..pick
        };
        self.build_pick = Some(pick.clone());
        // A name that was asked for, in the yardmaster's line beside the track.
        if shot == "build-far" {
            let asked = model::LineAsked::StageRenamed {
                line: "default",
                stage: "approved",
                to: "signed-off",
            };
            return self.ask_for_line(asked, cx);
        }
        if shot.starts_with("build-rename") {
            let named = match shot {
                "build-rename-line" => BuildPick::line("yardr", "default", ""),
                _ => pick,
            };
            self.build_start_rename(named, window, cx);
            // A name the yard refused, as its answer leaves the field.
            if shot == "build-rename-refused"
                && let Some(open) = self.build_rename.as_mut()
            {
                open.field
                    .update(cx, |f, cx| f.set_value("signed-off", window, cx));
                open.said = Some("Not renamed: this yard is being updated.".into());
            }
            return;
        }
        self.sync_worker(window, cx);
        if shot == "build-worker-new" {
            return self.build_new_group(cx);
        }
        let lists = shot == "build-worker";
        // The yardr that may change it is known a moment later than the line.
        cx.spawn(async move |view, cx| {
            for _ in 0..50 {
                let opened = view.update(cx, |this, cx| {
                    if !lists {
                        return this.shot_runs(cx).then_some(());
                    }
                    let edit = this.build_worker.as_mut();
                    edit.map(|edit| edit.open_asked = true)
                        .inspect(|_| cx.notify())
                });
                match opened {
                    Ok(None) => {
                        let wait = std::time::Duration::from_millis(100);
                        cx.background_executor().timer(wait).await
                    }
                    _ => return,
                }
            }
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn changing_a_worker_keeps_each_depots_filters_and_undo_targets() {
        let pick = BuildPick {
            depot: "one".into(),
            flow: "ship".into(),
            flow_type: "".into(),
            stage: "review".into(),
        };
        let depots: Vec<FlowDepot> = serde_json::from_value(json!([
            {"name":"one","flows":[{"name":"ship","stages":[{"stage":"review"}],"source":"store"},{"name":"ship","stages":[{"stage":"review"}],"source":"store","type":"task"},{"name":"art","source":"store","type":"design"}]},
            {"name":"two","flows":[{"name":"ship","stages":[{"stage":"review"}],"source":"store","type":"task"}]},
            {"name":"three","flows":[{"name":"ship","source":"repo"}]}
        ])).unwrap();
        let routes: Vec<Route> = serde_json::from_value(json!([
            {"id":"default","stage":"review","group":"global"},
            {"id":"own","stage":"review","group":"first","depot":"one","when":"Weekly<80"},
            {"id":"specific","stage":"review","group":"other","depot":"one","type":"task","label":"urgent"},
            {"id":"skip","stage":"review","group":"other","depot":"one","type":"design"},
            {"id":"elsewhere","stage":"review","group":"other","depot":"three"},
            {"id":"different","stage":"new","group":"other","depot":"one"},
            {"id":"done","stage":"review","group":"new","depot":"two","label":"urgent"}
        ])).unwrap();
        let edits = plan(&pick, "new", &depots, &routes, &[], "jo").unwrap();
        assert_eq!(edits.len(), 3);
        assert_eq!(edits[0], routes[1]);
        assert_eq!(edits[1], routes[2]);
        assert_eq!(edits[2].depot.as_deref(), Some("two"));
        assert!(edits[2].id.is_empty());
        assert_eq!(
            inverse(&edits[0], "own".into(), "new").previous.as_deref(),
            Some("first@Weekly<80")
        );
        assert_eq!(
            inverse(&edits[2], "made".into(), "new"),
            PreviousWorker {
                expected: json!({"group":"new","note":"added in Build"}),
                id: "made".into(),
                depot: "two".into(),
                previous: None
            }
        );
        let old = inverse(&edits[0], "own".into(), "new");
        let mut changed = edits[0].clone();
        changed.group = "new".into();
        assert_eq!(old.expected, changed.chain_body());
        changed.when.clear();
        assert_ne!(old.expected, changed.chain_body());
        assert!(plan(&pick, "new", &depots[1..], &routes, &[], "jo").is_err());
        let missing = plan(&pick, "new", &depots, &[], &[], "jo").unwrap();
        assert_eq!(missing.len(), 2);
        assert_eq!(flags(&missing[0]), ["--originator", "jo"]);
        assert_eq!(flags(&missing[1]), ["--type", "task", "--originator", "jo"]);
        assert_eq!(flags(&edits[2]), ["--originator", "jo"]);

        let mut only_default = depots[..1].to_vec();
        only_default[0].flows.retain(|f| f.flow_type != "task");
        let edits = plan(&pick, "new", &only_default, &routes, &[], "jo").unwrap();
        assert_eq!(edits, routes[1..3]);

        // Same labels in another order and an explicit operator still
        // shadow the default. Do not try to add a duplicate override.
        let filtered: Vec<Route> = serde_json::from_value(json!([
            {"id":"global","stage":"review","group":"old","label":"a","and_labels":["b"]},
            {"id":"local","stage":"review","depot":"one","group":"old","label":"b","and_labels":["a"],"originator":"jo"}
        ])).unwrap();
        let edits = plan(&pick, "new", &only_default, &filtered, &[], "jo").unwrap();
        assert_eq!(edits, filtered[1..]);

        // Saving from one must not open two's filtered station to other
        // originators or to beads missing either label.
        let mut across = vec![routes[1].clone(), filtered[1].clone()];
        across[1].depot = Some("two".into());
        assert_eq!(
            plan(&pick, "script", &depots, &across, &[], "jo").unwrap(),
            across
        );

        // A typed rule is also a restriction on the depot flow. Only
        // the separately bound, unserved type needs a new route.
        let mut mixed = depots[..2].to_vec();
        let mut bug = mixed[1].flows[0].clone();
        bug.flow_type = "bug".into();
        mixed[1].flows.push(bug);
        across[0] = routes[2].clone();
        across[1].bead_type = Some("task".into());
        across[1].originator = Some("sam".into());
        across[1].bead_priority = Some(1);
        let edits = plan(&pick, "script", &mixed, &across, &[], "jo").unwrap();
        assert_eq!(edits.len(), 3);
        assert_eq!(edits[..2], across);
        assert_eq!(edits[2].depot.as_deref(), Some("two"));
        assert_eq!(flags(&edits[2]), ["--type", "bug", "--originator", "jo"]);
        assert_eq!(
            plan(&pick, "script", &only_default, &across, &[], "jo").unwrap(),
            across[..1]
        );

        let mut template = filtered[..1].to_vec();
        template[0].group = "{depot}-reviewers".into();
        let inherited =
            |groups: &[Group]| plan(&pick, "new", &only_default, &template, groups, "jo").unwrap();
        assert_eq!(inherited(&[]), missing[..1]);
        let groups = serde_json::from_value::<Vec<Group>>(json!([
            {"name":"one-reviewers","runner":"herdr"}
        ]))
        .unwrap();
        let edits = inherited(&groups);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].group, "one-reviewers");
        assert_eq!(
            flags(&edits[0]),
            ["--label", "a", "--label", "b", "--originator", "jo"]
        );
    }
}
